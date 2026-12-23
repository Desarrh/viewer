//! A « regarder » : le contenu, une barre en haut (nom, trois icônes), une barre en bas (les
//! commandes indispensables). Tout le reste est dans un volet à droite (Dossier, Pages, Outils,
//! Extraire, Convertir, Infos), fermé au départ et dont l'état est mémorisé, ou dans le menu ⋯.
//! Chaque morceau a son rectangle : le contenu se réduit, rien ne se superpose. En plein écran et
//! en vue épurée (Tab), le contenu prend toute la fenêtre et les barres reviennent avec la souris.

use super::ui::*;
use super::*;
use crate::icons::Icon;
use egui::{Popup, UiBuilder};

const HAUT: f32 = 48.0;
const BAS: f32 = 56.0;
/// Frise d'une vidéo, affichée avec l'onglet « Extraire »
const FRISE: f32 = 118.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Volet {
    Dossier,
    Pages,
    Outils,
    Extraire,
    Convertir,
    Infos,
}

impl Volet {
    fn id(self) -> &'static str {
        match self {
            Volet::Dossier => "dossier",
            Volet::Pages => "pages",
            Volet::Outils => "outils",
            Volet::Extraire => "extraire",
            Volet::Convertir => "convertir",
            Volet::Infos => "infos",
        }
    }
    fn nom(self) -> &'static str {
        match self {
            Volet::Dossier => tr!("Dossier"),
            Volet::Pages => tr!("Pages"),
            Volet::Outils => tr!("Outils"),
            Volet::Extraire => tr!("Extraire"),
            Volet::Convertir => tr!("Convertir"),
            Volet::Infos => tr!("Infos"),
        }
    }
}

/// Onglets du volet pour ce type de fichier ; le premier est celui de départ.
fn volets(k: Kind) -> &'static [Volet] {
    match k {
        Kind::Image => &[Volet::Dossier, Volet::Outils, Volet::Convertir, Volet::Infos],
        Kind::Audio | Kind::Video => &[Volet::Dossier, Volet::Extraire, Volet::Convertir, Volet::Infos],
        Kind::Pdf => &[Volet::Pages, Volet::Dossier, Volet::Convertir, Volet::Infos],
        Kind::Docx | Kind::Text => &[Volet::Dossier, Volet::Convertir, Volet::Infos],
        Kind::Zip | Kind::Cbz | Kind::Unknown => &[Volet::Dossier, Volet::Infos],
    }
}

/// Clé du type de fichier dans les réglages (onglet du volet mémorisé par type).
fn cle(k: Kind) -> &'static str {
    match k {
        Kind::Image => "image",
        Kind::Audio | Kind::Video => "media",
        Kind::Pdf => "pdf",
        _ => "document",
    }
}

/// Rangée de boutons carrés : place le suivant et avance.
struct Rangee<'a> {
    ui: &'a Ui,
    p: &'a Palette,
    x: f32,
    y: f32,
}

impl Rangee<'_> {
    fn ico(&mut self, id: &str, ic: Icon, actif: bool, info: &str) -> egui::Response {
        let r = Rect::from_min_size(pos2(self.x, self.y - 16.0), vec2(32.0, 32.0));
        self.x += 36.0;
        btn_plat(self.ui, id, r, actif, "", Some(ic), info, self.p)
    }
    fn signe(&mut self, id: &str, s: &str, info: &str) -> egui::Response {
        let r = Rect::from_min_size(pos2(self.x, self.y - 16.0), vec2(32.0, 32.0));
        self.x += 36.0;
        btn_plat(self.ui, id, r, false, s, None, info, self.p)
    }
    fn texte(&mut self, s: &str, w: f32) {
        texte(self.ui, pos2(self.x + w / 2.0, self.y), Align2::CENTER_CENTER, s, mono(13.0), self.p.text);
        self.x += w + 4.0;
    }
}

/// Bouton sans fond : seulement au survol, ou quand il est actif.
#[allow(clippy::too_many_arguments)]
fn btn_plat(ui: &Ui, id: &str, r: Rect, actif: bool, t: &str, ic: Option<Icon>, info: &str, p: &Palette) -> egui::Response {
    let resp = ui.interact(r, egui::Id::unique(("plat", id)), Sense::click());
    if actif || resp.hovered() {
        ui.painter().rect_filled(r, cr(6.0), if actif { p.sel_bg } else { p.hover_bg });
    }
    let w = if t.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(t.to_string(), f(13.5), p.text).size().x };
    let total = if ic.is_some() { 18.0 } else { 0.0 } + if t.is_empty() || ic.is_none() { 0.0 } else { 6.0 } + w;
    let mut x = r.center().x - total / 2.0;
    if let Some(i) = ic {
        icone(ui, pos2(x + 9.0, r.center().y), 17.0, i, p.text);
        x += 24.0;
    }
    if !t.is_empty() {
        texte(ui, pos2(x, r.center().y), Align2::LEFT_CENTER, t, f(13.5), p.text);
    }
    if info.is_empty() { resp } else { resp.on_hover_text(info) }
}

/// Ligne d'un volet : icône et libellé, sur toute la largeur.
fn ligne(ui: &mut Ui, id: &str, ic: Icon, t: &str, p: &Palette) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let resp = ui.interact(r, egui::Id::unique(("ligne", id)), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, cr(6.0), p.hover_bg);
    }
    icone(ui, pos2(r.left() + 16.0, r.center().y), 16.0, ic, p.muted);
    texte_max(ui, pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, t, f(13.5), p.text, r.width() - 40.0);
    resp.clicked()
}

fn filet(ui: &mut Ui, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::hover());
    ui.painter().hline(r.x_range().shrink(6.0), r.center().y, Stroke::new(1.0, p.border));
}

impl App {
    /// Onglet affiché du volet, ou `None` s'il est fermé.
    fn volet(&self, k: Kind) -> Option<Volet> {
        let v = volets(k);
        self.s.volet.then(|| self.s.volet_onglet.get(cle(k)).and_then(|id| v.iter().find(|x| x.id() == id)).copied().unwrap_or(v[0]))
    }

    /// Ouvre le volet sur cet onglet.
    pub(super) fn ouvrir_volet(&mut self, o: Volet) {
        if let Some(k) = self.tabs.get(self.active).map(|t| t.kind).filter(|k| volets(*k).contains(&o)) {
            self.s.volet = true;
            self.s.volet_onglet.insert(cle(k).into(), o.id().into());
        }
    }

    pub(super) fn basculer_volet(&mut self) {
        self.s.volet = !self.s.volet;
    }

