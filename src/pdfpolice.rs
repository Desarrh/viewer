//! Caractères absents des polices de base d'un PDF (cyrillique, grec, flèches, chinois…) : pris
//! dans les polices de Windows. Seuls les dessins utilisés sont intégrés au fichier (quelques Ko).
//! Limite : pas de mise en forme de l'arabe ni de l'hébreu (lettres isolées, de gauche à droite).

use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider, Tag};
use std::collections::HashMap;

/// Style demandé : la première police qui a le caractère est prise.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    Normal,
    Gras,
    Fixe,
}

const NORMAL: &[&str] = &["segoeui.ttf", "seguisym.ttf", "msyh.ttc", "msgothic.ttc", "malgun.ttf", "Nirmala.ttc", "Nirmala.ttf", "seguiemj.ttf"];
const GRAS: &[&str] = &["segoeuib.ttf"];
const FIXE: &[&str] = &["consola.ttf"];

struct Police {
    data: Vec<u8>,
    /// numéro du dessin dans la police d'origine → numéro dans le PDF (0 = dessin manquant)
    ids: HashMap<u16, u16>,
    /// dans l'ordre du PDF, à partir de 1 : (dessin, caractère, largeur pour 1000)
    ordre: Vec<(u16, char, f32)>,
}

impl Police {
    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data, 0).ok()
    }

    /// (numéro dans le PDF, largeur pour 1000)
    fn dessin(&mut self, c: char) -> Option<(u16, f32)> {
        let f = self.font()?;
        let g = f.charmap().map(c).filter(|g| g.to_u32() != 0)?;
        let g16 = u16::try_from(g.to_u32()).ok()?;
        if let Some(i) = self.ids.get(&g16) {
            return Some((*i, self.ordre[*i as usize - 1].2));
        }
        let em = f.head().ok()?.units_per_em() as f32;
        let w = f.glyph_metrics(Size::unscaled(), LocationRef::default()).advance_width(g)? * 1000.0 / em;
        // une police sans contours TrueType ne s'intègre pas ainsi
        f.table_data(Tag::new(b"glyf"))?;
        let i = self.ordre.len() as u16 + 1;
        self.ids.insert(g16, i);
        self.ordre.push((g16, c, w));
        Some((i, w))
    }

    /// Police réduite aux dessins utilisés, renumérotés.
    fn reduire(&self) -> Option<Vec<u8>> {
        let f = self.font()?;
        let t = |n: &[u8; 4]| f.table_data(Tag::new(n)).map(|d| d.as_bytes().to_vec());
        let (mut head, mut hhea, mut maxp, hmtx, loca, glyf) = (t(b"head")?, t(b"hhea")?, t(b"maxp")?, t(b"hmtx")?, t(b"loca")?, t(b"glyf")?);
        let u16_ = |b: &[u8], o: usize| Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?));
        let u32_ = |b: &[u8], o: usize| Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
        let long = u16_(&head, 50)? == 1;
        let place = |g: usize| if long { u32_(&loca, g * 4) } else { u16_(&loca, g * 2).map(|v| v as usize * 2) };
        let nhm = (u16_(&hhea, 34)? as usize).max(1);
        let mesure = |g: usize| -> Option<[u8; 4]> {
            if g < nhm {
                return hmtx.get(g * 4..g * 4 + 4)?.try_into().ok();
            }
            let (a, l) = (hmtx.get((nhm - 1) * 4..(nhm - 1) * 4 + 2)?, hmtx.get(nhm * 4 + (g - nhm) * 2..nhm * 4 + (g - nhm) * 2 + 2)?);
            Some([a[0], a[1], l[0], l[1]])
        };
        let mut ids: Vec<u16> = std::iter::once(0).chain(self.ordre.iter().map(|o| o.0)).collect();
        let (mut g2, mut l2, mut h2) = (Vec::new(), Vec::new(), Vec::new());
        let mut i = 0;
        while i < ids.len() {
            let g = ids[i] as usize;
            l2.extend_from_slice(&(g2.len() as u32).to_be_bytes());
            h2.extend_from_slice(&mesure(g)?);
            let mut d = glyf.get(place(g)?..place(g + 1)?)?.to_vec();
            // lettre composée (lettre + accent) : ses morceaux suivent, avec leur nouveau numéro
            if d.len() > 10 && d[0] & 0x80 != 0 {
                let mut o = 10;
                loop {
                    let (drapeaux, morceau) = (u16_(&d, o)?, u16_(&d, o + 2)?);
                    let n = ids.iter().position(|x| *x == morceau).unwrap_or_else(|| {
                        ids.push(morceau);
                        ids.len() - 1
                    });
                    d[o + 2..o + 4].copy_from_slice(&(n as u16).to_be_bytes());
                    o += 4 + if drapeaux & 1 != 0 { 4 } else { 2 } + if drapeaux & 8 != 0 { 2 } else if drapeaux & 0x40 != 0 { 4 } else if drapeaux & 0x80 != 0 { 8 } else { 0 };
                    if drapeaux & 0x20 == 0 {
                        break;
                    }
                }
            }
            g2.extend_from_slice(&d);
            g2.resize(g2.len().next_multiple_of(4), 0);
            i += 1;
        }
        l2.extend_from_slice(&(g2.len() as u32).to_be_bytes());
        let n = (ids.len() as u16).to_be_bytes();
        head.get_mut(8..12)?.fill(0);
        head.get_mut(50..52)?.copy_from_slice(&1u16.to_be_bytes());
        hhea.get_mut(34..36)?.copy_from_slice(&n);
        maxp.get_mut(4..6)?.copy_from_slice(&n);
        let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"glyf", g2), (b"head", head), (b"hhea", hhea), (b"hmtx", h2), (b"loca", l2), (b"maxp", maxp)];
        for n in [b"cvt ", b"fpgm", b"prep"] {
            tables.extend(t(n).map(|d| (n, d)));
        }
        tables.sort_by_key(|t| t.0);
        let nb = tables.len() as u16;
        let p = nb.ilog2();
        let mut out = vec![0, 1, 0, 0];
        for v in [nb, 16 << p, p as u16, nb * 16 - (16 << p)] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        let mut place = 12 + 16 * tables.len();
        for (n, d) in &tables {
            let somme = d.chunks(4).fold(0u32, |s, c| {
                let mut b = [0; 4];
                b[..c.len()].copy_from_slice(c);
                s.wrapping_add(u32::from_be_bytes(b))
            });
            out.extend_from_slice(*n);
            for v in [somme, place as u32, d.len() as u32] {
                out.extend_from_slice(&v.to_be_bytes());
            }
            place += d.len().next_multiple_of(4);
        }
        for (_, d) in &tables {
            out.extend_from_slice(d);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        Some(out)
    }
}

