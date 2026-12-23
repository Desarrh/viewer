//! Document Word : une page blanche qui défile (titres, gras, listes, tableaux, images), et sa
//! recherche. Seuls les paragraphes proches de l'écran sont mis en page, seules les images
//! proches sont décodées (dans un fil) ; tout est rendu à la fermeture de l'onglet.

use super::ui::{cr, f};
use super::*;
use crate::docx::{Block, Run};
use crate::md::surligner;
use egui::UiBuilder;

pub(super) struct DocV {
    pub blocs: Vec<Block>,
    /// Hauteur de chaque bloc à la dernière mise en page (0 : inconnue), pour cette largeur
    hauteurs: Vec<f32>,
    largeur: f32,
    images: HashMap<usize, Image>,
    recu: Option<(usize, Receiver<Option<ColorImage>>)>,
    pub cherche: Cherche,
}

/// Recherche dans le document : d'un paragraphe à l'autre, mots surlignés.
#[derive(Default)]
pub(super) struct Cherche {
    pub ouverte: bool,
    pub focus: bool,
    pub texte: String,
    /// Paragraphes trouvés (pour `faite`), et le rang de celui montré
    pub blocs: Vec<usize>,
    pub rang: usize,
    faite: String,
    pub aller: bool,
    pub sac: crate::editor::SearchAc,
}

struct Image {
    taille: Vec2,
    tex: Option<TextureHandle>,
    illisible: bool,
}

/// Les images plus larges sont réduites : la page fait 780 points.
const LARGEUR_IMAGE: u32 = 1600;

impl DocV {
    /// Lit la taille des images (en-têtes seulement) : à appeler dans un fil.
    pub fn new(blocs: Vec<Block>) -> DocV {
        let mut images = HashMap::new();
        for b in &blocs {
            if let Block::Image(o) = b {
                images.entry(Arc::as_ptr(o) as usize).or_insert_with(|| {
                    let d = image::ImageReader::new(std::io::Cursor::new(&o[..])).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok());
                    Image { taille: d.map_or(Vec2::ZERO, |d| vec2(d.0 as f32, d.1 as f32)), tex: None, illisible: d.is_none_or(|d| d.0 == 0 || d.1 == 0) }
                });
            }
        }
        DocV { hauteurs: vec![0.0; blocs.len()], largeur: 0.0, blocs, images, recu: None, cherche: Cherche::default() }
    }

    /// Texte entier, pour les suggestions de la recherche.
    pub fn texte(&self) -> String {
        crate::docx::to_txt(&self.blocs)
    }

    /// Met à jour la liste des paragraphes trouvés.
    pub fn chercher(&mut self) {
        let q = self.cherche.texte.trim().to_lowercase();
        if q == self.cherche.faite {
            return;
        }
        let contient = |b: &Block| match b {
            Block::Para { runs, .. } => runs.iter().map(|r| r.text.as_str()).collect::<String>().to_lowercase().contains(&q),
            Block::Table(l) => l.iter().flatten().any(|c| c.to_lowercase().contains(&q)),
            Block::Image(_) => false,
        };
        self.cherche.blocs = if q.is_empty() { Vec::new() } else { (0..self.blocs.len()).filter(|i| contient(&self.blocs[*i])).collect() };
        (self.cherche.faite, self.cherche.rang) = (q, 0);
        self.cherche.aller = true;
    }

    /// Reçoit l'image décodée et demande la plus proche de l'écran (une à la fois) ; rend les lointaines.
    fn preparer(&mut self, ctx: &egui::Context, proches: &[usize], wake: &Arc<dyn Fn() + Send + Sync>) {
        if let Some((cle, rx)) = &self.recu {
            match rx.try_recv() {
                Ok(ci) => {
                    if let Some(i) = self.images.get_mut(cle) {
                        i.illisible = ci.is_none();
                        i.tex = ci.map(|ci| ctx.load_texture("docx_img", ci, TextureOptions::LINEAR));
                    }
                    self.recu = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.recu = None,
                Err(_) => {}
            }
        }
        for (cle, i) in &mut self.images {
            if i.tex.is_some() && !proches.contains(cle) {
                i.tex = None;
            }
        }
        if self.recu.is_some() {
            return;
        }
        let Some(cle) = proches.iter().find(|c| self.images.get(c).is_some_and(|i| i.tex.is_none() && !i.illisible)).copied() else { return };
        let Some(octets) = self.blocs.iter().find_map(|b| if let Block::Image(o) = b { (Arc::as_ptr(o) as usize == cle).then(|| o.clone()) } else { None }) else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = wake.clone();
        std::thread::spawn(move || {
            let ci = image::load_from_memory(&octets).ok().map(|i| {
                let i = if i.width() > LARGEUR_IMAGE { i.resize(LARGEUR_IMAGE, u32::MAX, image::imageops::FilterType::Triangle) } else { i }.to_rgba8();
                ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())
            });
            let _ = tx.send(ci);
            wake();
        });
        self.recu = Some((cle, rx));
    }
}