    /// Fond d'une barre ou du volet : verre sur une image, aplat sinon ; opaque par-dessus une vidéo.
    fn fond_barre(&mut self, ui: &Ui, r: Rect, sur_video: bool) {
        let p = self.pal;
        if sur_video {
            ui.painter().rect_filled(r, CornerRadius::ZERO, p.popup);
            self.occl.push(r);
        } else if self.hab.avec_image() {
            self.hab.marquer(ui.ctx(), r, 0.0);
        } else {
            ui.painter().rect_filled(r, CornerRadius::ZERO, self.hab.palette_base().surface);
        }
    }

    pub(super) fn draw_a(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let ec = ui.max_rect();
        if self.comparaison() {
            let la = La::new(ec);
            self.draw_comparer(ui, &la, acts);
            return;
        }
        let kind = self.tabs[self.active].kind;
        // 1re image : sans lire le dossier (il arrive à l'image suivante)
        let nb = if self.dessins == 0 { Arc::default() } else { self.neighbours(self.active) };
        let pos = nb.iter().position(|q| *q == self.tabs[self.active].path);
        let erreur = matches!(self.tabs[self.active].view, View::Error(_));
        let (video, lit) = (kind == Kind::Video && !erreur, self.tabs[self.active].player().is_some_and(|p| p.playing()));

        // plein écran, vue épurée : le contenu seul, les barres au mouvement de la souris
        let epure = !self.panels || self.fullscreen;
        let depuis = self.last_move.elapsed().as_secs_f32();
        let chrome = !epure || depuis < 2.5 || (video && !lit);
        self.chrome = chrome;
        if epure && depuis < 2.5 {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32(2.55 - depuis));
        }
        let volet = if epure { None } else { self.volet(kind) };
        let frise = video && volet == Some(Volet::Extraire);
        let h_bas = if erreur {
            0.0
        } else {
            match kind {
                Kind::Video => 70.0 + if frise { FRISE } else { 0.0 },
                Kind::Image | Kind::Audio | Kind::Pdf | Kind::Cbz => BAS,
                _ => 0.0,
            }
        };
        let haut = Rect::from_min_size(ec.min, vec2(ec.width(), HAUT));
        let bas = Rect::from_min_max(pos2(ec.left(), ec.bottom() - h_bas), ec.max);
        self.marge_bas = if chrome { h_bas } else { 0.0 };
        let mut contenu = if epure { ec } else { Rect::from_min_max(pos2(ec.left(), haut.bottom()), pos2(ec.right(), bas.top())) };
        let mut rv = Rect::NOTHING;
        if volet.is_some() {
            let w = (ec.width() * 0.28).clamp(272.0, 340.0);
            rv = Rect::from_min_max(pos2(ec.right() - w, contenu.top()), contenu.max);
            contenu.max.x = rv.left();
        }