/// Polices de secours d'un PDF, chargées au premier caractère qui en a besoin.
#[derive(Default)]
pub struct Secours {
    polices: Vec<(&'static str, Option<Police>)>,
    vus: HashMap<(char, Style), Option<(usize, u16, f32)>>,
}

impl Secours {
    /// (police, numéro du dessin, largeur pour 1000) ; `None` si Windows n'a pas ce caractère.
    pub fn dessin(&mut self, c: char, s: Style) -> Option<(usize, u16, f32)> {
        if let Some(r) = self.vus.get(&(c, s)) {
            return *r;
        }
        let r = match s {
            Style::Normal => &[],
            Style::Gras => GRAS,
            Style::Fixe => FIXE,
        }
        .iter()
        .chain(NORMAL)
        .find_map(|n| {
            let k = self.polices.iter().position(|p| p.0 == *n).unwrap_or_else(|| {
                let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("Fonts");
                let p = std::fs::read(dir.join(n)).ok().map(|data| Police { data, ids: HashMap::new(), ordre: Vec::new() });
                self.polices.push((n, p));
                self.polices.len() - 1
            });
            let (g, w) = self.polices[k].1.as_mut()?.dessin(c)?;
            Some((k, g, w))
        });
        self.vus.insert((c, s), r);
        r
    }

    /// Objets PDF des polices utilisées, à partir du numéro `premier` : (nom de la ressource,
    /// numéro de l'objet), puis le corps de chaque objet.
    pub fn objets(&self, premier: usize) -> (Vec<(String, usize)>, Vec<Vec<u8>>) {
        let (mut noms, mut corps) = (Vec::new(), Vec::new());
        for (k, p) in self.polices.iter().enumerate() {
            let Some(p) = p.1.as_ref().filter(|p| !p.ordre.is_empty()) else { continue };
            let Some(ttf) = p.reduire() else { continue };
            let n = premier + corps.len();
            noms.push((format!("S{k}"), n));
            let nom = format!("VIEWER+Secours{k}");
            let l: Vec<String> = p.ordre.iter().map(|o| format!("{:.0}", o.2)).collect();
            corps.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{nom} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>", n + 1, n + 4).into_bytes());
            corps.push(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{nom} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /CIDToGIDMap /Identity /DW 1000 /W [1 [{}]] >>", n + 2, l.join(" ")).into_bytes());
            corps.push(format!("<< /Type /FontDescriptor /FontName /{nom} /Flags 4 /FontBBox [-500 -300 1500 1100] /ItalicAngle 0 /Ascent 1000 /Descent -250 /CapHeight 700 /StemV 80 /FontFile2 {} 0 R >>", n + 3).into_bytes());
            corps.push(flux(&ttf, &format!("/Length1 {} ", ttf.len())));
            let mut m = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
            for (j, bloc) in p.ordre.chunks(100).enumerate() {
                m.push_str(&format!("{} beginbfchar\n", bloc.len()));
                for (i, o) in bloc.iter().enumerate() {
                    let u: String = o.1.encode_utf16(&mut [0; 2]).iter().map(|v| format!("{v:04X}")).collect();
                    m.push_str(&format!("<{:04X}> <{u}>\n", j * 100 + i + 1));
                }
                m.push_str("endbfchar\n");
            }
            m.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
            corps.push(flux(m.as_bytes(), ""));
        }
        (noms, corps)
    }
}

/// Flux PDF compressé.
fn flux(d: &[u8], extra: &str) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(d);
    let z = z.finish().unwrap_or_default();
    let mut b = format!("<< /Length {} {extra}/Filter /FlateDecode >>\nstream\n", z.len()).into_bytes();
    b.extend_from_slice(&z);
    b.extend_from_slice(b"\nendstream");
    b
}
