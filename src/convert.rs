//! Conversions en « graphe à pivots », à la manière de ConvertX / VERT :
//! chaque format d'entrée se décode vers un pivot (image, son PCM, suite d'images,
//! document, texte) et chaque format de sortie s'encode depuis un pivot.
//! Les cibles proposées se déduisent donc du graphe au lieu d'être codées une à une,
//! et ajouter un format = ajouter un décodeur ou un encodeur.

use crate::kind::{Kind, free_path};
use socle::tr;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Png,
    Jpg,
    Webp,
    Bmp,
    Tiff,
    Ico,
    Gif,
    Wav,
    Mp3,
    Txt,
    Md,
    Html,
    Pdf,
    Mp4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hub {
    Raster,
    Pcm,
    Frames,
    Doc,
    Text,
    /// Flux vidéo décodé (réencodage H.264)
    Stream,
}

impl Target {
    pub fn ext(self) -> &'static str {
        match self {
            Target::Png => "png",
            Target::Jpg => "jpg",
            Target::Webp => "webp",
            Target::Bmp => "bmp",
            Target::Tiff => "tiff",
            Target::Ico => "ico",
            Target::Gif => "gif",
            Target::Wav => "wav",
            Target::Mp3 => "mp3",
            Target::Txt => "txt",
            Target::Md => "md",
            Target::Html => "html",
            Target::Pdf => "pdf",
            Target::Mp4 => "mp4",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Target::Md => "Markdown",
            Target::Tiff => "TIFF",
            _ => match self.ext() {
                "png" => "PNG",
                "jpg" => "JPG",
                "webp" => "WEBP",
                "bmp" => "BMP",
                "ico" => "ICO",
                "gif" => "GIF",
                "wav" => "WAV",
                "mp3" => "MP3",
                "txt" => "TXT",
                "pdf" => "PDF",
                "mp4" => "MP4",
                _ => "HTML",
            },
        }
    }
    pub fn hint(self, k: Kind) -> &'static str {
        match (self, k) {
            (Target::Gif, Kind::Video) => tr!("animation"),
            (Target::Png, Kind::Video) => tr!("image actuelle"),
            (Target::Mp3, Kind::Video) => tr!("extraire le son"),
            (Target::Txt, Kind::Pdf) => tr!("texte des pages"),
            (Target::Html, Kind::Pdf) => tr!("texte, page web"),
            (_, Kind::Pdf) => tr!("une image par page"),
            (Target::Png, _) => tr!("sans perte"),
            (Target::Jpg, _) => tr!("léger, photos"),
            (Target::Webp, _) => tr!("web, très léger"),
            (Target::Mp4, _) => tr!("plus léger (H.264)"),
            (Target::Pdf, Kind::Docx) => tr!("mise en page intégrée"),
            (Target::Pdf, Kind::Image) => tr!("page A4, à envoyer"),
            (Target::Pdf, _) => tr!("document imprimable"),
            (Target::Bmp, _) => tr!("brut"),
            (Target::Tiff, _) => tr!("impression"),
            (Target::Ico, _) => tr!("icône 256 px"),
            (Target::Gif, _) => tr!("image fixe"),
            (Target::Wav, _) => tr!("sans perte"),
            (Target::Mp3, _) => tr!("compressé"),
            (Target::Txt, _) => tr!("texte brut"),
            (Target::Md, _) => tr!("titres, listes"),
            (Target::Html, _) => tr!("page web"),
        }
    }
    fn hub(self, k: Kind) -> Hub {
        match self {
            Target::Wav | Target::Mp3 => Hub::Pcm,
            Target::Mp4 => Hub::Stream,
            Target::Pdf if k == Kind::Docx => Hub::Doc,
            Target::Pdf if k == Kind::Image => Hub::Raster,
            Target::Pdf => Hub::Text,
            Target::Gif if k == Kind::Video => Hub::Frames,
            Target::Txt | Target::Md | Target::Html if k == Kind::Docx => Hub::Doc,
            Target::Txt | Target::Md | Target::Html => Hub::Text,
            _ => Hub::Raster,
        }
    }
}

