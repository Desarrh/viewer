//! Sous-titres texte intégrés à un MKV ou un WEBM (SRT, ASS, WebVTT). Windows ne les donne qu'à son
//! lecteur, au fil de la lecture : pas de quoi y chercher une phrase. Matroska est une suite
//! d'éléments « identifiant, taille, contenu » : on ne lit que les en-têtes et les blocs de la
//! piste voulue, le son et l'image sont sautés.

use crate::subs::Cue;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Piste {
    pub numero: u64,
    /// Code de langue (« fre », « fr-FR »), vide si inconnu, et titre donné par l'auteur
    pub langue: String,
    pub titre: String,
    codec: String,
    compression: Option<(u64, Vec<u8>)>,
}

const SEGMENT: u32 = 0x1853_8067;
const INFO: u32 = 0x1549_A966;
const PISTES: u32 = 0x1654_AE6B;
const PISTE: u32 = 0xAE;
const CLUSTER: u32 = 0x1F43_B675;
const GROUPE: u32 = 0xA0;

struct Lecteur(BufReader<File>);

impl Lecteur {
    fn ouvrir(p: &Path) -> Option<Lecteur> {
        Some(Lecteur(BufReader::with_capacity(1 << 16, File::open(p).ok()?)))
    }
    /// Entier à longueur variable ; `garder` : avec son bit de longueur (identifiants).
    fn vint(&mut self, max: u32, garder: bool) -> Option<u64> {
        let mut b = [0u8; 1];
        self.0.read_exact(&mut b).ok()?;
        let n = b[0].leading_zeros() + 1;
        if n > max {
            return None;
        }
        let mut v = if garder { b[0] as u64 } else { b[0] as u64 & ((1u64 << (8 - n)) - 1) };
        for _ in 1..n {
            self.0.read_exact(&mut b).ok()?;
            v = v << 8 | b[0] as u64;
        }
        // taille « inconnue » (diffusion en direct) : tous les bits à 1
        Some(if !garder && v == (1u64 << (7 * n)) - 1 { u64::MAX } else { v })
    }
    /// Élément suivant : (identifiant, taille de son contenu).
    fn suivant(&mut self) -> Option<(u32, u64)> {
        Some((self.vint(4, true)? as u32, self.vint(8, false)?))
    }
    fn sauter(&mut self, n: u64) -> Option<()> {
        self.0.seek_relative(i64::try_from(n).ok()?).ok()
    }
    fn octets(&mut self, n: u64) -> Option<Vec<u8>> {
        if n > 4 << 20 {
            return None;
        }
        let mut v = vec![0; n as usize];
        self.0.read_exact(&mut v).ok()?;
        Some(v)
    }
    fn entier(&mut self, n: u64) -> Option<u64> {
        Some(self.octets(n.min(8))?.iter().fold(0, |a, b| a << 8 | *b as u64))
    }
    fn texte(&mut self, n: u64) -> Option<String> {
        Some(String::from_utf8_lossy(&self.octets(n)?).trim_end_matches('\0').to_string())
    }

    /// En-têtes du fichier, jusqu'au premier bloc de données : unité de temps (s), pistes de texte.
    fn entetes(&mut self) -> (f64, Vec<Piste>) {
        let mut unite = 1e-3;
        let mut v: Vec<(u64, Piste)> = Vec::new(); // (type, piste)
        let mut lire = || -> Option<()> {
            loop {
                let (id, n) = self.suivant()?;
                match id {
                    // conteneurs : on entre dedans
                    SEGMENT | INFO | PISTES | 0x6D80 | 0x6240 | 0x5034 => {
                        if id == 0x5034
                            && let Some(p) = v.last_mut() {
                                p.1.compression = Some((0, Vec::new())); // zlib si rien n'est précisé
                            }
                    }
                    PISTE => v.push((0, Piste { numero: 0, langue: "eng".into(), titre: String::new(), codec: String::new(), compression: None })),
                    CLUSTER => return Some(()),
                    0x2A_D7B1 => unite = self.entier(n)? as f64 / 1e9,
                    0xD7 | 0x83 | 0x86 | 0x22_B59C | 0x22_B59D | 0x536E | 0x4254 | 0x4255 => {
                        let p = v.last_mut()?;
                        match id {
                            0xD7 => p.1.numero = self.entier(n)?,
                            0x83 => p.0 = self.entier(n)?,
                            0x86 => p.1.codec = self.texte(n)?,
                            0x536E => p.1.titre = self.texte(n)?,
                            0x4254 => p.1.compression = Some((self.entier(n)?, Vec::new())),
                            0x4255 => p.1.compression.get_or_insert((0, Vec::new())).1 = self.octets(n)?,
                            _ => p.1.langue = self.texte(n)?,
                        }
                    }
                    _ => self.sauter(n)?,
                }
            }
        };
        let _ = lire();
        (unite, v.into_iter().filter(|(t, p)| *t == 17 && p.codec.starts_with("S_TEXT/")).map(|x| x.1).collect())
    }
}

