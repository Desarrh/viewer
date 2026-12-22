//! Archives ZIP : lister le contenu, et feuilleter les images d'un CBZ (des pages dans un ZIP).
//! Rien n'est extrait sur le disque.

use socle::tr;
use std::io::Read;
use std::path::Path;

pub struct Entree {
    pub nom: String,
    pub taille: u64,
    /// « 14/09/2026 07:12 », vide si l'archive ne le dit pas
    pub date: String,
}

/// Au plus ce nombre d'entrées listées, et cette taille pour une page de CBZ.
const MAX_ENTREES: usize = 200_000;
const MAX_PAGE: u64 = 256 << 20;

fn ouvrir(p: &Path) -> Result<zip::ZipArchive<std::io::BufReader<std::fs::File>>, String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| e.to_string())
}

/// Commence comme un ZIP ? (extension inconnue : .jar, .apk…)
pub fn est_zip(debut: &[u8]) -> bool {
    debut.starts_with(b"PK\x03\x04") || debut.starts_with(b"PK\x05\x06")
}

/// Fichiers de l'archive, triés comme dans un dossier (img2 avant img10).
pub fn lister(p: &Path) -> Result<Vec<Entree>, String> {
    let mut z = ouvrir(p)?;
    let fr = socle::i18n::current() == "fr";
    let mut v = Vec::new();
    for i in 0..z.len().min(MAX_ENTREES) {
        let Ok(e) = z.by_index_raw(i) else { continue };
        if e.is_dir() {
            continue;
        }
        let Ok(nom) = e.name().map(|n| n.replace('\\', "/")) else { continue };
        let date = e.last_modified().filter(|d| d.year() > 1980).map(|d| {
            let (a, b) = if fr { (d.day(), d.month()) } else { (d.month(), d.day()) };
            format!("{a:02}/{b:02}/{} {:02}:{:02}", d.year(), d.hour(), d.minute())
        });
        v.push(Entree { nom, taille: e.size(), date: date.unwrap_or_default() });
    }
    v.sort_by_cached_key(|e| crate::kind::cle_naturelle(&e.nom));
    Ok(v)
}

/// Pages d'un CBZ : les images, dans l'ordre.
pub fn pages(p: &Path) -> Result<Vec<String>, String> {
    const IMG: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"];
    let v: Vec<String> = lister(p)?.into_iter().map(|e| e.nom).filter(|n| IMG.contains(&crate::kind::ext(Path::new(n)).as_str()) && !n.starts_with("__MACOSX")).collect();
    if v.is_empty() { Err(tr!("aucune image dans cette archive").into()) } else { Ok(v) }
}

pub fn page(p: &Path, nom: &str) -> Result<image::RgbaImage, String> {
    let mut z = ouvrir(p)?;
    // les « \ » ont pu être changés en « / » dans la liste
    let i = (0..z.len()).find(|i| z.name_for_index(*i).is_some_and(|n| n.is_ok_and(|n| n.replace('\\', "/") == nom))).ok_or(socle::tr!("page introuvable"))?;
    let e = z.by_index(i).map_err(|e| e.to_string())?;
    let mut b = Vec::new();
    e.take(MAX_PAGE).read_to_end(&mut b).map_err(|e| e.to_string())?;
    let r = image::ImageReader::new(std::io::Cursor::new(&b[..])).with_guessed_format().map_err(|e| e.to_string())?;
    r.decode().map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn liste_et_pages() {
        let p = std::env::temp_dir().join(format!("viewer-archive-{}.cbz", std::process::id()));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        for (n, w) in [("ch/p10.png", 10), ("ch/p2.png", 2), ("ch/p1.png", 1)] {
            let mut b = std::io::Cursor::new(Vec::new());
            image::RgbaImage::new(w, 3).write_to(&mut b, image::ImageFormat::Png).unwrap();
            z.start_file(n, o).unwrap();
            z.write_all(b.get_ref()).unwrap();
        }
        z.start_file("ch/infos.xml", o).unwrap();
        z.write_all(b"<a/>").unwrap();
        z.add_directory("vide", o).unwrap();
        z.finish().unwrap();
        let l: Vec<String> = lister(&p).unwrap().into_iter().map(|e| e.nom).collect();
        assert_eq!(l, ["ch/infos.xml", "ch/p1.png", "ch/p2.png", "ch/p10.png"]);
        let pg = pages(&p).unwrap();
        assert_eq!(pg, ["ch/p1.png", "ch/p2.png", "ch/p10.png"]);
        assert_eq!(page(&p, &pg[2]).unwrap().dimensions(), (10, 3));
        assert!(est_zip(&std::fs::read(&p).unwrap()));
        std::fs::write(&p, b"PK\x03\x04n'importe quoi").unwrap();
        assert!(lister(&p).is_err() && pages(&p).is_err());
        let _ = std::fs::remove_file(&p);
    }
}