fn decoders(k: Kind) -> &'static [Hub] {
    match k {
        Kind::Image => &[Hub::Raster],
        Kind::Pdf => &[Hub::Raster, Hub::Text],
        Kind::Audio => &[Hub::Pcm],
        Kind::Video => &[Hub::Stream, Hub::Frames, Hub::Pcm, Hub::Raster],
        Kind::Docx => &[Hub::Doc],
        Kind::Text => &[Hub::Text],
        Kind::Zip | Kind::Cbz | Kind::Unknown => &[],
    }
}

fn encoders(h: Hub) -> &'static [Target] {
    match h {
        Hub::Raster => &[Target::Pdf, Target::Png, Target::Jpg, Target::Webp, Target::Bmp, Target::Tiff, Target::Ico, Target::Gif],
        Hub::Pcm => &[Target::Mp3, Target::Wav],
        Hub::Frames => &[Target::Gif],
        Hub::Doc => &[Target::Pdf, Target::Txt, Target::Md, Target::Html],
        Hub::Text => &[Target::Pdf, Target::Html, Target::Txt],
        Hub::Stream => &[Target::Mp4],
    }
}

/// Formats possibles pour le contenu d'un dossier (lot) : ceux qui s'appliquent à au moins un fichier.
pub fn targets_dossier(dir: &Path, recursif: bool) -> Vec<Target> {
    crate::lot::formats(&crate::lot::lister(dir, recursif, None)).into_iter().map(|f| f.0).collect()
}

/// Cibles possibles pour un type d'entrée (sans le format d'origine).
pub fn targets(k: Kind, src_ext: &str) -> Vec<Target> {
    let mut v: Vec<Target> = Vec::new();
    for h in decoders(k) {
        for t in encoders(*h) {
            if !v.contains(t) && !((t.ext() == src_ext && *t != Target::Mp4) || (src_ext == "jpeg" && *t == Target::Jpg) || (src_ext == "tif" && *t == Target::Tiff)) {
                // Une image fixe en PNG/JPG depuis une vidéo : seul PNG est utile.
                if k == Kind::Video && *h == Hub::Raster && *t != Target::Png {
                    continue;
                }
                if *h == Hub::Raster && *t == Target::Pdf && k != Kind::Image {
                    continue;
                }
                if k == Kind::Pdf && matches!(t, Target::Ico | Target::Gif | Target::Tiff | Target::Bmp) {
                    continue;
                }
                v.push(*t);
            }
        }
    }
    v
}

#[derive(Clone)]
pub struct Opts {
    pub jpg_quality: u8,
    pub mp3_kbps: u32,
    pub gif_fps: f64,
    pub gif_width: u32,
    pub pdf_width: u32,
    pub webp_quality: u8,
    pub mp4_height: u32,
    pub mp4_kbps: u32,
    /// Image → PDF : rendu « document scanné », et assemblage de plusieurs images en un seul PDF
    pub pdf_scan: bool,
    pub pdf_merge: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { jpg_quality: 88, mp3_kbps: 192, gif_fps: 12.0, gif_width: 480, pdf_width: 1654, webp_quality: 82, mp4_height: 1080, mp4_kbps: 6000, pdf_scan: false, pdf_merge: true }
    }
}

/// Ce qu'il faut savoir de la source (dont les modifications en cours).
pub struct Source {
    pub path: PathBuf,
    pub kind: Kind,
    pub image: Option<std::sync::Arc<image::RgbaImage>>,
    pub text: Option<String>,
    pub range: Option<(f64, f64)>,
    pub at: f64,
    pub duration: f64,
    /// Dossier de sortie (conversion d'un dossier) ; sinon à côté du fichier
    pub out_dir: Option<PathBuf>,
}