        self.contenu(ui, contenu, kind, epure && chrome, bas.top(), volet == Some(Volet::Extraire), acts);
        self.recherche_dessus(ui.ctx(), epure, ec.top() + if chrome { HAUT } else { 0.0 } + 12.0);
        // vidéo en plein écran : les barres passent devant l'image, sur fond opaque
        let sur_video = epure && video;
        if chrome {
            self.fond_barre(ui, haut, sur_video);
            self.barre_haut(ui, haut, volet.is_some(), erreur, acts);
            if h_bas > 0.0 {
                self.fond_barre(ui, bas, sur_video);
                match kind {
                    Kind::Audio | Kind::Video => self.barre_media(ui, bas, frise, acts),
                    _ => self.barre_pages(ui, bas, kind, nb.len(), pos, acts),
                }
            }
        }
        if let Some(v) = volet {
            self.fond_barre(ui, rv, false);
            let p = self.pal;
            ui.painter().vline(rv.left(), rv.y_range(), Stroke::new(1.0, p.border));
            self.draw_volet(ui, rv, kind, v, &nb, pos, acts);
        }
    }

    /// Champ de recherche seul, posé sur la page : document Word, ou PDF en plein écran et en vue
    /// épurée (sinon il est dans le volet).
    fn recherche_dessus(&mut self, ctx: &egui::Context, epure: bool, y: f32) {
        let p = self.pal;
        let hist = &mut self.s.search_history;
        let v = &mut self.tabs[self.active].view;
        if !(matches!(v, View::Pdf(v) if v.find_open && epure) || matches!(v, View::Docx(d) if d.cherche.ouverte)) {
            return;
        }
        let a = egui::Area::new(egui::Id::unique("recherche-dessus")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, y)).show(ctx, |ui| {
            Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.border)).corner_radius(cr(10.0)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                let w = 380.0_f32.min(ui.ctx().content_rect().width() - 60.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
                match v {
                    View::Pdf(v) => {
                        pdf_find(ui, r, v, &p, hist, false);
                    }
                    View::Docx(d) => word::champ(ui, r, d, &p, hist),
                    _ => {}
                }
            });
        });
        self.occl.push(a.response.rect);
    }

    // ---------- Contenu ----------

    #[allow(clippy::too_many_arguments)]
    fn contenu(&mut self, ui: &mut Ui, r: Rect, kind: Kind, barres_dessus: bool, y_bas: f32, coupe: bool, acts: &mut Vec<Act>) {
        let p = self.pal;
        let c = r.shrink(if self.panels && !self.fullscreen { 12.0 } else { 0.0 });
        if matches!(self.tabs[self.active].view, View::Text(_) | View::Zip(_)) {
            let (base, fond) = Self::panneau_texte(&self.hab, ui, c);
            self.nets.push(c);
            let hist = &mut self.s.search_history;
            match &mut self.tabs[self.active].view {
                View::Text(v) => {
                    ui.scope_builder(UiBuilder::new().max_rect(c.shrink(1.0)), |ui| {
                        ui.set_clip_rect(c.shrink(1.0));
                        let TxtV { text, lang, wrap, ed, truncated, .. } = &mut **v;
                        ed.fond = fond;
                        crate::editor::show(ui, text, lang, wrap, ed, *truncated, &base, hist);
                    });
                }
                View::Zip(z) => liste_zip(ui, c.shrink2(vec2(12.0, 10.0)), z, &p),
                _ => {}
            }
            return;
        }
        let attente = |ui: &Ui, s: &str| {
            texte(ui, c.center(), Align2::CENTER_CENTER, s, f(15.0), p.muted);
        };
        let Tab { view, sel, .. } = &mut self.tabs[self.active];
        match view {
            View::Image(v) => {
                image_canvas(ui, c, v, &p, None, true);
            }
            View::Cbz(v) => {
                image_canvas(ui, c, &mut v.img, &p, None, false);
            }
            View::Pdf(v) => pdf_pages(ui, c, v, &p, true),
            View::Docx(d) => {
                word::page(ui, c, d, &p, &self.wake);
                self.nets.push(c);
            }
            View::DocxLoading(_) => attente(ui, tr!("Ouverture…")),
            View::Attente(_) => attente(ui, tr!("Ouverture…")),
            View::Error(e) => {
                let g = ui.painter().layout(e.clone(), f(16.0), p.muted, (c.width() - 40.0).clamp(80.0, 560.0));
                ui.painter().galley(c.center() - g.size() / 2.0, g, p.muted);
            }
            View::Media(m) if kind == Kind::Video => {
                // la vidéo touche les barres : pas de marge autour
                video_dans(ui, r, m, &p, barres_dessus.then_some(y_bas - 12.0), acts);
                let cherche = m.sfind_open;
                if let Some(pl) = m.p.as_mut() {
                    boucle(pl, sel, m.loop_sel);
                }
                if cherche {
                    self.subs_find(ui.ctx());
                }
            }
            View::Media(m) => {
                if let Some(e) = &m.err {
                    texte(ui, c.center(), Align2::CENTER_CENTER, &tr!("Lecture impossible : {e}", e = e), f(15.0), p.del);
                    return;
                }
                let Some(pl) = m.p.as_mut() else { return };
                boucle(pl, sel, m.loop_sel);
                // verre sous l'onde : lisible sur n'importe quel fond
                let h = (c.height() * 0.62).min(330.0);
                self.hab.marquer(ui.ctx(), Rect::from_center_size(c.center(), vec2(c.width(), h)), 10.0);
                onde(ui, Rect::from_center_size(c.center(), vec2(c.width() - 48.0, h * 1.4)), m.peaks.as_deref(), pl, sel, coupe, &p);
            }
            _ => {}
        }
        let _ = acts;
    }

    // ---------- Barre du haut : nom (ou onglets), enregistrer si besoin, menu, volet ----------

    fn barre_haut(&mut self, ui: &mut Ui, r: Rect, volet: bool, erreur: bool, acts: &mut Vec<Act>) {
        let p = self.pal;
        let y = r.center().y;
        let apercu = self.preview.is_some() || self.preview_only;
        let t = &self.tabs[self.active];
        let (dirty, texte_) = (t.dirty(), t.kind == Kind::Text);
        let n = 3 + apercu as usize;
        let mut g = Rangee { ui, p: &p, x: r.right() - 12.0 - 36.0 * n as f32 + 4.0, y };
        let x_icones = g.x;
        let menu = g.ico("menu", Icon::More, false, tr!("Plus"));
        if g.ico("plein", if self.fullscreen { Icon::Unfullscreen } else { Icon::Fullscreen }, false, &tr!("Plein écran ({k})", k = self.touche("plein"))).clicked() {
            acts.push(Act::Fullscreen);
        }
        if g.ico("volet", Icon::Panel, volet, &tr!("Volet ({k})", k = self.touche("volet"))).clicked() {
            acts.push(Act::Commande("volet".into()));
        }
        if apercu && g.ico("fermer", Icon::Close, false, tr!("Fermer (Échap)")).clicked() {
            acts.push(Act::ClosePreview);
        }
        let mut droite = x_icones - 12.0;
        if dirty {
            let (lab, info) = if texte_ { (tr!("Enregistrer"), tr!("Enregistrer (Ctrl+S)")) } else { (tr!("Copie"), tr!("Enregistrer une copie (Ctrl+S)")) };
            let w = ui.painter().layout_no_wrap(lab.to_string(), f(14.0), p.text).size().x + 52.0;
            let rb = Rect::from_min_size(pos2(droite - w, y - 16.0), vec2(w, 32.0));
            if btn(ui, "enreg", rb, Genre::Principal, false, false, lab, Some(Icon::Save), info, &p).clicked() {
                acts.push(Act::Save(texte_));
            }
            droite = rb.left() - 12.0;
        }
        if let Some(m) = self.menu_plus(&menu, erreur, acts) {
            self.occl.push(m);
        }
        // nom du fichier, ou onglets s'il y en a plusieurs
        let x0 = r.left() + 18.0;
        if self.tabs.len() < 2 {
            let t = &self.tabs[self.active];
            let nr = texte_max(ui, pos2(x0, y), Align2::LEFT_CENTER, &t.name(), fb(14.5), p.text, droite - x0 - 14.0);
            if dirty {
                ui.painter().circle_filled(pos2(nr.right() + 9.0, y), 3.0, p.accent);
            }
            ui.interact(nr, egui::Id::unique("titre"), Sense::hover()).on_hover_text(t.path.to_string_lossy());
            return;
        }
        let w = ((droite - x0) / self.tabs.len() as f32).clamp(96.0, 220.0);
        let places = (((droite - x0) / w).floor() as usize).max(1);
        let debut = self.active.saturating_sub(places - 1).min(self.tabs.len() - places.min(self.tabs.len()));
        for (k, (i, t)) in self.tabs.iter().enumerate().skip(debut).take(places).enumerate() {
            let sel = i == self.active;
            let o = Rect::from_min_size(pos2(x0 + k as f32 * w, r.top() + 6.0), vec2(w - 6.0, HAUT - 12.0));
            let resp = ui.interact(o, egui::Id::unique(("onglet", t.id)), Sense::click());
            if sel || resp.hovered() {
                ui.painter().rect_filled(o, cr(6.0), if sel { p.sel_bg } else { p.hover_bg });
            }
            texte_max(ui, pos2(o.left() + 10.0, y), Align2::LEFT_CENTER, &t.name(), if sel { fb(13.0) } else { f(13.0) }, if sel { p.text } else { p.muted }, w - 34.0);
            if t.dirty() {
                ui.painter().circle_filled(pos2(o.right() - 9.0, y), 3.0, p.accent);
            }
            if resp.middle_clicked() {
                acts.push(Act::CloseTab(i));
            } else if resp.clicked() {
                acts.push(Act::ActivateTab(i));
            }
            resp.on_hover_text(format!("{}\n{}", t.path.to_string_lossy(), tr!("Clic du milieu : fermer (Ctrl+W)")));
        }
    }

    /// Menu ⋯ : ce qui sert de temps en temps. Tout le reste est dans la palette (Ctrl+K).
    fn menu_plus(&self, resp: &egui::Response, erreur: bool, acts: &mut Vec<Act>) -> Option<Rect> {
        let kind = self.tabs[self.active].kind;
        let mut items: Vec<Option<(&str, Icon, &str, String)>> = vec![Some(("open", Icon::Open, tr!("Ouvrir…"), self.touche("ouvrir"))), None];
        items.push(Some(("renommer", Icon::Edit, tr!("Renommer…"), self.touche("renommer"))));
        items.push(Some(("supprimer", Icon::Trash, tr!("Supprimer"), self.touche("supprimer"))));
        items.push(Some(("montrer", Icon::Folder, info_montrer(), self.touche("montrer"))));
        items.push(Some(("chemin", Icon::Link, tr!("Copier le chemin"), self.touche("chemin"))));
        items.push(None);
        if kind == Kind::Image && !erreur {
            items.push(Some(("comparer", Icon::Half, tr!("Comparer"), self.touche("comparer"))));
        }
        if !erreur && !convert::targets(kind, &kind::ext(&self.tabs[self.active].path)).is_empty() {
            items.push(Some(("table", Icon::Crop, tr!("Atelier"), self.touche("table"))));
        }
        items.push(Some(("palette", Icon::Command, tr!("Commandes"), "Ctrl+K".into())));
        items.push(Some(("reglages", Icon::Settings, tr!("Réglages…"), String::new())));
        let p = self.pal;
        Popup::menu(resp)
            .show(|ui| {
                ui.set_width(268.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for it in items {
                    let Some((id, ic, t, k)) = it else {
                        filet(ui, &p);
                        continue;
                    };
                    let (r, resp) = ui.allocate_exact_size(vec2(268.0, 32.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, cr(5.0), p.hover_bg);
                    }
                    icone(ui, pos2(r.left() + 16.0, r.center().y), 16.0, ic, p.muted);
                    let kr = texte(ui, pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, &socle::i18n::keys(&k), f(12.0), p.muted);
                    texte_max(ui, pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, t, f(13.5), p.text, kr.left() - r.left() - 44.0);
                    if resp.clicked() {
                        acts.push(Act::Commande(id.into()));
                        ui.close();
                    }
                }
            })
            .map(|r| r.response.rect)
    }

    // ---------- Barre du bas ----------

    /// Image, PDF, CBZ : précédent, position, suivant, et le zoom. Centrée.
    fn barre_pages(&mut self, ui: &mut Ui, r: Rect, kind: Kind, total: usize, pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let ppp = ui.ctx().pixels_per_point();
        let t = &self.tabs[self.active];
        let zoom_img = |v: &ImgV| v.zoom.map(|z| format!("{:.0} %", z * ppp * 100.0));
        let (compte, zoom) = match &t.view {
            View::Pdf(v) => (Some((v.page as usize, v.pages as usize)), Some(format!("{:.0} %", v.zoom * 100.0))),
            View::Cbz(v) => (Some((v.page, v.pages.len())), zoom_img(&v.img)),
            View::Image(v) => (pos.map(|i| (i, total)), zoom_img(v)),
            _ => return,
        };
        let compte = compte.filter(|c| c.1 > 1);
        let w_z = 68.0;
        let w = 36.0 * 2.0 + w_z + 4.0 + if compte.is_some() { 36.0 * 2.0 + 88.0 + 4.0 + 20.0 } else { 0.0 };
        let mut g = Rangee { ui, p: &p, x: (r.center().x - w / 2.0).round(), y: r.center().y };
        if let Some((i, n)) = compte {
            let (a, b) = if kind == Kind::Image { (tr!("Image précédente (←)"), tr!("Image suivante (→)")) } else { (tr!("Page précédente (←)"), tr!("Page suivante (→)")) };
            let avant = g.ico("prec", Icon::ArrowLeft, false, a).clicked();
            g.texte(&format!("{} / {n}", i + 1), 88.0);
            let apres = g.ico("suiv", Icon::ArrowRight, false, b).clicked();
            g.x += 20.0;
            if avant || apres {
                let d: i32 = if apres { 1 } else { -1 };
                match kind {
                    Kind::Image => acts.push(Act::Neighbour(d)),
                    Kind::Cbz => acts.push(Act::PageCbz(d as isize)),
                    _ => acts.push(Act::PagePdf(apres)),
                }
            }
        }
        if g.signe("zm", "−", tr!("Dézoomer (−)")).clicked() {
            acts.push(Act::Zoom(Some(0.8)));
        }
        let rz = Rect::from_min_size(pos2(g.x, g.y - 16.0), vec2(w_z, 32.0));
        let lab = zoom.unwrap_or_else(|| tr!("Ajusté").to_string());
        if btn_plat(ui, "zoom", rz, false, &lab, None, tr!("Ajuster (0)"), &p).clicked() {
            acts.push(Act::Zoom(None));
        }
        g.x += w_z + 4.0;
        if g.signe("zp", "+", tr!("Zoomer (+)")).clicked() {
            acts.push(Act::Zoom(Some(1.25)));
        }
        if kind == Kind::Pdf {
            g.x = r.right() - 12.0 - 32.0;
            if g.ico("cherche", Icon::Search, false, tr!("Rechercher (Ctrl+F)")).clicked() {
                acts.push(Act::Commande("chercher_pdf".into()));
            }
        }
    }

    /// Son, vidéo : lecture, temps, position ; à droite sous-titres, piste audio, volume.
    fn barre_media(&mut self, ui: &mut Ui, r: Rect, avec_frise: bool, acts: &mut Vec<Act>) {
        let p = self.pal;
        let video = self.tabs[self.active].kind == Kind::Video;
        let (x0, x1) = (r.left() + 18.0, r.right() - 18.0);
        let mut cuts: Vec<Rect> = Vec::new();
        let t = &mut self.tabs[self.active];
        let Tab { view, sel, .. } = t;
        let View::Media(m) = view else { return };
        if m.err.is_some() {
            return;
        }
        if avec_frise {
            frise(ui, Rect::from_min_max(r.min + vec2(18.0, 0.0), pos2(x1, r.top() + FRISE)), m, sel, &p);
        }
        let Some(pl) = m.p.as_mut() else { return };
        let dur = pl.duration.max(0.001);
        if video && !avec_frise {
            // position : un trait fin, la plage choisie en clair
            let yl = r.top() + 12.0;
            let xt = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
            let trait_ = |a: f32, b: f32, c: Color32| ui.painter().rect_filled(Rect::from_min_max(pos2(a, yl - 2.0), pos2(b.max(a), yl + 2.0)), cr(2.0), c);
            trait_(x0, x1, p.muted.gamma_multiply(0.35));
            if let (Some(a), Some(b)) = *sel {
                trait_(xt(a), xt(b), p.muted.gamma_multiply(0.6));
            }
            let x = xt(pl.time());
            trait_(x0, x, p.accent);
            ui.painter().circle_filled(pos2(x, yl), 6.0, p.accent);
            let loin = (-1e6, 1e6);
            glisser(ui, "position", Rect::from_min_max(pos2(x0, yl - 10.0), pos2(x1, yl + 10.0)), x0, x1, pl, sel, loin, &[]);
        }
        let y = if video { r.bottom() - 25.0 } else { r.center().y };
        let rp = Rect::from_min_size(pos2(x0 - 4.0, y - 18.0), vec2(44.0, 36.0));
        let (ic, info) = if pl.playing() { (Icon::Pause, tr!("Pause (Espace)")) } else { (Icon::Play, tr!("Lecture (Espace)")) };
        if btn(ui, "lecture", rp, Genre::Principal, false, false, "", Some(ic), info, &p).clicked() {
            pl.toggle();
        }
        texte(ui, pos2(rp.right() + 14.0, y), Align2::LEFT_CENTER, &format!("{} / {}", mmss(pl.time().min(dur)), mmss(dur)), mono(13.5), p.text);
        let st = video && (m.subs.is_some() || !m.st_pistes.is_empty());
        let n = st as usize + !m.pistes.is_empty() as usize;
        let mut g = Rangee { ui, p: &p, x: x1 - 112.0 - 36.0 * n as f32, y };
        if st {
            let rst = g.ico("st", Icon::Subs, m.subs.is_some() && m.subs_on, tr!("Sous-titres (V)"));
            cuts.extend(menu_sous_titres(&rst, m, acts));
        }
        if !m.pistes.is_empty() {
            let rpi = g.ico("pistes", Icon::Audio, false, tr!("Piste audio"));
            let menu = Popup::menu(&rpi).show(|ui| {
                ui.set_min_width(200.0);
                for (i, t) in m.pistes.iter().enumerate() {
                    if ui.selectable_label(t.active, &t.nom).clicked() {
                        acts.push(Act::Piste(i));
                    }
                }
            });
            cuts.extend(menu.map(|r| r.response.rect));
        }
        let gx = g.x;
        if let Some(pl) = m.p.as_mut() {
            let avant = pl.volume;
            volume(ui, gx, y, pl, &p);
            if pl.volume != avant {
                self.s.retenir_volume(pl);
            }
        }
        self.occl.extend(cuts);
    }

    // ---------- Volet ----------

    #[allow(clippy::too_many_arguments)]
    fn draw_volet(&mut self, ui: &mut Ui, r: Rect, kind: Kind, v: Volet, nb: &Arc<Vec<PathBuf>>, pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let mut x = r.left() + 14.0;
        let y = r.top() + 20.0;
        let mut choix = None;
        for o in volets(kind) {
            let sel = *o == v;
            let font = if sel { fb(13.0) } else { f(13.0) };
            let w = ui.painter().layout_no_wrap(o.nom().to_string(), font.clone(), p.text).size().x;
            let z = Rect::from_min_max(pos2(x - 6.0, r.top() + 4.0), pos2(x + w + 6.0, r.top() + 36.0));
            let resp = ui.interact(z, egui::Id::unique(("volet", o.id())), Sense::click());
            texte(ui, pos2(x, y), Align2::LEFT_CENTER, o.nom(), font, if sel || resp.hovered() { p.text } else { p.muted });
            if sel {
                ui.painter().hline(x..=x + w, r.top() + 35.0, Stroke::new(2.0, p.accent));
            }
            if resp.clicked() {
                choix = Some(*o);
            }
            x += w + 14.0;
        }
        ui.painter().hline(r.x_range(), r.top() + 36.0, Stroke::new(1.0, p.border));
        if let Some(o) = choix {
            self.ouvrir_volet(o);
        }
        let c = Rect::from_min_max(pos2(r.left() + 8.0, r.top() + 44.0), pos2(r.right() - 8.0, r.bottom() - 8.0));
        if c.height() < 40.0 {
            return;
        }
        ui.scope_builder(UiBuilder::new().id_salt(("volet", v.id())).max_rect(c), |ui| {
            ui.set_clip_rect(c);
            ui.spacing_mut().item_spacing.y = 2.0;
            match v {
                Volet::Dossier => self.v_dossier(ui, nb, pos, acts),
                Volet::Pages => self.v_pages(ui, c),
                Volet::Convertir => {
                    let cv = Rect::from_min_size(c.min, vec2(c.width(), c.height().min(250.0)));
                    self.b_convertir(ui, cv, c.left() + 8.0, c.right() - 8.0, &p, acts, false);
                }
                _ => {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match v {
                        Volet::Outils => self.v_outils(ui, acts),
                        Volet::Extraire => self.v_extraire(ui, acts),
                        _ => self.v_infos(ui, acts),
                    });
                }
            }
        });
    }

    /// Fichiers du dossier : vignette ou icône, et le nom.
    fn v_dossier(&mut self, ui: &mut Ui, nb: &Arc<Vec<PathBuf>>, pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        if nb.is_empty() {
            return;
        }
        self.assurer_planche(ui.ctx(), nb, pos);
        const H: f32 = 40.0;
        // le fichier ouvert reste visible quand il change
        let vu = egui::Id::unique("volet-dossier-vu");
        let bouge = pos.is_some() && ui.data(|d| d.get_temp::<Option<usize>>(vu)).flatten() != pos;
        let mut zone = egui::ScrollArea::vertical().id_salt("dossier").auto_shrink([false, false]);
        if bouge {
            ui.data_mut(|d| d.insert_temp(vu, pos));
            zone = zone.vertical_scroll_offset((pos.unwrap_or(0) as f32 * H - ui.available_height() / 2.0 + H / 2.0).max(0.0));
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        zone.show_rows(ui, H, nb.len(), |ui, lignes| {
            for i in lignes {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, H), Sense::hover());
                let resp = ui.interact(r, egui::Id::unique(("voisin", i)), Sense::click());
                let sel = Some(i) == pos;
                if sel || resp.hovered() {
                    ui.painter().rect_filled(r.shrink2(vec2(0.0, 1.0)), cr(6.0), if sel { p.sel_bg } else { p.hover_bg });
                }
                let boite = Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(46.0, 30.0));
                match self.planche.as_ref().and_then(|pl| pl.items.get(i)) {
                    Some(it) if it.tex.is_some() => {
                        let k = (boite.width() / it.ratio).min(boite.height());
                        super::table::vignette(ui, Rect::from_center_size(boite.center(), vec2(k * it.ratio, k)), it, &nb[i], &p, 2.0);
                    }
                    _ => icone(ui, boite.center(), 18.0, Icon::for_extension(&kind::ext(&nb[i])), p.muted),
                }
                let nom = nb[i].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                texte_max(ui, pos2(boite.right() + 10.0, r.center().y), Align2::LEFT_CENTER, &nom, f(13.5), p.text, r.right() - boite.right() - 16.0);
                if resp.clicked() && !sel {
                    acts.push(Act::OpenPath(nb[i].clone()));
                }
                resp.on_hover_text(nom);
            }
        });
    }

    /// PDF : recherche, vignettes ou sommaire, double page, teinte.
    fn v_pages(&mut self, ui: &mut Ui, c: Rect) {
        let p = self.pal;
        let hist = &mut self.s.search_history;
        let View::Pdf(v) = &mut self.tabs[self.active].view else { return };
        let hits = pdf_find(ui, Rect::from_min_size(c.min + vec2(4.0, 0.0), vec2(c.width() - 8.0, 30.0)), v, &p, hist, false);
        let y = c.top() + 54.0;
        let mut g = Rangee { ui, p: &p, x: c.left() + 4.0, y };
        if g.ico("vignettes", Icon::Grid, !v.som_open, tr!("Vignettes")).clicked() {
            v.som_open = false;
        }
        if g.ico("sommaire", Icon::ListView, v.som_open, tr!("Sommaire")).clicked() {
            v.som_open = true;
        }
        let t = super::commands::teintes();
        let n = self.s.pdf_teinte as usize % t.len();
        g.x = c.right() - 72.0;
        if g.ico("double", Icon::Half, v.double, tr!("Deux pages")).clicked() {
            self.s.pdf_double = !self.s.pdf_double;
        }
        if g.ico("teinte", t[n].1, n > 0, &tr!("{t} · clic : changer", t = t[n].0)).clicked() {
            self.s.pdf_teinte = ((n + 1) % t.len()) as u8;
        }
        let reste = Rect::from_min_max(pos2(c.left(), y + 26.0), c.max);
        if reste.height() < 40.0 {
            return;
        }
        if v.som_open {
            sommaire(ui, reste, v, &p);
            return;
        }
        const COL: usize = 3;
        let w = ((reste.width() - 16.0) / COL as f32 - 12.0).max(40.0);
        let h = w * v.sizes.first().map_or(1.414, |s| s.1 / s.0).clamp(0.5, 2.0);
        let rangs = (v.pages as usize).div_ceil(COL);
        ui.scope_builder(UiBuilder::new().max_rect(reste), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical().id_salt("vignettes").auto_shrink([false, false]).show_rows(ui, h + 28.0, rangs, |ui, lignes| {
                v.mini_vu = (lignes.start * COL + COL) as u32;
                for l in lignes {
                    let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), h + 28.0), Sense::hover());
                    for k in 0..COL {
                        let i = (l * COL + k) as u32;
                        if i >= v.pages {
                            break;
                        }
                        let r = Rect::from_min_size(rr.min + vec2(6.0 + k as f32 * (w + 12.0), 5.0), vec2(w, h));
                        match v.mini.get(&i) {
                            Some(t) => {
                                ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            None => {
                                ui.painter().rect_filled(r, cr(1.0), papier(v.teinte));
                                v.demander(i, MINI_PAGE);
                            }
                        }
                        let ici = v.ligne(v.page) == v.ligne(i);
                        if ici {
                            ui.painter().rect_stroke(r.expand(4.0), cr(4.0), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
                        }
                        let trouve = hits.contains(&i);
                        texte(ui, pos2(r.center().x, r.bottom() + 5.0), Align2::CENTER_TOP, &format!("{}", i + 1), mono(11.0), if trouve { p.accent } else if ici { p.text } else { p.muted });
                        if ui.interact(r, egui::Id::unique(("pg", i)), Sense::click()).clicked() {
                            v.scroll_to = Some(i);
                        }
                    }
                }
            });
        });
    }

    /// Image : retouches courantes. Le rognage ouvre l'atelier.
    fn v_outils(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal;
        let modifiee = matches!(&self.tabs[self.active].view, View::Image(v) if !v.history.is_empty());
        let mut l: Vec<Option<(&str, Icon, &str)>> = vec![
            Some(("img:Pivoter à gauche", Icon::RotL, tr!("Pivoter à gauche"))),
            Some(("img:Pivoter à droite", Icon::RotR, tr!("Pivoter à droite"))),
            Some(("img:Miroir horizontal", Icon::FlipH, tr!("Miroir horizontal"))),
            Some(("img:Miroir vertical", Icon::FlipV, tr!("Miroir vertical"))),
            None,
            Some(("crop", Icon::Crop, tr!("Rogner"))),
            Some(("img:Réduire 50 %", Icon::Resize, tr!("Réduire 50 %"))),
            Some(("img:Limiter à 1920 px", Icon::Resize, tr!("Max 1920 px"))),
            None,
            Some(("infos", Icon::Shield, tr!("Supprimer GPS et infos…"))),
        ];
        if modifiee {
            l.extend([None, Some(("undo", Icon::Undo, tr!("Annuler"))), Some(("replace", Icon::Save, tr!("Remplacer l'original")))]);
        }
        for x in l {
            match x {
                Some((id, ic, t)) => {
                    if ligne(ui, id, ic, t, &p) {
                        acts.push(Act::Commande(id.into()));
                    }
                }
                None => filet(ui, &p),
            }
        }
    }

    /// Son, vidéo : la plage, le format, « Extraire » ; puis capture, boucle, vitesse.
    fn v_extraire(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal;
        let extrait = self.extrait;
        let t = &mut self.tabs[self.active];
        let (kind, ext) = (t.kind, kind::ext(&t.path));
        let dur = t.player().map_or(0.0, |x| x.duration);
        let (a, b) = (t.sel.0.unwrap_or(0.0), t.sel.1.unwrap_or(dur));
        let plage = t.range().is_some();
        for (id, ic, lab, val) in [("in", Icon::MarkIn, tr!("Début ici"), a), ("out", Icon::MarkOut, tr!("Fin ici"), b)] {
            let haut = ui.cursor().top();
            if ligne(ui, id, ic, lab, &p) {
                acts.push(Act::Commande(id.into()));
            }
            texte(ui, pos2(ui.max_rect().right() - 14.0, haut + 17.0), Align2::RIGHT_CENTER, &hms(val), mono(13.0), if plage { p.accent } else { p.muted });
        }
        if plage && ligne(ui, "keepall", Icon::Reset, tr!("Tout garder"), &p) {
            acts.push(Act::Commande("keepall".into()));
        }
        filet(ui, &p);
        let choix = extraits(kind, &ext);
        let actif = if choix.iter().any(|c| c.0 == extrait) { extrait } else { Extrait::Copie };
        for (e, _, detail) in &choix {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                if ui.radio(*e == actif, detail).clicked() {
                    acts.push(Act::Extrait(*e));
                }
            });
            ui.add_space(4.0);
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        let rb = Rect::from_min_size(r.min + vec2(8.0, 6.0), vec2(r.width() - 22.0, 36.0));
        let lab = if plage { tr!("Extraire {d}", d = duree(b - a)) } else { tr!("Extraire").to_string() };
        if btn(ui, "extraire", rb, Genre::Principal, false, false, &lab, Some(Icon::Scissors), tr!("Enregistrer à côté (Ctrl+S)"), &p).clicked() {
            acts.push(Act::Extract);
        }
        filet(ui, &p);
        if kind == Kind::Video && ligne(ui, "capture", Icon::Camera, tr!("Capturer l'image"), &p) {
            acts.push(Act::Capture);
        }
        let View::Media(m) = &mut self.tabs[self.active].view else { return };
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.checkbox(&mut m.loop_sel, tr!("Boucle"));
        });
        ui.add_space(6.0);
        if let Some(pl) = m.p.as_mut() {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.x = 4.0;
                for v in [0.5, 1.0, 1.5, 2.0] {
                    if ui.selectable_label((pl.rate - v).abs() < 1e-3, format!("{}×", kind::dec(v.to_string()))).clicked() {
                        pl.set_rate(v);
                    }
                }
            });
        }
    }

    /// Tout ce qu'on sait du fichier, une ligne par information.
    fn v_infos(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal;
        let t = &self.tabs[self.active];
        let mut l: Vec<(&str, String)> = vec![(tr!("Nom"), t.name()), (tr!("Dossier"), t.path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())];
        match &t.view {
            View::Image(v) if v.dims().0 > 0 => {
                let (w, h) = v.dims();
                l.push((tr!("Dimensions"), format!("{w} × {h} · {} Mpx", kind::dec(format!("{:.1}", w as f64 * h as f64 / 1e6)))));
                if let Some(i) = &v.prise {
                    l.extend(i.date.as_deref().and_then(date_exif).map(|d| (tr!("Prise le"), d)));
                    l.extend(i.camera.iter().map(|c| (tr!("Appareil"), c.clone())));
                }
            }
            View::Media(m) => {
                if let Some(pl) = &m.p {
                    l.push((tr!("Durée"), mmss(pl.duration)));
                    if pl.size.0 > 0 {
                        l.push((tr!("Dimensions"), format!("{} × {}", pl.size.0, pl.size.1)));
                    }
                    if pl.duration > 0.0 {
                        let k = t.size as f64 * 8.0 / pl.duration / 1000.0;
                        l.push((tr!("Débit"), if k > 2000.0 { kind::dec(format!("{:.1} Mb/s", k / 1000.0)) } else { format!("{k:.0} kb/s") }));
                    }
                }
            }
            View::Pdf(v) => l.push((tr!("Pages"), format!("{} · {}", v.pages, v.sizes.first().map(|s| format_papier(s.0, s.1)).unwrap_or_default()))),
            View::Cbz(v) => l.push((tr!("Pages"), v.pages.len().to_string())),
            View::Docx(d) => l.push((tr!("Mots"), docx::word_count(&d.blocs).to_string())),
            View::Text(v) => {
                l.push((tr!("Lignes"), v.text.lines().count().to_string()));
                l.push((tr!("Encodage"), v.enc.label().into()));
            }
            View::Zip(z) => {
                l.push((tr!("Fichiers"), z.len().to_string()));
                l.push((tr!("Décompressé"), kind::human_size(z.iter().map(|e| e.taille).sum())));
            }
            _ => {}
        }
        l.push((tr!("Taille"), kind::human_size(t.size)));
        if let Some((d, h)) = date_heure(t.modified) {
            l.push((tr!("Modifié"), format!("{d} {h}")));
        }
        ui.add_space(4.0);
        for (k, v) in l {
            let x = ui.cursor().left() + 8.0;
            let y = ui.cursor().top();
            let w = ui.available_width() - 110.0;
            texte(ui, pos2(x, y), Align2::LEFT_TOP, k, f(13.0), p.muted);
            let mut job = LayoutJob::simple(v, f(13.0), p.text, w);
            job.wrap.break_anywhere = true;
            let g = ui.painter().layout_job(job);
            let h = g.size().y;
            ui.painter().galley(pos2(x + 92.0, y), g, p.text);
            ui.allocate_exact_size(vec2(ui.available_width(), h + 9.0), Sense::hover());
        }
        filet(ui, &p);
        if ligne(ui, "montrer", Icon::Folder, info_montrer(), &p) {
            acts.push(Act::Commande("montrer".into()));
        }
        if ligne(ui, "chemin", Icon::Link, tr!("Copier le chemin"), &p) {
            acts.push(Act::CopyPath);
        }
    }
}