/// Le document dans `area`.
pub(super) fn page(ui: &mut Ui, area: Rect, d: &mut DocV, p: &Palette, wake: &Arc<dyn Fn() + Send + Sync>) {
    let paper = Color32::from_rgb(0xFB, 0xFA, 0xF7);
    let ink = Color32::from_rgb(0x1B, 0x24, 0x33);
    d.chercher();
    let choisi = d.cherche.blocs.get(d.cherche.rang).copied().filter(|_| d.cherche.ouverte);
    let aller = std::mem::take(&mut d.cherche.aller).then_some(choisi).flatten();
    let q = if d.cherche.ouverte { d.cherche.faite.clone() } else { String::new() };
    let marque = p.accent.gamma_multiply(0.35);
    let mut proches = Vec::new();
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::vertical().id_salt("docx").auto_shrink([false, false]).show(ui, |ui| {
            super::defiler(ui, area.height());
            ui.vertical_centered(|ui| {
                let w = (ui.available_width() - 16.0).clamp(300.0, 780.0);
                let m = if w < 520.0 { 24 } else { 56 };
                Frame::new().fill(paper).corner_radius(cr(2.0)).inner_margin(Margin::symmetric(m, 48)).show(ui, |ui| {
                    // la page est toujours claire : les bandes des tableaux aussi, même en thème sombre
                    ui.visuals_mut().faint_bg_color = Color32::from_rgb(0xEF, 0xEC, 0xE4);
                    ui.set_width(w - 2.0 * m as f32);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let large = ui.available_width();
                        if (d.largeur - large).abs() > 0.5 {
                            d.hauteurs.iter_mut().for_each(|h| *h = 0.0);
                            d.largeur = large;
                        }
                        let clip = ui.clip_rect();
                        for (i, b) in d.blocs.iter().enumerate() {
                            let (haut, h) = (ui.cursor().top(), d.hauteurs[i]);
                            let loin = |marge: f32| haut + h < clip.top() - marge || haut > clip.bottom() + marge;
                            if let Block::Image(o) = b && !loin(2.0 * clip.height()) {
                                proches.push(Arc::as_ptr(o) as usize);
                            }
                            // hauteur connue et hors de l'écran : seulement sa place
                            let r = if h > 0.0 && loin(200.0) {
                                ui.allocate_exact_size(vec2(large, h), Sense::hover()).0
                            } else {
                                let r = ui.scope(|ui| bloc(ui, b, &d.images, ink, &q, marque)).response.rect;
                                d.hauteurs[i] = r.height().max(0.1);
                                r
                            };
                            if choisi == Some(i) {
                                ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() - 12.0, r.top()), vec2(3.0, r.height() - 6.0)), CornerRadius::ZERO, p.accent);
                            }
                            if aller == Some(i) {
                                ui.scroll_to_rect(r, Some(Align::Center));
                            }
                        }
                    });
                });
                ui.add_space(16.0);
            });
        });
    });
    d.preparer(ui.ctx(), &proches, wake);
}