/// Un travail a été arrêté par l'utilisateur : `progress` déroule la pile avec ce marqueur (sans
/// passer par le journal de plantage), et les fichiers provisoires sont effacés au passage.
pub struct Annule;

/// À appeler depuis `progress` quand l'arrêt est demandé.
pub fn arreter() -> ! {
    std::panic::resume_unwind(Box::new(Annule))
}

/// Fichier ou dossier en cours d'écriture, effacé s'il n'a pas reçu son nom définitif.
struct Provisoire(PathBuf);
impl Drop for Provisoire {
    fn drop(&mut self) {
        let _ = if self.0.is_dir() { std::fs::remove_dir_all(&self.0) } else { std::fs::remove_file(&self.0) };
    }
}

/// Écrit `dir\stem.ext` (ou « stem (2).ext » s'il est pris) sous un nom provisoire, renommé à la
/// fin : un travail interrompu ne laisse jamais un fichier incomplet qui a l'air bon.
/// `ext` vide : un dossier.
pub fn produire(dir: &Path, stem: &str, ext: &str, f: impl FnOnce(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let libre = |stem: &str| if ext.is_empty() { free_path(dir, stem, "").with_extension("") } else { free_path(dir, stem, ext) };
    let tmp = Provisoire(libre(&format!("{stem}.{n}.{}", crate::kind::PROVISOIRE)));
    f(&tmp.0)?;
    let fin = libre(stem);
    std::fs::rename(&tmp.0, &fin).map_err(|e| e.to_string())?;
    Ok(fin)
}

/// Remplace `path` par ce que `f` écrit : l'original n'est touché qu'une fois tout écrit.
pub fn remplacer(path: &Path, f: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let tmp = Provisoire(free_path(path.parent().unwrap_or(Path::new(".")), &format!("{stem}.{}", crate::kind::PROVISOIRE), &crate::kind::ext(path)));
    f(&tmp.0)?;
    std::fs::rename(&tmp.0, path).map_err(|e| e.to_string())
}

pub fn run(src: &Source, t: Target, o: &Opts, progress: &dyn Fn(f32)) -> Result<Vec<PathBuf>, String> {
    let path = src.path.to_string_lossy().to_string();
    let dir = src.out_dir.clone().unwrap_or_else(|| src.path.parent().unwrap_or(Path::new(".")).to_path_buf());
    let stem = src.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "sortie".into());
    let out = |f: &dyn Fn(&Path) -> Result<(), String>| produire(&dir, &stem, t.ext(), f).map(|p| vec![p]);
    match t.hub(src.kind) {
        Hub::Raster => {
            if src.kind == Kind::Pdf {
                return produire(&dir, &format!("{stem}-pages"), "", |folder| {
                    crate::pdf::exporter(&path, folder, o.pdf_width, t.ext(), &|img, p| save_raster(img, p, t, o), progress)
                })
                .map(|p| vec![p]);
            }
            // GIF animé → WebP animé
            if t == Target::Webp && src.image.is_none() && crate::kind::ext(&src.path) == "gif" && crate::retouche::est_anime(&src.path) {
                return out(&|p| std::fs::write(p, crate::retouche::gif_vers_webp(&src.path, o.webp_quality, progress)?).map_err(|e| e.to_string()));
            }
            let img = if src.kind == Kind::Video {
                let mut f = crate::media::video_frames(&path, src.at, src.at + 0.5, 1.0, 0, &|_| {}).map_err(|e| message(&e))?;
                if f.is_empty() {
                    return Err(tr!("aucune image à cet instant").into());
                }
                std::sync::Arc::new(f.remove(0))
            } else {
                match &src.image {
                    Some(i) => i.clone(),
                    None => std::sync::Arc::new(crate::wic::open_any(&src.path)?),
                }
            };
            let stem = if src.kind == Kind::Video { format!("{stem} {}", crate::kind::hms(src.at).replace(':', "m")) } else { stem.clone() };
            let infos = if src.kind == Kind::Image { crate::meta::infos(&src.path, false) } else { Default::default() };
            let p = produire(&dir, &stem, t.ext(), |p| {
                if t == Target::Pdf {
                    return crate::pdfgen::images_to_pdf(&[crate::pdfgen::page_of(&img, o.pdf_scan)], p, 85);
                }
                save_raster(&img, p, t, o)?;
                infos.poser(p, img.dimensions())
            })?;
            progress(1.0);
            Ok(vec![p])
        }
        Hub::Pcm => {
            // MP3 en flux quand c'est possible : une vidéo d'une heure ne passe pas par 700 Mo de PCM
            if t == Target::Mp3 {
                let fait = std::cell::Cell::new(false);
                let r = out(&|p| match crate::media::write_mp3_stream(&path, src.range, &p.to_string_lossy(), o.mp3_kbps, progress) {
                    Ok(true) => {
                        progress(1.0);
                        fait.set(true);
                        Ok(())
                    }
                    Ok(false) => Err(String::new()),
                    Err(e) => {
                        fait.set(true);
                        Err(tr!("encodeur MP3 de Windows : {e}", e = message(&e)))
                    }
                });
                if fait.get() {
                    return r;
                }
            }
            let pcm = crate::media::decode_pcm(&path, src.range, &|f| progress(f * 0.5)).map_err(|e| message(&e))?;
            if pcm.samples.is_empty() {
                return Err(tr!("aucune piste audio").into());
            }
            out(&|p| {
                let ps = p.to_string_lossy();
                if t == Target::Wav { crate::media::write_wav(&pcm, &ps) } else { crate::media::write_mp3(&pcm, &ps, o.mp3_kbps, &|f| progress(0.5 + f * 0.5)).map_err(|e| tr!("encodeur MP3 de Windows : {e}", e = message(&e))) }
            })
        }
        Hub::Frames => {
            let (t0, t1) = src.range.unwrap_or((src.at, (src.at + 5.0).min(src.duration.max(src.at + 0.1))));
            out(&|p| {
                // chaque image est écrite dès qu'elle est décodée : une seule en mémoire
                let (mut gif, mut echec) = (None, None);
                crate::media::images_video(&path, t0, t1, o.gif_fps, o.gif_width, &mut |img, f| {
                    let r = (|| {
                        let g = match &mut gif {
                            Some(g) => g,
                            None => gif.insert(EcritGif::new(p, img.dimensions(), gif::Repeat::Infinite, false)?),
                        };
                        g.ajouter(img, (100.0 / o.gif_fps).round() as u16)
                    })();
                    progress(f);
                    echec = r.err();
                    echec.is_none()
                })
                .map_err(|e| message(&e))?;
                match echec {
                    Some(e) => Err(e),
                    None if gif.is_none() => Err(tr!("aucune image dans la plage").into()),
                    None => Ok(()),
                }
            })
        }
        Hub::Stream => {
            let (t0, t1) = src.range.unwrap_or((0.0, 1e9)); // sans plage : jusqu'à la fin du fichier
            let suffix = if src.range.is_some() { tr!("extrait") } else { tr!("compressé") };
            produire(&dir, &format!("{stem} ({suffix})"), "mp4", |p| crate::montage::transcode(&path, &p.to_string_lossy(), t0, t1, o.mp4_height, o.mp4_kbps, progress).map_err(|e| message(&e))).map(|p| vec![p])
        }
        Hub::Doc => {
            if t == Target::Pdf {
                progress(0.1);
                return out(&|p| {
                    if crate::pdfgen::word_export(&src.path, p, progress).is_err() {
                        let b = crate::docx::parse(&path)?;
                        crate::pdfgen::docx_to_pdf(&b, p)?;
                    }
                    progress(1.0);
                    Ok(())
                });
            }
            let b = crate::docx::parse(&path)?;
            let s = match t {
                Target::Txt => crate::docx::to_txt(&b),
                Target::Md => crate::docx::to_md(&b),
                _ => crate::docx::to_html(&b, &stem),
            };
            out(&|p| std::fs::write(p, &s).map_err(|e| e.to_string()))
        }
        Hub::Text => {
            let text = match &src.text {
                Some(s) => s.clone(),
                None if src.kind == Kind::Pdf => {
                    let pages = crate::pdf::page_texts(&path)?;
                    if pages.iter().all(|p| p.trim().is_empty()) {
                        return Err(tr!("pas de texte (scan ?)").into());
                    }
                    pages.iter().enumerate().map(|(i, t)| format!("--- Page {} ---\n{t}\n", i + 1)).collect::<Vec<_>>().join("\n")
                }
                // même lecture qu'à l'ouverture : UTF-8, UTF-16 ou Windows-1252
                None => crate::textdoc::decode(&std::fs::read(&src.path).map_err(|e| e.to_string())?, false).ok_or(tr!("fichier binaire"))?.text,
            };
            if t == Target::Pdf {
                return out(&|p| crate::pdfgen::text_to_pdf(&text, p));
            }
            let s = if t == Target::Html {
                format!(
                    "<!doctype html><html lang=\"{2}\"><meta charset=\"utf-8\"><title>{0}</title><body><pre style=\"font:14px Consolas,monospace;white-space:pre-wrap\">{1}</pre></body></html>\n",
                    crate::docx::esc(&stem),
                    crate::docx::esc(&text),
                    socle::i18n::current()
                )
            } else {
                text
            };
            out(&|p| std::fs::write(p, &s).map_err(|e| e.to_string()))
        }
    }
}