/// Menu des sous-titres : aucun, pistes du fichier, fichier à côté, charger.
fn menu_sous_titres(rst: &egui::Response, m: &mut MedV, acts: &mut Vec<Act>) -> Option<Rect> {
    if m.st_pistes.is_empty() {
        if rst.clicked() {
            m.subs_on = !m.subs_on;
        }
        return None;
    }
    let menu = Popup::menu(rst).show(|ui| {
        ui.set_min_width(200.0);
        if ui.selectable_label(m.subs.is_none() || !m.subs_on, tr!("Sans sous-titres")).clicked() {
            m.subs_on = false;
        }
        for (f, n) in &m.st_pistes {
            if ui.selectable_label(m.subs_on && m.st_choix == Some(*f), n).clicked() {
                acts.push(Act::SousTitres(*f));
            }
        }
        let fichier = if m.st_choix.is_none() { m.subs.as_ref() } else { m.st_fichier.as_ref() }.map(|s| s.0.clone());
        if let Some(n) = fichier
            && ui.selectable_label(m.subs_on && m.st_choix.is_none(), n).clicked() {
                m.subs_on = true;
                if m.st_choix.take().is_some() {
                    (m.subs, m.st_lu) = (m.st_fichier.take(), None);
                }
            }
        if ui.selectable_label(false, tr!("Charger un fichier…")).clicked() {
            acts.push(Act::LoadSubs);
        }
    });
    menu.map(|r| r.response.rect)
}