/// Pistes de sous-titres texte du fichier (en-têtes seuls : immédiat).
pub fn pistes(p: &Path) -> Vec<Piste> {
    Lecteur::ouvrir(p).map(|mut l| l.entetes().1).unwrap_or_default()
}

/// Donne les répliques de la piste `numero`, dans l'ordre, jusqu'à ce que `f` renvoie faux ou que
/// `cancel` soit annulé. Parcourt tout le fichier : sur un fil.
pub fn lire(p: &Path, numero: u64, cancel: &socle::Cancel, f: &mut dyn FnMut(Cue) -> bool) {
    let Some(mut l) = Lecteur::ouvrir(p) else { return };
    let (unite, v) = l.entetes();
    let Some(piste) = v.into_iter().find(|x| x.numero == numero) else { return };
    let ass = !piste.codec.ends_with("UTF8") && !piste.codec.ends_with("WEBVTT");
    let (mut cluster, mut duree) = (0.0, None);
    let mut attente: Option<(f64, Vec<u8>)> = None;
    // une réplique est rendue quand sa durée est connue, donc à la fin de son groupe
    let mut rendre = |a: &mut Option<(f64, Vec<u8>)>, d: &mut Option<f64>| -> bool {
        let (Some((t, o)), d) = (a.take(), d.take()) else { return true };
        let Some(o) = decompresser(o, &piste) else { return true };
        crate::subs::replique(&String::from_utf8_lossy(&o), ass, t, t + d.unwrap_or(3.0)).is_none_or(&mut *f)
    };
    let mut boucle = || -> Option<()> {
        while !cancel.is_cancelled() {
            let (id, n) = l.suivant()?;
            match id {
                SEGMENT | CLUSTER | GROUPE => {
                    if !rendre(&mut attente, &mut duree) {
                        return None;
                    }
                }
                0xE7 => cluster = l.entier(n)? as f64,
                0x9B => duree = Some(l.entier(n)? as f64 * unite),
                0xA1 | 0xA3 => {
                    // bloc : piste (1 ou 2 octets), instant dans le cluster (2), drapeaux (1), contenu
                    let mut tete = [0u8; 5];
                    if n < 5 {
                        l.sauter(n)?;
                        continue;
                    }
                    l.0.read_exact(&mut tete).ok()?;
                    let (num, k) = if tete[0] & 0x80 != 0 { ((tete[0] & 0x7F) as u64, 1) } else { (((tete[0] & 0x3F) as u64) << 8 | tete[1] as u64, 2) };
                    if num != numero {
                        l.sauter(n - 5)?;
                        continue;
                    }
                    let t = i16::from_be_bytes([tete[k], tete[k + 1]]) as f64;
                    // piste sur un octet : le 5e octet lu est déjà du contenu
                    let mut o = tete[k + 3..].to_vec();
                    o.extend(l.octets(n - 5)?);
                    if !rendre(&mut attente, &mut duree) {
                        return None;
                    }
                    attente = Some(((cluster + t) * unite, o));
                }
                _ => l.sauter(n)?,
            }
        }
        None
    };
    boucle();
    if !cancel.is_cancelled() {
        rendre(&mut attente, &mut duree);
    }
}

