//! Retouches d'image, rejouables : sur l'image affichée, sur chaque image d'un GIF animé.

use egui::ColorImage;
use image::{AnimationDecoder, RgbaImage, imageops as op};
use std::path::Path;

/// Images d'un GIF animé, avec la durée de chacune (s).
pub type Anim = Vec<(ColorImage, f32)>;

#[derive(Clone, Debug, PartialEq)]
pub struct Retouche {
    /// Texte français, clé de traduction
    pub nom: String,
    /// « Rogner » : x, y, largeur, hauteur (pixels)
    pub cadre: Option<[u32; 4]>,
}

impl Retouche {
    /// `None` : rien à faire (déjà plus petite, cadre vide, nom inconnu).
    pub fn appliquer(&self, img: &RgbaImage) -> Option<RgbaImage> {
        let (w, h) = img.dimensions();
        Some(match self.nom.as_str() {
            "Pivoter à gauche" => op::rotate270(img),
            "Pivoter à droite" => op::rotate90(img),
            "Miroir horizontal" => op::flip_horizontal(img),
            "Miroir vertical" => op::flip_vertical(img),
            "Réduire 50 %" => op::resize(img, (w / 2).max(1), (h / 2).max(1), op::FilterType::Lanczos3),
            "Limiter à 1920 px" => {
                let s = 1920.0 / w.max(h) as f32;
                if s >= 1.0 {
                    return None;
                }
                op::resize(img, ((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1), op::FilterType::Lanczos3)
            }
            "Rogner" => {
                let [x, y, cw, ch] = self.cadre?;
                let (cw, ch) = (cw.min(w.saturating_sub(x)), ch.min(h.saturating_sub(y)));
                if cw < 2 || ch < 2 {
                    return None;
                }
                op::crop_imm(img, x, y, cw, ch).to_image()
            }
            _ => return None,
        })
    }

    /// La même retouche sur toutes les images d'une animation.
    pub fn animer(&self, a: &Anim) -> Anim {
        a.iter()
            .filter_map(|(ci, d)| {
                let px: Vec<u8> = ci.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                let i = self.appliquer(&RgbaImage::from_raw(ci.size[0] as u32, ci.size[1] as u32, px)?)?;
                Some((ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), *d))
            })
            .collect()
    }
}

/// Une image d'un GIF et sa durée (centièmes de seconde).
type Pas = (RgbaImage, u16);

fn images_gif(p: &Path) -> Result<(gif::Repeat, impl Iterator<Item = Result<Pas, String>>), String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let d = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
    let boucle = match d.loop_count() {
        image::metadata::LoopCount::Finite(n) => gif::Repeat::Finite(n.get().min(65535) as u16),
        _ => gif::Repeat::Infinite,
    };
    Ok((boucle, d.into_frames().map(|f| {
        let f = f.map_err(|e| e.to_string())?;
        let (n, d) = f.delay().numer_denom_ms();
        Ok((f.into_buffer(), (n / d.max(1) / 10).min(65535) as u16))
    })))
}


/// Le fichier est-il un GIF de plusieurs images ?
pub fn est_anime(p: &Path) -> bool {
    images_gif(p).is_ok_and(|(_, i)| i.take(2).filter(Result::is_ok).count() == 2)
}

/// Rejoue `ops` sur toutes les images du GIF `src` : durées, boucle et transparence gardées.
/// Une image à la fois en mémoire.
pub fn gif(src: &Path, ops: &[Retouche], out: &Path, progress: &dyn Fn(f32)) -> Result<(), String> {
    let (mut n, mut transparent) = (0usize, false);
    for i in images_gif(src)?.1 {
        n += 1;
        transparent |= i?.0.pixels().any(|p| p[3] < 128);
    }
    let (boucle, images) = images_gif(src)?;
    let mut enc = None;
    for (k, i) in images.enumerate() {
        let (mut img, delai) = i?;
        for o in ops {
            img = o.appliquer(&img).unwrap_or(img);
        }
        if enc.is_none() {
            enc = Some(crate::convert::EcritGif::new(out, img.dimensions(), boucle, transparent)?);
        }
        if let Some(e) = &mut enc {
            e.ajouter(img, delai)?;
        }
        progress((k + 1) as f32 / n as f32);
    }
    enc.map(|_| ()).ok_or_else(|| socle::tr!("aucune image").to_string())
}

/// GIF animé → WebP animé (mêmes durées, même boucle).
pub fn gif_vers_webp(src: &Path, qualite: u8, progress: &dyn Fn(f32)) -> Result<Vec<u8>, String> {
    let (boucle, images) = images_gif(src)?;
    let images: Vec<Pas> = images.collect::<Result<_, _>>()?;
    let (w, h) = images.first().ok_or(socle::tr!("aucune image"))?.0.dimensions();
    let mut c = webp::WebPConfig::new().map_err(|_| "WebP")?;
    (c.quality, c.lossless) = (qualite as f32, (qualite >= 100) as i32);
    let mut e = webp::AnimEncoder::new(w, h, &c);
    e.set_loop_count(if let gif::Repeat::Finite(n) = boucle { n as i32 } else { 0 });
    let mut t = 0i32;
    for (k, (i, d)) in images.iter().enumerate() {
        e.add_frame(webp::AnimFrame::from_rgba(i.as_raw(), w, h, t));
        t += (*d as i32 * 10).max(20);
        progress(k as f32 / images.len() as f32);
    }
    e.try_encode().map(|m| m.to_vec()).map_err(|e| format!("{e:?}"))
}