/// Forme d'onde au milieu de la zone : ce qui est lu en accent ; un clic s'y déplace. `coupe` : les
/// crochets de l'extrait sont affichés et se déplacent.
fn onde(ui: &Ui, r: Rect, pk: Option<&[f32]>, pl: &mut Player, sel: &mut (Option<f64>, Option<f64>), coupe: bool, p: &Palette) {
    let dur = pl.duration.max(0.001);
    let haut = (r.height() * 0.28).clamp(20.0, 170.0);
    let bas = haut * 0.35;
    let y = r.center().y + (haut - bas) / 2.0;
    let (x0, x1) = (r.left(), r.right());
    let xt = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
    let plage = sel.0.is_some() || sel.1.is_some();
    let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
    let (xi, xo, xl) = (xt(a), xt(b), xt(pl.time()));
    let Some(pk) = pk.filter(|v| !v.is_empty()) else {
        texte(ui, r.center(), Align2::CENTER_CENTER, tr!("Analyse…"), f(14.0), p.muted);
        return;
    };
    let n = (((x1 - x0) / 4.0) as usize).max(1);
    for i in 0..n {
        let s0 = i * pk.len() / n;
        let s1 = ((i + 1) * pk.len() / n).max(s0 + 1).min(pk.len());
        let v = pk[s0..s1].iter().cloned().fold(0.0f32, f32::max).sqrt().clamp(0.03, 1.0);
        let x = x0 + i as f32 * 4.0 + 1.0;
        let c = if x <= xl { p.accent } else { p.text.gamma_multiply(0.8) }.gamma_multiply(if x >= xi && x <= xo { 1.0 } else { 0.4 });
        ui.painter().rect_filled(Rect::from_min_max(pos2(x, y - haut * v), pos2(x + 2.5, y - 1.0)), CornerRadius::ZERO, c);
        ui.painter().rect_filled(Rect::from_min_max(pos2(x, y + 1.0), pos2(x + 2.5, y + 1.0 + bas * v)), CornerRadius::ZERO, c.gamma_multiply(0.38));
    }
    ui.painter().vline(xl, (y - haut - 6.0)..=(y + bas + 6.0), Stroke::new(1.5, p.text));
    let prises = if coupe || plage {
        crochets(ui, xi, xo, y - haut - 24.0, y + bas + 8.0, plage, a, b, p.accent, p.muted);
        (xi, xo)
    } else {
        (-1e6, 1e6)
    };
    glisser(ui, "onde", Rect::from_min_max(pos2(x0 - 8.0, y - haut - 30.0), pos2(x1 + 8.0, y + bas + 10.0)), x0, x1, pl, sel, prises, &[]);
}