/// GIF écrit image par image. Optimisé : seuls les pixels qui changent d'une image à l'autre sont
/// écrits (les autres sont transparents et laissent voir l'image précédente), comme gifsicle ou
/// ezgif : souvent 3 à 10 fois plus petit. `transparent` : le GIF a de vrais trous, chaque image
/// est alors écrite entière.
pub struct EcritGif {
    enc: gif::Encoder<std::io::BufWriter<std::fs::File>>,
    vue: Option<image::RgbaImage>,
    transparent: bool,
}

impl EcritGif {
    pub fn new(p: &Path, (w, h): (u32, u32), boucle: gif::Repeat, transparent: bool) -> Result<EcritGif, String> {
        let (Ok(w), Ok(h)) = (u16::try_from(w), u16::try_from(h)) else { return Err(tr!("GIF : 65 535 px max").into()) };
        let f = std::fs::File::create(p).map_err(|e| e.to_string())?;
        let mut enc = gif::Encoder::new(std::io::BufWriter::new(f), w, h, &[]).map_err(|e| e.to_string())?;
        enc.set_repeat(boucle).map_err(|e| e.to_string())?;
        Ok(EcritGif { enc, vue: None, transparent })
    }

    /// `delai` en centièmes de seconde.
    pub fn ajouter(&mut self, fr: image::RgbaImage, delai: u16) -> Result<(), String> {
        let (w, h) = (fr.width() as u16, fr.height() as u16);
        let mut px = fr.as_raw().clone();
        let change = |d: &[u8], s: &[u8]| (0..3).map(|c| (d[c] as i32 - s[c] as i32).abs()).sum::<i32>() >= 18;
        if let Some(vue) = self.vue.as_mut().filter(|_| !self.transparent) {
            for (d, v) in px.as_chunks_mut::<4>().0.iter_mut().zip(vue.as_mut().as_chunks_mut::<4>().0) {
                // l'image « vue » = la précédente + les pixels changés
                if change(d, v) { v.copy_from_slice(d) } else { d[3] = 0 }
            }
        } else {
            self.vue = Some(fr);
        }
        let mut frame = gif::Frame::from_rgba_speed(w, h, &mut px, 10);
        frame.delay = delai;
        frame.dispose = if self.transparent { gif::DisposalMethod::Background } else { gif::DisposalMethod::Keep };
        self.enc.write_frame(&frame).map_err(|e| e.to_string())
    }
}

