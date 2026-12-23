use socle::tr;
use std::path::Path;

/// Virgule décimale en français, point ailleurs.
pub fn dec(s: String) -> String {
    if socle::i18n::current() == "fr" { s.replace('.', ",") } else { s }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Image,
    Pdf,
    Docx,
    Text,
    Audio,
    Video,
    /// Archive ZIP : liste du contenu
    Zip,
    /// Bande dessinée : pages (images) dans un ZIP
    Cbz,
    Unknown,
}

pub const IMAGE: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "webp", "gif", "bmp", "ico", "tif", "tiff", "heic", "heif", "avif", "jxr", "wdp", "hdp", "dds", "dng", "cr2", "cr3", "nef",
    "nrw", "arw", "raf", "orf", "rw2", "pef", "srw",
];
pub const AUDIO: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "wma", "ogg"];
pub const VIDEO: &[&str] = &["mp4", "mov", "m4v", "mkv", "avi", "wmv", "webm"];
pub const TEXT: &[&str] = &[
    "txt", "md", "log", "csv", "json", "toml", "yaml", "yml", "ini", "cfg", "xml", "html", "htm", "css", "js", "ts", "tsx", "jsx", "rs", "py",
    "c", "h", "cpp", "hpp", "cs", "java", "go", "sh", "ps1", "bat", "sql", "lua", "gd", "kt", "swift", "php", "rb", "srt", "vtt",
];
pub const ALL_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tif", "tiff", "heic", "heif", "avif", "mp3", "wav", "m4a", "aac", "flac", "wma", "mp4", "mov", "m4v", "mkv",
    "avi", "wmv", "pdf", "docx", "cbz", "txt", "md", "log", "csv", "json", "toml", "yaml", "yml", "ini", "xml", "rs", "py", "js", "ts", "css",
];
pub const DIALOG_PATTERN: &str = "*.heic;*.heif;*.avif;*.dng;*.cr2;*.nef;*.arw;*.srt;*.vtt;*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.ico;*.tif;*.tiff;*.mp3;*.wav;*.m4a;*.aac;*.flac;*.wma;*.mp4;*.mov;*.m4v;*.mkv;*.avi;*.wmv;*.pdf;*.docx;*.cbz;*.zip;*.txt;*.md;*.log;*.csv;*.json;*.toml;*.yaml;*.yml;*.ini;*.xml;*.css;*.js;*.ts;*.rs;*.py;*.c;*.cpp;*.h;*.cs;*.java;*.go;*.sh;*.ps1;*.bat;*.sql;*.lua;*.gd";

/// Formats d'image lisibles : la liste du lecteur plus celle du socle (PSD, EXR, SVG, JXL, TGA, QOI, HDR…).
fn is_image(e: &str) -> bool {
    static ALL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    IMAGE.contains(&e) || ALL.get_or_init(socle::images::extensions).contains(&e)
}

/// Toutes les extensions prises en charge (« Ouvrir avec »).
pub fn all_exts() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = ALL_EXTS.to_vec();
    for e in socle::images::extensions() {
        if !v.contains(&e) {
            v.push(e);
        }
    }
    v
}

/// Filtre de la boîte « Ouvrir ».
pub fn dialog_pattern() -> String {
    let mut s = DIALOG_PATTERN.to_string();
    for e in socle::images::extensions() {
        let pat = format!("*.{e}");
        if !s.split(';').any(|x| x == pat) {
            s.push(';');
            s.push_str(&pat);
        }
    }
    s
}

pub fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn of(p: &Path) -> Kind {
    let e = ext(p);
    let e = e.as_str();
    if is_image(e) {
        Kind::Image
    } else if e == "pdf" {
        Kind::Pdf
    } else if e == "docx" {
        Kind::Docx
    } else if AUDIO.contains(&e) {
        Kind::Audio
    } else if VIDEO.contains(&e) {
        Kind::Video
    } else if e == "zip" {
        Kind::Zip
    } else if e == "cbz" {
        Kind::Cbz
    } else if TEXT.contains(&e) || e.is_empty() {
        Kind::Text
    } else {
        Kind::Unknown
    }
}

pub fn supported(p: &Path) -> bool {
    of(p) != Kind::Unknown
}

/// Pages web : Viewer sait les montrer en texte si on les lui donne explicitement (boîte
/// « Ouvrir », glisser-déposer), mais elles vont dans le navigateur : jamais proposées par défaut
/// (fichiers voisins, `--formats`, `--extensions`, « Ouvrir avec »).
pub const NAVIGATEUR: &[&str] = &["html", "htm"];

/// Fichier que Viewer ouvre par défaut.
pub fn par_defaut(p: &Path) -> bool {
    // un ZIP reste à l'explorateur de fichiers : lu seulement si on le donne explicitement
    supported(p) && !NAVIGATEUR.contains(&ext(p).as_str()) && of(p) != Kind::Zip
}