/// Champ de recherche, nombre de paragraphes trouvés ; Entrée va au suivant, Maj+Entrée au précédent.
pub(super) fn champ(ui: &mut Ui, r: Rect, d: &mut DocV, p: &Palette, hist: &mut socle::autocomplete::History) {
    if !d.cherche.sac.is_built() {
        d.cherche.sac.index(&d.texte(), hist);
    }
    ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| {
        let c = &mut d.cherche;
        let ar = c.sac.field(ui, p, egui::Id::unique("word_find"), &mut c.texte, tr!("Rechercher"), (r.width() - 90.0).clamp(120.0, 300.0), hist);
        if std::mem::take(&mut c.focus) {
            ar.response.request_focus();
        }
        if ar.submitted.is_some() && !c.blocs.is_empty() {
            let pas = if ui.input(|i| i.modifiers.shift) { c.blocs.len() - 1 } else { 1 };
            c.rang = (c.rang + pas) % c.blocs.len();
            (c.aller, c.focus) = (true, true);
        }
        let n = c.blocs.len();
        let etat = if c.texte.trim().is_empty() { String::new() } else if n == 0 { tr!("aucun résultat").into() } else { format!("{} / {n}", c.rang + 1) };
        ui.add_space(6.0);
        ui.label(RichText::new(etat).font(super::ui::mono(13.0)).color(if n == 0 { p.muted } else { p.accent }));
    });
    d.chercher();
}

fn bloc(ui: &mut Ui, b: &Block, images: &HashMap<usize, Image>, ink: Color32, q: &str, marque: Color32) {
    match b {
        Block::Para { runs, .. } if runs.is_empty() => ui.add_space(12.0),
        Block::Para { level, list, runs } => {
            let size = match level {
                1 => 28.0,
                2 => 22.0,
                3 => 18.0,
                4 => 16.0,
                _ => 15.0,
            };
            let mut job = LayoutJob::default();
            job.wrap.max_width = ui.available_width();
            if *list {
                job.append("•  ", 0.0, TextFormat::simple(f(size), ink));
            }
            for (r, trouve) in runs.iter().flat_map(|r: &Run| surligner(&r.text, q).into_iter().map(move |t| ((r, t.0), t.1))) {
                let (r, texte) = r;
                let fam = if r.bold || *level > 0 { theme::bold() } else { FontFamily::Proportional };
                let mut tf = TextFormat::simple(FontId::new(size, fam), ink);
                tf.italics = r.italic;
                if trouve {
                    tf.background = marque;
                }
                job.append(texte, 0.0, tf);
            }
            if *level > 0 {
                ui.add_space(14.0);
            }
            ui.label(job);
            ui.add_space(10.0);
        }
        Block::Image(octets) => {
            let Some(i) = images.get(&(Arc::as_ptr(octets) as usize)).filter(|i| !i.illisible) else {
                ui.label(RichText::new(tr!("[image non lisible]")).italics().color(Color32::GRAY));
                return;
            };
            // la place est connue avant l'image : rien ne bouge quand elle arrive
            let w = i.taille.x.min(ui.available_width());
            let (r, _) = ui.allocate_exact_size(vec2(w, i.taille.y * w / i.taille.x), Sense::hover());
            match &i.tex {
                Some(t) => {
                    ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(r, CornerRadius::ZERO, ui.visuals().faint_bg_color);
                }
            }
            ui.add_space(12.0);
        }
        Block::Table(rows) => {
            ui.add_space(10.0);
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            egui::Grid::new(ui.next_auto_id()).striped(true).num_columns(cols).spacing(vec2(14.0, 6.0)).show(ui, |ui| {
                for (i, row) in rows.iter().enumerate() {
                    for c in row {
                        let mut t = RichText::new(c).color(ink).size(13.5);
                        if !q.is_empty() && c.to_lowercase().contains(q) {
                            t = t.background_color(marque);
                        }
                        ui.label(if i == 0 { t.strong() } else { t });
                    }
                    ui.end_row();
                }
            });
            ui.add_space(14.0);
        }
    }
}