#[cfg(any(test, feature = "dev"))] // jeux d'essai
pub fn write_gif(p: &Path, frames: &[image::RgbaImage], fps: f64, progress: &dyn Fn(f32)) -> Result<(), String> {
    let Some(first) = frames.first() else { return Err(tr!("aucune image").into()) };
    let mut g = EcritGif::new(p, first.dimensions(), gif::Repeat::Infinite, false)?;
    for (i, fr) in frames.iter().enumerate() {
        g.ajouter(fr.clone(), (100.0 / fps).round() as u16)?;
        progress((i + 1) as f32 / frames.len() as f32);
    }
    Ok(())
}

/// Texte d'une erreur de Windows, qui est parfois vide.
pub fn message(e: &windows::core::Error) -> String {
    let m = e.message();
    if m.trim().is_empty() { tr!("erreur Windows {c}", c = format!("{:#010X}", e.code().0)) } else { m.trim().to_string() }
}

/// Image posée sur du blanc, pour les formats sans transparence.
pub fn sur_blanc(img: &image::RgbaImage) -> image::RgbImage {
    let mut o = image::RgbImage::new(img.width(), img.height());
    for (o, p) in o.pixels_mut().zip(img.pixels()) {
        let a = p[3] as u32;
        *o = if a == 255 { image::Rgb([p[0], p[1], p[2]]) } else { image::Rgb([0, 1, 2].map(|c| ((p[c] as u32 * a + 255 * (255 - a) + 127) / 255) as u8)) };
    }
    o
}