/// Toutes les extensions que Viewer ouvre par défaut, triées.
pub fn lues() -> Vec<String> {
    let mut v: Vec<String> = [IMAGE, AUDIO, VIDEO, TEXT, &["pdf", "docx", "cbz"]].iter().flat_map(|l| l.iter().map(|e| e.to_string())).collect();
    v.extend(socle::images::extensions().into_iter().map(|e| e.to_string()));
    v.retain(|e| !NAVIGATEUR.contains(&e.as_str()));
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    #[test]
    fn pages_web_jamais_par_defaut() {
        for e in ["html", "htm"] {
            assert!(supported(Path::new(&format!("a.{e}"))), "l'ouverture explicite reste possible");
            assert!(!par_defaut(Path::new(&format!("a.{e}"))));
            assert!(!lues().iter().any(|x| x == e) && !all_exts().contains(&e) && !dialog_pattern().contains(&format!("*.{e}")));
        }
        assert!(par_defaut(Path::new("a.md")) && lues().iter().any(|x| x == "md"));
        // tout ce qu'on inscrit dans « Ouvrir avec » est lu par défaut
        let lues = lues();
        assert!(all_exts().iter().all(|e| lues.iter().any(|l| l == e)));
    }

    #[test]
    fn tri_naturel() {
        let mut v = ["img10.jpg", "IMG2.jpg", "img1.jpg", "img02.jpg", "img.jpg", "a 100.png", "a 99.png", "Été.png", "img10b.jpg", "img2 (2).jpg", "20251103_99999999999999999999.jpg", "9.jpg"];
        v.sort_by_cached_key(|n| cle_naturelle(n));
        assert_eq!(v, ["9.jpg", "20251103_99999999999999999999.jpg", "a 99.png", "a 100.png", "img.jpg", "img1.jpg", "img2 (2).jpg", "img02.jpg", "IMG2.jpg", "img10.jpg", "img10b.jpg", "Été.png"]);
    }

    #[test]
    fn voisins_sans_pages_web() {
        let d = std::env::temp_dir().join(format!("viewer-voisins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in ["a.md", "b.html", "c.htm", "d.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        let n: Vec<String> = neighbours(&d).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(n, ["a.md", "d.txt"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Couleur de la pastille d'onglet, comme sur les maquettes.
pub fn label(k: Kind) -> &'static str {
    match k {
        Kind::Image => "Image",
        Kind::Pdf => "PDF",
        Kind::Docx => "Word",
        Kind::Text => tr!("Texte"),
        Kind::Audio => "Audio",
        Kind::Video => tr!("Vidéo"),
        Kind::Zip => tr!("Archive"),
        Kind::Cbz => "CBZ",
        Kind::Unknown => tr!("Fichier"),
    }
}

pub fn human_size(b: u64) -> String {
    let f = b as f64;
    if f < 1024.0 {
        tr!("{v} o", v = b)
    } else if f < 1024.0 * 1024.0 {
        tr!("{v} Ko", v = format!("{:.0}", f / 1024.0))
    } else if f < 1024.0 * 1024.0 * 1024.0 {
        tr!("{v} Mo", v = dec(format!("{:.1}", f / 1048576.0)))
    } else {
        tr!("{v} Go", v = dec(format!("{:.2}", f / 1073741824.0)))
    }
}

pub fn hms(t: f64) -> String {
    // Arrondi au dixième AVANT le découpage (sinon 59,96 s s'affiche « 00:60,0 »)
    let tenths = (t.max(0.0) * 10.0).round() as u64;
    let (m, s) = (tenths / 600, (tenths % 600) as f64 / 10.0);
    if m >= 60 {
        dec(format!("{}:{:02}:{:04.1}", m / 60, m % 60, s))
    } else {
        dec(format!("{:02}:{:04.1}", m, s))
    }
}

fn est_provisoire(p: &Path) -> bool {
    p.file_stem().is_some_and(|s| s.to_string_lossy().ends_with(".viewer-tmp"))
}

/// Fichiers pris en charge dans un dossier (tri par nom).
pub fn neighbours(dir: &Path) -> Vec<std::path::PathBuf> {
    // le dossier donne déjà le type : une question au disque seulement pour un lien
    let fichier = |e: &std::fs::DirEntry| e.file_type().is_ok_and(|t| t.is_file() || t.is_symlink() && e.path().is_file());
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().filter(fichier).map(|e| e.path()).filter(|q| par_defaut(q) && !est_provisoire(q)).collect())
        .unwrap_or_default();
    v.sort_by_cached_key(|q| cle_naturelle(&q.file_name().unwrap_or_default().to_string_lossy()));
    v
}

/// Clé du tri « naturel » (img2 avant img10), le même que dans Files : les nombres sont comparés
/// par leur valeur (longueur sans les zéros de tête, puis chiffres), le reste en minuscules.
/// Le nom complet départage « img2 » et « img02 ».
pub fn cle_naturelle(nom: &str) -> (Vec<(u32, String)>, String) {
    let bas = nom.to_lowercase();
    let mut v = Vec::new();
    let mut it = bas.chars().peekable();
    while let Some(c) = it.next() {
        if !c.is_ascii_digit() {
            v.push((c as u32, String::new()));
            continue;
        }
        let mut n = String::from(c);
        while let Some(d) = it.next_if(|d| d.is_ascii_digit()) {
            n.push(d);
        }
        let n = n.trim_start_matches('0');
        // rang du chiffre « 0 », puis longueur et valeur
        v.push(('0' as u32, format!("{:08}{n}", n.len())));
    }
    (v, bas)
}

/// Marque des fichiers en cours d'écriture (« film (compressé).1.viewer-tmp.mp4 »).
pub const PROVISOIRE: &str = "viewer-tmp";

/// « nom.ext » → « nom (2).ext » si déjà pris.
pub fn free_path(dir: &Path, stem: &str, ext: &str) -> std::path::PathBuf {
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{stem} ({i}).{ext}"));
        i += 1;
    }
    p
}