fn decompresser(o: Vec<u8>, p: &Piste) -> Option<Vec<u8>> {
    match &p.compression {
        None => Some(o),
        Some((0, _)) => {
            let mut v = Vec::new();
            flate2::read::ZlibDecoder::new(&o[..]).take(1 << 20).read_to_end(&mut v).ok()?;
            Some(v)
        }
        Some((3, tete)) => Some([&tete[..], &o[..]].concat()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(id: u32, c: &[u8]) -> Vec<u8> {
        let b = id.to_be_bytes();
        let mut v = b[b.iter().position(|x| *x != 0).unwrap()..].to_vec();
        v.extend((c.len() as u64 | 1 << 56).to_be_bytes()); // taille sur 8 octets
        v.extend(c);
        v
    }
    fn piste(num: u8, genre: u8, codec: &str, langue: &str, plus: &[u8]) -> Vec<u8> {
        el(PISTE, &[el(0xD7, &[num]), el(0x83, &[genre]), el(0x86, codec.as_bytes()), el(0x22_B59C, langue.as_bytes()), plus.to_vec()].concat())
    }
    fn bloc(num: u8, t: i16, c: &[u8]) -> Vec<u8> {
        [&[0x80 | num][..], &t.to_be_bytes(), &[0], c].concat()
    }

    #[test]
    fn pistes_et_repliques() {
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all("compressé".as_bytes()).unwrap();
        let z = z.finish().unwrap();
        let zlib = el(0x6D80, &el(0x6240, &el(0x5034, &el(0x4254, &[0]))));
        let pistes_ = el(PISTES, &[piste(1, 1, "V_MPEG4/ISO/AVC", "und", &[]), piste(2, 17, "S_TEXT/UTF8", "fre", &[]), piste(3, 17, "S_TEXT/ASS", "eng", &zlib), piste(4, 17, "S_HDMV/PGS", "eng", &[])].concat());
        let c1 = el(CLUSTER, &[
            el(0xE7, &[0x03, 0xE8]), // 1000 ms
            el(0xA3, &bloc(1, 0, &[7; 300])),
            el(GROUPE, &[el(0xA1, &bloc(2, 500, "Bonjour".as_bytes())), el(0x9B, &[0x07, 0xD0])].concat()),
            el(GROUPE, &[el(0x9B, &[0x03, 0xE8]), el(0xA1, &bloc(3, 0, &z))].concat()),
        ].concat());
        let c2 = el(CLUSTER, &[el(0xE7, &[0x27, 0x10]), el(GROUPE, &[el(0xA1, &bloc(2, -100, "Au revoir".as_bytes())), el(0x9B, &[0x03, 0xE8])].concat())].concat());
        let mut f = el(0x1A45_DFA3, b"entete");
        f.extend(el(SEGMENT, &[el(0x114D_9B74, &[0; 20]), el(INFO, &el(0x2A_D7B1, &1_000_000u32.to_be_bytes())), pistes_, c1, c2].concat()));
        let p = std::env::temp_dir().join(format!("viewer-mkv-{}.mkv", std::process::id()));
        std::fs::write(&p, &f).unwrap();
        let v = pistes(&p);
        assert_eq!(v.iter().map(|x| (x.numero, x.langue.as_str())).collect::<Vec<_>>(), [(2, "fre"), (3, "eng")], "ni la vidéo ni le PGS (des images)");
        let lues = |n: u64, max: usize| {
            let mut r = Vec::new();
            lire(&p, n, &socle::Cancel::new(), &mut |c| {
                r.push((c.start, c.end, c.text));
                r.len() < max
            });
            r
        };
        assert_eq!(lues(2, 9), [(1.5, 3.5, "Bonjour".to_string()), (9.9, 10.9, "Au revoir".to_string())]);
        assert_eq!(lues(2, 1).len(), 1, "arrêt demandé");
        assert_eq!(lues(3, 9).len(), 1, "zlib");
        assert!(lues(9, 9).is_empty());
        // coupé n'importe où ou abîmé : jamais de panique ni de boucle
        for k in (0..f.len()).step_by(7) {
            std::fs::write(&p, &f[..k]).unwrap();
            pistes(&p);
            lues(2, 99);
            let mut g = f.clone();
            g[k] = 0xFF;
            std::fs::write(&p, &g).unwrap();
            pistes(&p);
            lues(2, 99);
        }
        let _ = std::fs::remove_file(&p);
    }
}