/// Format d'enregistrement d'une image retouchée ; `None` : Viewer lit ce format sans l'écrire.
pub fn format_ecrit(ext: &str) -> Option<Target> {
    Some(match ext {
        "jpg" | "jpeg" | "jpe" | "jfif" => Target::Jpg,
        "webp" => Target::Webp,
        "bmp" | "dib" => Target::Bmp,
        "tif" | "tiff" => Target::Tiff,
        "ico" => Target::Ico,
        "gif" => Target::Gif,
        "png" => Target::Png,
        _ => return None,
    })
}

pub fn save_raster(img: &image::RgbaImage, p: &Path, t: Target, o: &Opts) -> Result<(), String> {
    use image::ImageFormat as F;
    let e = |e: image::ImageError| e.to_string();
    if t == Target::Webp && img.width().max(img.height()) > 16_383 {
        return Err(tr!("WebP : 16 383 px max").into());
    }
    match t {
        Target::Jpg => {
            let rgb = sur_blanc(img);
            let f = std::fs::File::create(p).map_err(|e| e.to_string())?;
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), o.jpg_quality);
            enc.encode_image(&rgb).map_err(e)
        }
        Target::Ico => {
            let k = (256.0 / img.width().max(img.height()) as f32).min(1.0);
            let (w, h) = (((img.width() as f32 * k).round() as u32).max(1), ((img.height() as f32 * k).round() as u32).max(1));
            let s = image::imageops::resize(img, w, h, image::imageops::FilterType::Lanczos3);
            s.save_with_format(p, F::Ico).map_err(e)
        }
        Target::Bmp => sur_blanc(img).save_with_format(p, F::Bmp).map_err(e),
        Target::Png => img.save_with_format(p, F::Png).map_err(e),
        Target::Webp if o.webp_quality < 100 => {
            let enc = webp::Encoder::from_rgba(img.as_raw(), img.width(), img.height());
            std::fs::write(p, &*enc.encode(o.webp_quality as f32)).map_err(|e| e.to_string())
        }
        Target::Webp => img.save_with_format(p, F::WebP).map_err(e),
        Target::Tiff => img.save_with_format(p, F::Tiff).map_err(e),
        Target::Gif => img.save_with_format(p, F::Gif).map_err(e),
        _ => Err(tr!("format non image").into()),
    }
}