/// Frise d'une vidéo (onglet « Extraire ») : images, crochets de la plage, points forts et phrases
/// trouvées, règle des temps.
fn frise(ui: &Ui, r: Rect, m: &mut MedV, sel: &mut (Option<f64>, Option<f64>), p: &Palette) {
    let Some(pl) = m.p.as_mut() else { return };
    let dur = pl.duration.max(0.001);
    let (x0, x1) = (r.left(), r.right());
    let (fy0, fh) = (r.top() + 34.0, 48.0);
    let xt = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
    let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
    let coupe = sel.0.is_some() || sel.1.is_some();
    let (xi, xo, xl) = (xt(a), xt(b), xt(pl.time()));
    let n = (((x1 - x0) / 84.0).round() as usize).clamp(4, 24);
    let iw = (x1 - x0) / n as f32;
    let nth = m.thumbs.len();
    for k in 0..n {
        let c = Rect::from_min_size(pos2(x0 + k as f32 * iw, fy0), vec2(iw - 1.0, fh));
        let idx = (((k as f32 + 0.5) / n as f32) * nth as f32) as usize;
        match (0..nth).flat_map(|d| [idx.saturating_sub(d), (idx + d).min(nth.saturating_sub(1))]).find_map(|i| m.thumbs.get(i).and_then(|t| t.as_ref())) {
            Some(t) => {
                // recadrée au format de la tuile
                let (ra, ta) = (c.width() / c.height(), t.size_vec2().x / t.size_vec2().y);
                let (w, h) = if ta > ra { (ra / ta, 1.0) } else { (1.0, ta / ra) };
                let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(w, h));
                ui.painter().image(t.id(), c, uv, Color32::WHITE);
            }
            None => {
                ui.painter().rect_filled(c, CornerRadius::ZERO, Color32::from_black_alpha(90));
            }
        }
    }
    let voile = Color32::from_black_alpha(140);
    ui.painter().rect_filled(Rect::from_min_max(pos2(x0, fy0), pos2(xi, fy0 + fh)), CornerRadius::ZERO, voile);
    ui.painter().rect_filled(Rect::from_min_max(pos2(xo, fy0), pos2(x1, fy0 + fh)), CornerRadius::ZERO, voile);
    let (yh, yb) = (fy0 - 18.0, fy0 + fh + 4.0);
    crochets(ui, xi, xo, yh, yb, coupe, a, b, p.accent, p.muted);
    let mut marks: Vec<Mark> = m.moments.iter().flatten().map(|x| (x.t, p.text, tr!("Point fort · {t}", t = hms(x.t)))).collect();
    if m.sfind_open {
        marks.extend(m.sfind_hits.iter().map(|t| (*t + m.sub_offset, p.accent, hms(*t + m.sub_offset))));
    }
    let souris = ui.input(|i| i.pointer.hover_pos());
    for (t, c, info) in &marks {
        let x = xt(*t);
        ui.painter().add(egui::Shape::convex_polygon(vec![pos2(x - 4.0, fy0 - 9.0), pos2(x + 4.0, fy0 - 9.0), pos2(x, fy0 - 3.0)], *c, Stroke::NONE));
        if souris.is_some_and(|h| (h.x - x).abs() < 6.0 && h.y > fy0 - 14.0 && h.y < fy0 + fh) {
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("repere"), egui::PopupAnchor::Pointer).show(|ui| ui.label(info));
        }
    }
    ui.painter().vline(xl, (fy0 - 6.0)..=yb, Stroke::new(2.0, p.text));
    regle(ui, x0, x1, yb + 2.0, dur, p.muted);
    let snaps: Vec<f64> = marks.iter().map(|m| m.0).collect();
    glisser(ui, "frise", Rect::from_min_max(pos2(x0 - 8.0, yh - 8.0), pos2(x1 + 8.0, yb)), x0, x1, pl, sel, (xi, xo), &snaps);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les onglets du volet tiennent dans sa plus petite largeur, en français et en anglais.
    #[test]
    fn onglets_du_volet() {
        for k in [Kind::Image, Kind::Audio, Kind::Video, Kind::Pdf, Kind::Docx, Kind::Text, Kind::Zip, Kind::Cbz, Kind::Unknown] {
            let v = volets(k);
            assert!(v.contains(&Volet::Dossier) && v.contains(&Volet::Infos) && v.len() <= 4, "{k:?}");
        }
        // « Dossier Extraire Convertir Infos » : au plus 7,5 px par lettre en gras 13
        let w: f32 = volets(Kind::Video).iter().map(|v| v.nom().chars().count() as f32 * 7.5 + 14.0).sum();
        assert!(w < 272.0 + 14.0, "{w}");
    }
}
