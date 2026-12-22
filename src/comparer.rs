//! Comparer deux images côte à côte : même zoom et même endroit des deux côtés (touche M).
//! À gauche l'image ouverte, à droite un autre onglet image, sinon l'image suivante du dossier ;
//! ← → changent celle de droite.

use super::ui::{Act, Genre, La, btn, f, fb, mono, texte, texte_max};
use super::*;
use crate::icons::Icon;
use std::time::Duration;

pub(super) struct Comparer {
    /// Onglet de l'image de gauche : changer d'onglet ou de fichier quitte la comparaison
    tab: u64,
    path: PathBuf,
    img: ImgV,
    err: Option<String>,
    /// 1 = les deux images entières ; point de l'image (0..1) au centre de chaque moitié
    zoom: f32,
    centre: Pos2,
    /// Dernier mouvement (zoom, déplacement, redimensionnement) : le détail attend 120 ms de calme
    geste: Instant,
    nets: [Option<Net>; 2],
}

/// Partie visible d'une grosse image, en pleine définition (la copie d'écran est réduite à 2560 px).
pub(super) struct Net {
    cle: (Rect, Rect),
    tex: TextureHandle,
}

impl App {
    /// Ouvre ou quitte la comparaison.
    pub(super) fn comparer(&mut self) {
        if self.cmp.take().is_some() {
            return;
        }
        let Some(t) = self.tabs.get(self.active) else { return };
        if t.kind != Kind::Image {
            self.toasts.info(tr!("Ouvrez une image."));
            return;
        }
        let (id, path) = (t.id, t.path.clone());
        let n = self.tabs.len();
        let onglet = (1..n).map(|d| &self.tabs[(self.active + d) % n]).find(|t| t.kind == Kind::Image && t.path != path).map(|t| t.path.clone());
        let Some(autre) = onglet.or_else(|| self.image_voisine(&path, &path, 1)) else {
            self.toasts.info(tr!("Pas d'autre image ici."));
            return;
        };
        self.set_table(false);
        self.cmp = Some(Comparer {
            tab: id,
            img: ImgV::charger(ImgSrc::Fichier(autre.clone()), self.wake.clone()),
            path: autre,
            err: None,
            zoom: 1.0,
            centre: pos2(0.5, 0.5),
            geste: Instant::now(),
            nets: [None, None],
        });
    }

    /// Image du dossier avant ou après `de`, en sautant `sauf`.
    fn image_voisine(&mut self, de: &Path, sauf: &Path, dir: i32) -> Option<PathBuf> {
        let l = self.neighbours(self.active);
        let v: Vec<&PathBuf> = l.iter().filter(|p| kind::of(p) == Kind::Image && (*p != sauf || *p == de)).collect();
        let i = v.iter().position(|p| *p == de)?;
        let q = v[(i as i32 + dir).rem_euclid(v.len() as i32) as usize];
        (q != sauf && q != de).then(|| q.clone())
    }

    /// Comparaison ouverte pour l'onglet affiché (sinon elle est quittée).
    pub(super) fn comparaison(&mut self) -> bool {
        let ici = self.tabs.get(self.active).is_some_and(|t| t.kind == Kind::Image && !self.table && self.cmp.as_ref().is_some_and(|c| c.tab == t.id));
        if !ici {
            self.cmp = None;
        }
        ici
    }

    /// Image de droite suivante ou précédente dans le dossier.
    pub(super) fn comparer_voisine(&mut self, dir: i32) {
        let Some(a) = self.tabs.get(self.active).map(|t| t.path.clone()) else { return };
        let Some(b) = self.cmp.as_ref().map(|c| c.path.clone()) else { return };
        // image de droite d'un autre dossier : on repart de celle de gauche
        let Some(q) = self.image_voisine(&b, &a, dir).or_else(|| self.image_voisine(&a, &a, dir)) else { return };
        let img = ImgV::charger(ImgSrc::Fichier(q.clone()), self.wake.clone());
        if let Some(c) = self.cmp.as_mut() {
            (c.path, c.img, c.err, c.nets[1]) = (q, img, None, None);
        }
    }

    /// + − 0 1 : le zoom est commun ; 1 = 100 % de l'image de gauche.
    pub(super) fn comparer_zoom(&mut self, k: Option<f32>) {
        if let Some(c) = self.cmp.as_mut() {
            c.zoom = k.map_or(1.0, |k| c.zoom * k).clamp(1.0, 64.0);
            c.geste = Instant::now();
        }
    }

    pub(super) fn draw_comparer(&mut self, ui: &mut Ui, la: &La, acts: &mut Vec<Act>) {
        let p = self.pal;
        let ec = la.ec;
        let m = 24.0;
        let (haut, bas) = (ec.top() + 84.0, ec.bottom() - 76.0);
        let milieu = ec.center().x;
        let zones = [Rect::from_min_max(pos2(ec.left() + m, haut), pos2(milieu - 4.0, bas)), Rect::from_min_max(pos2(milieu + 4.0, haut), pos2(ec.right() - m, bas))];
        let Some(c) = self.cmp.as_mut() else { return };
        if let Some(e) = c.img.recevoir() {
            c.err = Some(e);
        }
        let t = &mut self.tabs[self.active];
        let (nom_a, taille_a) = (t.name(), t.size);
        let View::Image(a) = &mut t.view else { return };

        // gestes : les mêmes pour les deux moitiés
        let ajuste = |d: (u32, u32), z: Rect| -> Vec2 {
            let (w, h) = (d.0.max(1) as f32, d.1.max(1) as f32);
            vec2(w, h) * (z.width() / w).min(z.height() / h)
        };
        let dims = [a.dims(), c.img.dims()];
        for (i, z) in zones.iter().enumerate() {
            let r = ui.interact(*z, egui::Id::unique(("comparer", i)), Sense::click_and_drag());
            let s = ajuste(dims[i], *z);
            if r.dragged() && r.drag_delta() != Vec2::ZERO {
                c.centre -= r.drag_delta() / (s * c.zoom);
                c.geste = Instant::now();
            }
            let molette = ui.input(|i| i.smooth_scroll_delta.y);
            let pt = ui.input(|i| i.pointer.hover_pos()).filter(|q| z.contains(*q));
            let mut k = if pt.is_some() { (molette * 0.004).exp() } else { 1.0 };
            if r.double_clicked() {
                // 100 % de cette image à cet endroit, ou retour à l'image entière
                k = if c.zoom > 1.01 { 0.0 } else { (dims[i].0 as f32 / (s.x * ui.ctx().pixels_per_point())).max(2.0) };
            }
            if k != 1.0 {
                let avant = c.zoom;
                c.zoom = (c.zoom * k).clamp(1.0, 64.0);
                if let Some(q) = pt {
                    // le point sous la souris ne bouge pas
                    let d = q - z.center();
                    c.centre += d / (s * avant) - d / (s * c.zoom);
                }
                c.geste = Instant::now();
            }
        }
        // au plus au bord de l'image ; entière, elle reste centrée
        let marge = (0.5 / c.zoom).min(0.5);
        c.centre = pos2(c.centre.x.clamp(marge, 1.0 - marge), c.centre.y.clamp(marge, 1.0 - marge));

        let mut pourcent = 0.0;
        let nom_b = c.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let taille_b = std::fs::metadata(&c.path).map_or(0, |m| m.len());
        for (i, z) in zones.iter().enumerate() {
            let v = if i == 0 { &mut *a } else { &mut c.img };
            if let (1, Some(e)) = (i, &c.err) {
                texte(ui, z.center(), Align2::CENTER_CENTER, &tr!("Image illisible : {e}", e = e), f(15.0), p.del);
                continue;
            }
            let Some(tex) = super::ui::texture_image(ui, v) else {
                texte(ui, z.center(), Align2::CENTER_CENTER, tr!("Chargement…"), f(15.0), p.muted);
                continue;
            };
            let ppp = ui.ctx().pixels_per_point();
            let s = ajuste(v.dims(), *z) * c.zoom;
            let r = Rect::from_min_size(z.center() - vec2(c.centre.x * s.x, c.centre.y * s.y), s);
            if i == 0 {
                pourcent = s.x * ppp / v.dims().0.max(1) as f32 * 100.0;
            }
            let pt = ui.painter_at(*z);
            pt.image(tex, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            dessiner_net(ui, &pt, v, &mut c.nets[i], c.geste, r, r.intersect(*z));
        }

        // au-dessus : nom, dimensions, poids
        let inv = false;
        let rf = Rect::from_min_size(pos2(ec.right() - m - 36.0, ec.top() + 26.0), vec2(36.0, 36.0));
        for (i, (nom, taille)) in [(nom_a, taille_a), (nom_b, taille_b)].into_iter().enumerate() {
            let z = zones[i];
            let max = z.width() - if i == 1 { 70.0 } else { 20.0 };
            let n = texte_max(ui, pos2(z.left() + 12.0, ec.top() + 26.0), Align2::LEFT_TOP, &nom, fb(15.0), p.text, max);
            let d = format!("{} × {}   {}", dims[i].0, dims[i].1, kind::human_size(taille));
            let l = texte(ui, pos2(z.left() + 12.0, n.bottom() + 3.0), Align2::LEFT_TOP, &d, mono(12.0), p.muted);
            self.hab.marquer(ui.ctx(), n.union(l).expand2(vec2(12.0, 7.0)), 10.0);
        }
        self.hab.marquer(ui.ctx(), rf.expand(4.0), 10.0);
        if btn(ui, "cmp-fermer", rf, Genre::Icone, false, inv, "", Some(Icon::Close), tr!("Fermer (Échap)"), &p).clicked() {
            acts.push(Act::Comparer);
        }
        // en bas : zoom au milieu, image de droite à droite
        let y = bas + 20.0;
        let rz = Rect::from_center_size(pos2(milieu, y + 18.0), vec2(84.0, 36.0));
        let rm = Rect::from_min_size(pos2(rz.left() - 42.0, y), vec2(36.0, 36.0));
        let rp = Rect::from_min_size(pos2(rz.right() + 6.0, y), vec2(36.0, 36.0));
        self.hab.marquer(ui.ctx(), rm.union(rp).expand(6.0), 10.0);
        if btn(ui, "cmp-moins", rm, Genre::Icone, false, inv, "−", None, tr!("Dézoomer (−)"), &p).clicked() {
            acts.push(Act::ComparerZoom(Some(0.8)));
        }
        if btn(ui, "cmp-zoom", rz, Genre::Secondaire, false, inv, &tr!("{p} %", p = format!("{pourcent:.0}")), None, tr!("Ajuster (0)"), &p).clicked() {
            acts.push(Act::ComparerZoom(None));
        }
        if btn(ui, "cmp-plus", rp, Genre::Icone, false, inv, "+", None, tr!("Zoomer (+)"), &p).clicked() {
            acts.push(Act::ComparerZoom(Some(1.25)));
        }
        let rs = Rect::from_min_size(pos2(ec.right() - m - 36.0, y), vec2(36.0, 36.0));
        let ra = rs.translate(vec2(-42.0, 0.0));
        self.hab.marquer(ui.ctx(), ra.union(rs).expand(6.0), 10.0);
        if btn(ui, "cmp-prec", ra, Genre::Icone, false, inv, "", Some(Icon::ArrowLeft), tr!("Image précédente (←)"), &p).clicked() {
            acts.push(Act::ComparerVoisine(-1));
        }
        if btn(ui, "cmp-suiv", rs, Genre::Icone, false, inv, "", Some(Icon::ArrowRight), tr!("Image suivante (→)"), &p).clicked() {
            acts.push(Act::ComparerVoisine(1));
        }
    }
}

/// Image affichée dans `r` plus grande que sa copie d'écran (2560 px) : redessine la partie visible
/// `vis` en pleine définition, 120 ms après le dernier mouvement.
pub(super) fn dessiner_net(ui: &Ui, pt: &egui::Painter, v: &ImgV, net: &mut Option<Net>, geste: Instant, r: Rect, vis: Rect) {
    let ppp = ui.ctx().pixels_per_point();
    if !v.full || v.dims().0.max(v.dims().1) <= 2560 || r.size().max_elem() * ppp <= 2560.0 || !vis.is_positive() {
        *net = None;
        return;
    }
    let cle = (vis, r);
    if net.as_ref().is_none_or(|n| n.cle != cle) {
        let attend = Duration::from_millis(120).saturating_sub(geste.elapsed());
        if !attend.is_zero() {
            ui.ctx().request_repaint_after(attend);
            return;
        }
        *net = Some(Net { cle, tex: ui.ctx().load_texture("net", partie_nette(&v.img, vis, r, ppp), TextureOptions::LINEAR) });
    }
    if let Some(n) = net {
        pt.image(n.tex.id(), vis, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// Copie de la partie `vis` (points d'écran) d'une image affichée dans `r`, un pixel de copie par
/// pixel d'écran. Agrandie : les vrais pixels (plus proche voisin) ; réduite : moyenne de 4 points.
/// Sur le fil de l'interface, une seule fois après le geste (≈ 2 à 8 ms par million de pixels).
fn partie_nette(img: &image::RgbaImage, vis: Rect, r: Rect, ppp: f32) -> ColorImage {
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let (w, h) = (((vis.width() * ppp).round() as usize).max(1), ((vis.height() * ppp).round() as usize).max(1));
    if iw as f32 > r.width() * ppp * 1.01 {
        let c = partie_nette(img, vis, r, ppp * 2.0);
        if c.size == [w * 2, h * 2] {
            let px = (0..w * h).map(|i| {
                let k = i / w * 2 * w * 2 + i % w * 2;
                let q = [c.pixels[k], c.pixels[k + 1], c.pixels[k + w * 2], c.pixels[k + w * 2 + 1]];
                let m = |f: fn(&Color32) -> u8| ((q.iter().map(|c| f(c) as u32).sum::<u32>() + 2) / 4) as u8;
                Color32::from_rgba_premultiplied(m(Color32::r), m(Color32::g), m(Color32::b), m(Color32::a))
            });
            return ColorImage::new([w, h], px.collect());
        }
    }
    // pixel d'écran → pixel de l'image
    let colonne = |k: usize, n: usize, v0: f32, vl: f32, r0: f32, rl: f32, max: usize| ((((v0 - r0) + (k as f32 + 0.5) * vl / n as f32) / rl * max as f32) as usize).min(max - 1);
    let xs: Vec<usize> = (0..w).map(|x| colonne(x, w, vis.left(), vis.width(), r.left(), r.width(), iw) * 4).collect();
    let src = img.as_raw();
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let l = colonne(y, h, vis.top(), vis.height(), r.top(), r.height(), ih) * iw * 4;
        px.extend(xs.iter().map(|x| {
            let o = &src[l + x..l + x + 4];
            Color32::from_rgba_unmultiplied(o[0], o[1], o[2], o[3])
        }));
    }
    ColorImage::new([w, h], px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partie_nette_au_bon_endroit() {
        // image 4 × 2 dont chaque pixel porte sa position, affichée en 40 × 20 à partir de (100, 50)
        let img = image::RgbaImage::from_fn(4, 2, |x, y| image::Rgba([x as u8, y as u8, 0, 255]));
        let r = Rect::from_min_size(pos2(100.0, 50.0), vec2(40.0, 20.0));
        // moitié droite, ligne du bas
        let c = partie_nette(&img, Rect::from_min_max(pos2(120.0, 60.0), pos2(140.0, 70.0)), r, 1.0);
        assert_eq!(c.size, [20, 10]);
        assert_eq!(c.pixels[0], Color32::from_rgb(2, 1, 0));
        assert_eq!(c.pixels[19], Color32::from_rgb(3, 1, 0));
        assert_eq!(c.pixels[9].r(), 2);
        assert_eq!(c.pixels[10].r(), 3);
    }
}
