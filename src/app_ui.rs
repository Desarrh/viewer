//! Dessin de l'interface.
//! A « Onde » (regarder, par défaut) : aucun panneau, le contenu domine, posé sur l'image nette
//! (fond d'écran, ou le contenu lui-même pour une image ou une vidéo), verre invisible, texte
//! détouré ; titre et compteur en Segoe UI Black, liste du dossier à droite.
//! B « Table » (retoucher : touche T) : voir `app_b.rs`.
//! Chiffres repris de la maquette (socle, examples/maquettes_lecteur3.rs), pour 1280 × 800 pt.

use super::*;
use crate::icons::{self, Icon};
use egui::{Popup, Response, UiBuilder};
use socle::tr;

// ---------------------------------------------------------------------------------------------
// Petits outils de dessin
// ---------------------------------------------------------------------------------------------

pub(super) fn f(s: f32) -> FontId {
    FontId::proportional(s)
}
pub(super) fn fb(s: f32) -> FontId {
    FontId::new(s, theme::bold())
}
/// Segoe UI Black (titres et compteurs d'affiche), chargée juste après la 1re image (la 1re
/// image n'attend ni sa lecture ni sa préparation) ; d'ici là, le gras.
pub(crate) static AFFICHE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn fd(s: f32) -> FontId {
    if AFFICHE.load(std::sync::atomic::Ordering::Relaxed) { FontId::new(s, theme::display()) } else { FontId::new(s, theme::bold()) }
}
pub(super) fn mono(s: f32) -> FontId {
    FontId::monospace(s)
}
pub(super) fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r as u8)
}
pub(super) fn texte(ui: &Ui, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32) -> Rect {
    ui.painter().text(pos, al, s, font, c)
}
pub(super) fn icone(ui: &Ui, c: Pos2, taille: f32, ic: Icon, col: Color32) {
    icons::paint(ui.painter(), Rect::from_center_size(c, Vec2::splat(taille)), ic, col);
}

/// Texte tronqué (« … ») posé à gauche, à la couleur donnée. Renvoie son rectangle.
pub(super) fn texte_max(ui: &Ui, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32, max_w: f32) -> Rect {
    let g = socle::ui::trunc(ui, s, font, c, max_w.max(8.0));
    let r = al.anchor_size(pos, g.size());
    ui.painter().galley(r.min, g, c);
    r
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Genre {
    Principal,
    Secondaire,
    Icone,
}

/// Bouton au style des applis (celui de `theme::apply` : aplat, arrondi et bord du thème ;
/// action principale en aplat d'accent). Verre invisible : pas de fond, un trait au survol ou
/// quand le bouton est actif, icône détourée (le texte l'est par le socle).
#[allow(clippy::too_many_arguments)]
pub(super) fn btn(ui: &Ui, id: &str, r: Rect, g: Genre, actif: bool, inv: bool, t: &str, ic: Option<Icon>, info: &str, p: &Palette) -> Response {
    let resp = ui.interact(r, egui::Id::unique(("btn", id)), Sense::click());
    peindre(ui, r, g, resp.hovered(), actif, inv, t, ic, p);
    if info.is_empty() { resp } else { resp.on_hover_text(info) }
}

#[allow(clippy::too_many_arguments)]
fn peindre(ui: &Ui, r: Rect, g: Genre, survol: bool, actif: bool, inv: bool, t: &str, ic: Option<Icon>, p: &Palette) {
    let w = &ui.visuals().widgets;
    let v = if actif { &w.active } else if survol { &w.hovered } else { &w.inactive };
    let rayon = v.corner_radius;
    let pt = ui.painter();
    let mut fg = p.text;
    if inv {
        let trait_ = if g == Genre::Principal || actif { Stroke::new(1.5, p.accent) } else if survol { v.bg_stroke } else { Stroke::NONE };
        pt.rect_stroke(r, rayon, trait_, egui::StrokeKind::Inside);
        if g == Genre::Principal || actif {
            fg = if p.dark { theme::blend(p.accent, Color32::WHITE, 0.35) } else { theme::blend(p.accent, Color32::BLACK, 0.2) };
        }
    } else if g == Genre::Principal {
        pt.rect_filled(r, rayon, if survol { theme::blend(p.accent, Color32::WHITE, 0.08) } else { p.accent });
        fg = p.on_accent;
    } else {
        pt.rect(r, rayon, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
        if actif && g == Genre::Icone {
            // accent tiré d'une image, trop pâle en thème clair : assombri
            let pale = !p.dark && socle::theme::couleur::contraste(p.accent, p.popup) < 3.0;
            fg = if pale { crate::editor::assombrir(p.accent, p.popup) } else { p.accent };
        }
    }
    let font = f(14.0);
    let gal = (!t.is_empty()).then(|| pt.layout_no_wrap(t.to_string(), font, fg));
    let isz = if r.height() >= 48.0 { 20.0 } else { 16.0 };
    let iw = if ic.is_some() { isz } else { 0.0 };
    let ecart = if ic.is_some() && gal.is_some() { 8.0 } else { 0.0 };
    let total = iw + ecart + gal.as_ref().map_or(0.0, |g| g.size().x);
    let mut x = (r.center().x - total / 2.0).round();
    if let Some(i) = ic {
        let c = pos2(x + iw / 2.0, r.center().y);
        if inv {
            let o = if p.dark { Color32::from_black_alpha(120) } else { Color32::from_white_alpha(170) };
            let d = 1.0 / ui.ctx().pixels_per_point();
            for dv in [vec2(-d, 0.0), vec2(d, 0.0), vec2(0.0, -d), vec2(0.0, d)] {
                icone(ui, c + dv, isz, i, o);
            }
        }
        icone(ui, c, isz, i, fg);
        x += iw + ecart;
    }
    if let Some(g) = gal {
        pt.galley(pos2(x, r.center().y - g.size().y / 2.0), g, fg);
    }
}

/// « 54,5 s », « 3 min 25 », « 1 h 05 » : durée d'un extrait.
pub(super) fn duree(d: f64) -> String {
    let d = d.max(0.0);
    if d < 60.0 {
        tr!("{s} s", s = kind::dec(format!("{d:.1}")))
    } else if d < 3600.0 {
        tr!("{m} min {s}", m = (d / 60.0) as u32, s = format!("{:02}", (d % 60.0) as u32))
    } else {
        tr!("{h} h {m}", h = (d / 3600.0) as u32, m = format!("{:02}", ((d % 3600.0) / 60.0) as u32))
    }
}

/// Compteur d'affiche : « 01:12 », « 1:02:03 ».
pub(super) fn mmss(t: f64) -> String {
    let s = t.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// Date et heure locales d'un fichier : (« 14/09/2026 », « 07:12 »).
pub(super) fn date_heure(t: Option<std::time::SystemTime>) -> Option<(String, String)> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let d = t?.duration_since(std::time::UNIX_EPOCH).ok()?;
    let v = (d.as_secs() + 11_644_473_600) * 10_000_000 + d.subsec_nanos() as u64 / 100;
    let ft = FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 };
    let (mut utc, mut loc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc).ok()?;
    }
    let date = if socle::i18n::current() == "fr" { format!("{:02}/{:02}/{}", loc.wDay, loc.wMonth, loc.wYear) } else { format!("{:02}/{:02}/{}", loc.wMonth, loc.wDay, loc.wYear) };
    Some((date, format!("{:02}:{:02}", loc.wHour, loc.wMinute)))
}

/// Pas de la règle des temps (secondes) pour ~15 graduations, et étiquette toutes les 3.
fn pas_regle(duree: f64) -> f64 {
    [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0].into_iter().find(|p| duree / p <= 18.0).unwrap_or(7200.0)
}

/// Règle des temps sous une onde ou une frise.
pub(super) fn regle(ui: &Ui, x0: f32, x1: f32, y: f32, dur: f64, doux: Color32) {
    let dur = dur.max(0.001);
    let pas = pas_regle(dur);
    let xt = |t: f64| x0 + (x1 - x0) * (t / dur) as f32;
    let mut k = 0u32;
    let mut t = 0.0;
    while t <= dur + 1e-6 {
        let grand = k.is_multiple_of(3);
        let xx = xt(t);
        ui.painter().vline(xx, y..=y + if grand { 7.0 } else { 4.0 }, Stroke::new(1.0, doux));
        if grand && xx < x1 - 30.0 {
            let s = t as u64;
            let lab = if dur >= 3600.0 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) };
            texte(ui, pos2(xx + 3.0, y + 9.0), Align2::LEFT_TOP, &lab, mono(10.5), doux);
        }
        t += pas;
        k += 1;
    }
}

/// Mise en page de A : marges et échelle (maquette à 1280 × 800 pt).
#[derive(Clone, Copy)]
pub(super) struct La {
    pub ec: Rect,
    pub x0: f32,
    pub x1: f32,
    /// échelle verticale (positions), et générale (tailles des titres)
    pub sy: f32,
    pub k: f32,
}

impl La {
    pub fn new(ec: Rect) -> La {
        let k = (ec.width() / 1280.0).min(ec.height() / 800.0).clamp(0.62, 1.3);
        let sy = (ec.height() / 800.0).clamp(0.6, 1.6);
        let m = (56.0 * k).clamp(26.0, 64.0);
        La { ec, x0: ec.left() + m, x1: ec.right() - m, sy, k }
    }
    pub fn y(&self, v: f32) -> f32 {
        self.ec.top() + v * self.sy
    }
}

/// Ce que l'interface demande ; exécuté après le dessin (pas d'emprunt croisé).
pub(super) enum Act {
    OpenDialog,
    Palette,
    Fullscreen,
    Table(bool),
    ClosePreview,
    Neighbour(i32),
    OpenPath(PathBuf),
    ActivateTab(usize),
    CloseTab(usize),
    Capture,
    Extract,
    Convert,
    Edit(&'static str),
    Undo,
    Save(bool),
    LoadSubs,
    CopyPath,
    /// Commande de la palette, par son identifiant
    Commande(String),
    /// Zoom du contenu : facteur, ou ajusté
    Zoom(Option<f32>),
    PagePdf(bool),
    Piste(usize),
    BasculerSubs,
    SousTitres(u64),
    Comparer,
    ComparerZoom(Option<f32>),
    ComparerVoisine(i32),
    /// CBZ : avancer ou reculer de n pages
    PageCbz(isize),
    Explorer(PathBuf),
    Target(Target),
    Extrait(Extrait),
    Batch,
    DragOut,
    Revert,
    Infos,
    Dossier,
}

/// Choix du format d'extrait d'un son ou d'une vidéo : (choix, libellé du bouton, détail).
pub(super) fn extraits(kind: Kind, ext: &str) -> Vec<(Extrait, String, String)> {
    let mut v = Vec::new();
    if kind == Kind::Video {
        v.push((Extrait::Copie, "MP4".to_string(), tr!("MP4 rapide").to_string()));
        v.push((Extrait::Precis, tr!("MP4 précis").to_string(), tr!("MP4 précis, plus lent").to_string()));
        v.push((Extrait::Vers(Target::Gif), "GIF".to_string(), tr!("GIF animé").to_string()));
        v.push((Extrait::Vers(Target::Mp3), "MP3".to_string(), tr!("MP3, son seul").to_string()));
    } else {
        if ext == "mp3" {
            v.push((Extrait::Copie, "MP3".to_string(), tr!("MP3 rapide").to_string()));
        } else {
            v.push((Extrait::Copie, "WAV".to_string(), "WAV".to_string()));
            v.push((Extrait::Vers(Target::Mp3), "MP3".to_string(), tr!("MP3 réencodé").to_string()));
        }
        if ext == "mp3" {
            v.push((Extrait::Vers(Target::Wav), "WAV".to_string(), "WAV".to_string()));
        }
    }
    v
}

impl App {
    // -----------------------------------------------------------------------------------------
    // Image entière
    // -----------------------------------------------------------------------------------------

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.hab.debut(&ctx);
        if self.hab.modifie() {
            self.s.apparence = Some(self.hab.apparence.clone());
        }
        self.pal = *self.hab.palette();
        if self.maj.debut(&ctx) {
            self.s.maj = self.maj.reglages.clone();
        }
        // un texte non enregistré ou une conversion en cours : l'ancienne version reste ouverte jusque-là
        if self.maj.terminee() && !self.want_exit && !self.travaille() && !self.tabs.iter().any(|t| t.dirty()) {
            // la nouvelle version tourne : on enregistre et on quitte (l'aperçu en veille, ancienne version, quitte aussi)
            if let Some(exe) = &self.exe {
                let _ = winx::programme(exe).arg("--quitter-apercu").spawn();
            }
            self.want_exit = true;
        }
        self.occupe_copper();
        self.tick(&ctx);
        self.autosave(&ctx);
        self.keys(&ctx);
        self.occl.clear();
        self.nets.clear();
        self.chrome = true;
        self.marge_bas = 0.0;
        self.fond_contenu(&ctx);
        let mut acts = Vec::new();
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            if self.tabs.is_empty() {
                self.draw_home(ui, &mut acts);
            } else if self.table {
                self.draw_b(ui, &mut acts);
            } else {
                self.draw_a(ui, &mut acts);
            }
        });
        self.draw_haut(&ctx);
        if self.drop_hover {
            let p = self.pal;
            let r = ctx.content_rect().shrink(18.0);
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            painter.rect_filled(r, cr(14.0), p.popup.gamma_multiply(0.85));
            painter.rect_stroke(r, cr(14.0), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
            painter.text(r.center(), Align2::CENTER_CENTER, tr!("Lâchez pour ouvrir"), f(26.0), p.text);
        }
        self.draw_toast(&ctx);
        self.draw_reglages(&ctx);
        self.draw_palette(&ctx);
        self.draw_dialogues(&ctx);
        self.draw_renommer(&ctx);
        self.run_acts(&ctx, acts);
        if self.dessins == 0 {
            // liste du dossier et police d'affiche à l'image suivante
            ctx.request_repaint();
        }
        self.dessins += 1;
    }

    /// Fond tiré du contenu en A : l'image elle-même (très floue) sous une photo, une image de
    /// la vidéo autour de la vidéo. Préparé sur un fil ; rien si l'utilisateur a choisi un fond
    /// uni, ni en B (fond réglé de la table).
    fn fond_contenu(&mut self, ctx: &egui::Context) {
        let src: Option<(u64, Arc<image::RgbaImage>)> = if self.table || self.hab.fond_actif().source.est_uni() {
            None
        } else {
            self.tabs.get(self.active).and_then(|t| match &t.view {
                View::Image(v) => v.fond_img.clone().map(|i| (t.id, i)),
                View::Media(m) if t.kind == Kind::Video => m.fond_img.clone().map(|i| (t.id, i)),
                _ => None,
            })
        };
        // taille arrondie : un petit redimensionnement garde le même fond (le socle l'étire)
        let want = src.as_ref().map(|(id, i)| FondCle { tab: *id, img: Arc::as_ptr(i) as usize, w: self.px.0 / 96, h: self.px.1 / 96, sombre: self.hab.sombre() });
        if want == self.fond_cle {
            if self.fond_rx.as_ref().is_some_and(|j| Some(j.0) != want) {
                self.fond_rx = None;
            }
            return;
        }
        // redimensionnement en cours : on attend 150 ms de calme (le fond actuel est étiré)
        if self.px != self.px_vu.0 {
            self.px_vu = (self.px, Instant::now());
        }
        let calme = std::time::Duration::from_millis(150);
        if let (Some(a), Some(b)) = (self.fond_cle, want)
            && (a.tab, a.img, a.sombre) == (b.tab, b.img, b.sombre) && self.px_vu.1.elapsed() < calme {
                ctx.request_repaint_after(calme);
                return;
            }
        if let Some((k, rx, c)) = &self.fond_rx {
            if Some(*k) == want {
                if let Ok(cal) = rx.try_recv() {
                    self.hab.imposer_calques(ctx, Some(cal));
                    self.fond_cle = want;
                    self.fond_rx = None;
                }
                return;
            }
            c.cancel();
            self.fond_rx = None;
        }
        let (Some(k), Some((_, img))) = (want, src) else {
            // plus de contenu en fond : retour au fond réglé
            self.hab.imposer_calques(ctx, None);
            self.fond_cle = None;
            return;
        };
        let mut fond = self.hab.fond_actif();
        fond.flou = 0.9;
        fond.voile = fond.voile.max(0.3);
        let teintes = self.hab.teintes();
        let (w, h) = self.px;
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = socle::Cancel::new();
        let (c2, wake) = (cancel.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let cal = socle::theme::fond::preparer(&img, w.max(1), h.max(1), &fond, teintes);
            if !c2.is_cancelled() {
                let _ = tx.send(cal);
                wake();
            }
        });
        self.fond_rx = Some((k, rx, cancel));
    }

    fn run_acts(&mut self, ctx: &egui::Context, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::OpenDialog => {
                    let v = winx::open_dialog();
                    self.open_paths(ctx, v);
                }
                Act::Palette => self.palette.open(),
                Act::Fullscreen => self.want_fullscreen = Some(!self.fullscreen),
                Act::Table(on) => self.set_table(on),
                Act::ClosePreview => {
                    if self.fullscreen {
                        self.want_fullscreen = Some(false);
                    }
                    if self.preview.is_some() || self.preview_only {
                        self.close_preview();
                    } else {
                        self.close(self.active);
                    }
                }
                Act::Neighbour(d) => self.neighbour(ctx, d),
                Act::OpenPath(p) => self.open_neighbour(ctx, p),
                Act::ActivateTab(i) => self.activate(i),
                Act::CloseTab(i) => self.close(i),
                Act::Capture => self.capture(),
                Act::Extract => self.extraire(),
                Act::Convert => {
                    if let Some(tg) = self.target {
                        let same: Vec<usize> = self.same_kind();
                        let tabs = if self.batch && self.table && same.len() > 1 { same } else { vec![self.active] };
                        self.start_convert(tg, tabs);
                    }
                }
                Act::Edit(w) => self.edit_image(w),
                Act::Undo => self.undo_image(),
                Act::Save(replace) => self.save_current(replace),
                Act::LoadSubs => {
                    if let Some(p) = winx::open_dialog().into_iter().next()
                        && !self.attach_subs(&p) {
                            self.say(tr!("Ouvrez une vidéo"), true);
                        }
                }
                Act::CopyPath => self.copier_chemin(ctx),
                Act::Explorer(p) => crate::fichier::montrer(&p),
                Act::BasculerSubs => self.basculer_sous_titres(),
                Act::SousTitres(f) => self.choisir_sous_titres(Some(f)),
                Act::Piste(i) => self.choisir_piste(i),
                Act::Commande(id) => self.run_command(ctx, &id),
                Act::Zoom(k) => self.zoomer(k),
                Act::PagePdf(avant) => {
                    if let Some(View::Pdf(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                        v.tourner(avant);
                    }
                }
                Act::Comparer => self.comparer(),
                Act::ComparerZoom(k) => self.comparer_zoom(k),
                Act::ComparerVoisine(d) => self.comparer_voisine(d),
                Act::PageCbz(d) => {
                    if let Some(t) = self.tabs.get_mut(self.active)
                        && let View::Cbz(v) = &mut t.view {
                            v.aller(&t.path, v.page.saturating_add_signed(d), &self.wake);
                        }
                }
                Act::Target(t) => self.target = Some(t),
                Act::Extrait(e) => self.extrait = e,
                Act::Batch => self.batch = !self.batch,
                Act::DragOut => self.drag_out = Some(self.last_out.clone()),
                Act::Infos => self.ouvrir_infos(),
                Act::Dossier => self.dialogue_dossier(),
                Act::Revert => {
                    if let Some(View::Text(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                        v.text = v.saved.clone();
                        v.ed.md.touch();
                    }
                }
            }
        }
    }

    /// Ouvre un fichier du dossier à la place de l'onglet actif (comme PgSuiv).
    fn open_neighbour(&mut self, ctx: &egui::Context, p: PathBuf) {
        if self.tabs.get(self.active).is_some_and(|t| t.path == p) {
            return;
        }
        if self.tabs.get(self.active).is_some_and(|t| t.dirty()) {
            self.say(tr!("Enregistrez d'abord."), true);
            return;
        }
        if self.tabs.is_empty() {
            self.open_paths(ctx, vec![p]);
            return;
        }
        self.remplacer_onglet(ctx, p);
    }

    fn activate(&mut self, i: usize) {
        if i != self.active
            && let Some(pl) = self.tabs.get_mut(self.active).and_then(|t| t.player())
                && pl.has_video {
                    pl.pause();
                }
        self.active = i.min(self.tabs.len().saturating_sub(1));
        self.target = None;
    }

    pub(super) fn same_kind(&self) -> Vec<usize> {
        let Some(k) = self.tabs.get(self.active).map(|t| t.kind) else { return Vec::new() };
        self.tabs.iter().enumerate().filter(|(_, x)| x.kind == k).map(|(i, _)| i).collect()
    }

    /// « Extraire » : la plage choisie, au format choisi à côté du bouton.
    pub(super) fn extraire(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if t.range().is_none() {
            self.say(tr!("Choisissez un début et une fin (I, O)."), true);
            return;
        }
        let ok = extraits(t.kind, &kind::ext(&t.path)).iter().any(|e| e.0 == self.extrait);
        match if ok { self.extrait } else { Extrait::Copie } {
            Extrait::Copie => self.cut_media(false),
            Extrait::Precis => self.cut_media(true),
            Extrait::Vers(tg) => self.start_convert(tg, vec![self.active]),
        }
    }

    /// Taille d'un fichier voisin (mise en cache : la liste est redessinée pendant la lecture).
    pub(super) fn taille(&mut self, p: &Path) -> u64 {
        if let Some(t) = self.tailles.get(p) {
            return *t;
        }
        let t = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if self.tailles.len() > 4000 {
            self.tailles.clear();
        }
        self.tailles.insert(p.to_path_buf(), t);
        t
    }

    // -----------------------------------------------------------------------------------------
    // Haut de la fenêtre : mise à jour, travail en cours (par-dessus A et B)
    // -----------------------------------------------------------------------------------------

    fn draw_haut(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        let ec = ctx.content_rect();
        let haut = if self.tabs.is_empty() || self.table { 14.0 } else { 58.0 }; // sous la barre du haut
        if let Some(j) = self.jobs.first() {
            let fr = f32::from_bits(j.progress.load(Ordering::Relaxed));
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("progression")));
            let bar = Rect::from_min_size(ec.min, vec2(ec.width() * fr.clamp(0.02, 1.0), 3.0));
            painter.rect_filled(bar, CornerRadius::ZERO, p.accent);
            let mut lab = format!("{} {}", j.label, tr!("{p} %", p = format!("{:.0}", fr * 100.0)));
            if self.jobs.len() > 1 {
                lab += &format!("  +{}", self.jobs.len() - 1);
            }
            let r = painter.text(pos2(ec.center().x, ec.top() + haut), Align2::CENTER_TOP, lab, mono(12.0), p.text);
            self.occl.push(bar.union(r.expand(4.0)));
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        // Pastille « v1.2.3 » (une version existe) tant que les commandes sont affichées, jamais
        // sur une vidéo seule ; elle montre aussi l'avancement de l'installation.
        if self.chrome && self.maj.disponible().is_some() {
            let a = egui::Area::new(egui::Id::unique("maj-pastille")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, haut)).show(ctx, |ui| self.maj.pastille(ui, &p));
            self.occl.push(a.response.rect);
        }
        // Avancement ou erreur d'une installation, en bas de la fenêtre
        let a = egui::Area::new(egui::Id::unique("maj-bandeau")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -10.0 - self.marge_bas)).show(ctx, |ui| {
            ui.set_max_width((ec.width() - 40.0).clamp(320.0, 560.0));
            self.maj.bandeau(ui, &p);
        });
        if a.response.rect.height() > 1.0 {
            self.occl.push(a.response.rect);
        }
    }

    /// Messages éphémères du socle, dans une bulle en bas (fond toujours opaque).
    fn draw_toast(&mut self, ctx: &egui::Context) {
        if self.toasts.current().is_none() {
            return;
        }
        let p = self.pal;
        let toast = egui::Area::new(egui::Id::unique("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -14.0 - self.marge_bas)).order(egui::Order::Tooltip).show(ctx, |ui| {
            Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.border)).corner_radius(cr(10.0)).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| self.toasts.ui(ui, &p));
        });
        self.occl.push(toast.response.rect);
    }

    /// Réglages : Apparence du socle (thème, fond, verre, accent), puis le lecteur.
    fn draw_reglages(&mut self, ctx: &egui::Context) {
        if !self.reglages {
            return;
        }
        let p = self.pal;
        let mut openwith = false;
        let m = socle::ui::modal(ctx, "reglages", &p, 640.0, 40.0, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(tr!("Réglages")).font(fd(22.0)).color(p.text));
            });
            ui.add_space(10.0);
            let h = (ctx.content_rect().height() - 130.0).max(200.0);
            egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).auto_shrink([false, false]).show(ui, |ui| {
                Frame::new().inner_margin(Margin::symmetric(10, 0)).show(ui, |ui| {
                    self.maj.bloc(ui, &p);
                    ui.add_space(14.0);
                    self.hab.reglages(ui);
                    ui.add_space(14.0);
                    ui.label(RichText::new("Viewer").size(theme::taille::TITRE).strong());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(tr!(socle::i18n::txt::LANGUE));
                        socle::i18n::setting(ui, &mut self.s.langue);
                    });
                    ui.horizontal(|ui| {
                        if ui.button(tr!("Ajouter à « Ouvrir avec »")).on_hover_text(tr!("Clic droit sur un fichier › Ouvrir avec › Viewer")).clicked() {
                            openwith = true;
                        }
                    });
                    ui.add_space(14.0);
                    ui.label(RichText::new(tr!("Raccourcis")).size(theme::taille::TITRE).strong());
                    ui.add_space(4.0);
                    if self.touches.is_empty() {
                        self.touches = raccourcis_lecteur(&self.s);
                    }
                    if let Some(i) = socle::ui::raccourcis::editeur(ui, &p, egui::Id::unique("raccourcis"), "Viewer", &mut self.touches) {
                        let e = &self.touches[i];
                        if e.raccourci == e.defaut {
                            self.s.raccourcis.remove(&e.id);
                        } else {
                            self.s.raccourcis.insert(e.id.clone(), e.raccourci.map(|r| r.texte()).unwrap_or_default());
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Viewer v{} · socle v{} · github.com/{}", env!("CARGO_PKG_VERSION"), socle::VERSION, crate::update::REPO)).size(11.5).color(p.muted));
                });
            });
        });
        if let Some(r) = ctx.memory(|mem| mem.area_rect(egui::Id::unique("reglages"))) {
            self.occl.push(r);
        }
        if openwith {
            match winx::register_open_with() {
                Ok(n) => self.say(tr!("Ajouté à « Ouvrir avec » ({n} types)", n = n), false),
                Err(e) => self.say(e, true),
            }
        }
        if m.close {
            self.reglages = false;
        }
    }

    // -----------------------------------------------------------------------------------------
    // Accueil
    // -----------------------------------------------------------------------------------------

    fn draw_home(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.hab.verre_invisible() && self.hab.avec_image();
        let la = La::new(ui.max_rect());
        self.icones_haut(ui, &la, inv, acts, false);
        let recents: Vec<PathBuf> = self.s.recents.iter().map(PathBuf::from).filter(|p| p.exists()).take(((la.ec.height() - 330.0 * la.sy) / 38.0).clamp(3.0, 10.0) as usize).collect();
        let mut zone = texte(ui, pos2(la.x0, la.y(46.0)), Align2::LEFT_TOP, "Viewer", fb(13.0), p.muted);
        let titre = if recents.is_empty() { tr!("Ouvrir un fichier") } else { tr!("Récents") };
        let t = texte(ui, pos2(la.x0 - 3.0, la.y(62.0)), Align2::LEFT_TOP, titre, fd(66.0 * la.k), p.text);
        zone = zone.union(t);
        let mut y = t.bottom() + 30.0 * la.sy;
        let w = la.x1 - la.x0;
        for (i, path) in recents.iter().enumerate() {
            let k = kind::of(path);
            let row = Rect::from_min_size(pos2(la.x0 - 10.0, y), vec2(w + 20.0, 34.0));
            zone = zone.union(row);
            let r = ui.interact(row, egui::Id::unique(("recent", i)), Sense::click());
            if r.hovered() {
                ui.painter().hline(la.x0..=la.x1, row.bottom() - 2.0, Stroke::new(1.0, p.accent));
            }
            let cy = row.center().y;
            texte(ui, pos2(la.x0, cy), Align2::LEFT_CENTER, &format!("{:02}", i + 1), mono(12.0), if r.hovered() { p.accent } else { p.muted });
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let nr = texte_max(ui, pos2(la.x0 + 34.0, cy), Align2::LEFT_CENTER, &name, f(18.0), p.text, w * 0.5);
            let dir = path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            let pos = self.s.positions.get(&path.to_string_lossy().to_string()).map(|v| if k == Kind::Pdf { tr!("page {p}", p = *v as u32 + 1) } else { tr!("reprendre à {t}", t = mmss(*v)) });
            let right = pos.unwrap_or_else(|| kind::ext(path).to_uppercase());
            let rr = texte(ui, pos2(la.x1, cy), Align2::RIGHT_CENTER, &right, mono(12.0), p.muted);
            texte_max(ui, pos2(nr.right() + 18.0, cy + 1.0), Align2::LEFT_CENTER, &dir, f(12.5), p.muted, rr.left() - nr.right() - 36.0);
            if r.clicked() {
                acts.push(Act::OpenPath(path.clone()));
            }
            r.on_hover_text(path.to_string_lossy());
            y += 38.0;
        }
        if recents.is_empty() {
            zone = zone.union(texte(ui, pos2(la.x0, y), Align2::LEFT_TOP, tr!("PDF · Word · images · MP3 · WAV · MP4 · texte et code"), f(15.0), p.muted));
        }
        self.verre(ui, zone, 14.0);
        let rb = Rect::from_min_size(pos2(la.x1 - 128.0, la.y(742.0) - 36.0), vec2(128.0, 36.0));
        if btn(ui, "accueil-ouvrir", rb, Genre::Principal, false, inv, tr!("Ouvrir"), Some(Icon::Open), tr!("Ouvrir (Ctrl+O)"), &p).clicked() {
            acts.push(Act::OpenDialog);
        }
        let rd = Rect::from_min_size(pos2(rb.left() - 148.0, rb.top()), vec2(140.0, 36.0));
        self.verre(ui, rb.union(rd), 4.0);
        if btn(ui, "accueil-dossier", rd, Genre::Secondaire, false, inv, tr!("Un dossier"), Some(Icon::Folder), tr!("Convertir un dossier"), &p).clicked() {
            acts.push(Act::Dossier);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Éléments communs de A
    // -----------------------------------------------------------------------------------------

    /// Icônes en haut à droite (Table, Ouvrir, Commandes, Plein écran, Fermer l'aperçu).
    /// Renvoie leur zone.
    fn icones_haut(&self, ui: &Ui, la: &La, inv: bool, acts: &mut Vec<Act>, fichier: bool) -> Rect {
        let p = self.pal;
        let y = la.y(40.0);
        let mut bx = la.x1;
        let mut zone = Rect::NOTHING;
        let apercu = self.preview.is_some() || self.preview_only;
        let mut items: Vec<(&str, Icon, &str, Act)> = Vec::new();
        if apercu {
            items.push(("fermer", Icon::Close, tr!("Fermer (Échap)"), Act::ClosePreview));
        }
        items.push(("plein", if self.fullscreen { Icon::Unfullscreen } else { Icon::Fullscreen }, tr!("Plein écran (F)"), Act::Fullscreen));
        items.push(("cmd", Icon::Command, tr!("Commandes (Ctrl+K)"), Act::Palette));
        items.push(("ouvrir", Icon::Open, tr!("Ouvrir (Ctrl+O)"), Act::OpenDialog));
        if fichier {
            items.push(("table", Icon::Crop, tr!("Atelier (T)"), Act::Table(true)));
        }
        for (id, ic, info, act) in items {
            let r = Rect::from_min_size(pos2(bx - 32.0, y), vec2(32.0, 32.0));
            if btn(ui, id, r, Genre::Icone, false, inv, "", Some(ic), info, &p).clicked() {
                acts.push(act);
            }
            zone = zone.union(r);
            bx -= 38.0;
        }
        self.verre(ui, zone, 4.0);
        zone
    }

    /// Zone de verre sous un texte posé sur le fond : avec le fond « Windows » (net), le texte
    /// reste lisible quelle que soit la partie du bureau qui passe dessous.
    fn verre(&self, ui: &Ui, r: Rect, marge: f32) {
        if r.is_positive() {
            self.hab.marquer(ui.ctx(), r.expand(marge), 10.0);
        }
    }

    /// Panneau derrière un texte ou un éditeur : sur un fond d'image, une zone de verre que les
    /// curseurs de l'Apparence commandent (jusqu'à transparent) ; sur fond Uni, la couleur pleine.
    /// Rend la palette à donner à l'éditeur (ses barres et sa page ne repeignent pas le fond).
    pub(super) fn panneau_texte(hab: &socle::theme::Habillage, ui: &Ui, zone: Rect) -> (Palette, Color32) {
        let mut base = hab.palette_base();
        // accent du thème (choisi, reçu, ou tiré de l'image), pas celui d'origine de Viewer
        let t = hab.palette();
        (base.accent, base.on_accent, base.sel_bg) = (t.accent, t.on_accent, t.sel_bg);
        let (a, b) = (base.code, base.surface);
        let fond = if socle::theme::couleur::luminance(a) < socle::theme::couleur::luminance(b) { a } else { b };
        if hab.avec_image() {
            hab.marquer(ui.ctx(), zone, hab.arrondi() as f32);
            (base.code, base.surface) = (Color32::TRANSPARENT, Color32::TRANSPARENT);
            (base.soft, base.hover_bg, base.border) = (t.soft, t.hover_bg, t.border);
        } else {
            ui.painter().rect(zone, cr(hab.arrondi() as f32), base.code, Stroke::new(1.0, base.border), egui::StrokeKind::Inside);
        }
        (base, fond)
    }

    /// L1 : barre « chercher une phrase » (vidéo), au-dessus de la vidéo.
    pub(super) fn subs_find(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        let hist = &mut self.s.search_history;
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let View::Media(m) = &mut t.view else { return };
        if let Some(r) = subs_find_bar(ctx, m, &p, hist) {
            self.occl.push(r);
            let list = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("subs_find_field").with("liste"));
            if let Some(lr) = ctx.memory(|mem| mem.areas().is_visible(&list).then(|| mem.area_rect(list.id)).flatten()) {
                self.occl.push(lr);
            }
        }
    }
}

/// Couleur du papier d'une page PDF dans cette teinte de lecture.
pub(super) fn papier(teinte: u8) -> Color32 {
    let [r, g, b] = crate::pdf::TEINTES[teinte as usize % crate::pdf::TEINTES.len()].1;
    Color32::from_rgb(r, g, b)
}

/// Sommaire d'un PDF : titres en retrait selon leur niveau, celui de la page lue en accent.
pub(super) fn sommaire(ui: &mut Ui, r: Rect, v: &mut PdfV, p: &Palette) {
    let Some(s) = &v.som else {
        texte(ui, r.left_top() + vec2(0.0, 6.0), Align2::LEFT_TOP, tr!("Lecture…"), f(13.0), p.muted);
        return;
    };
    let fin = v.ligne(v.page).1;
    let ici = s.iter().rposition(|e| e.2 <= fin);
    let mut aller = None;
    ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("sommaire").auto_shrink([false, false]).show_rows(ui, 25.0, s.len(), |ui, lignes| {
            for i in lignes {
                let (niveau, titre, page) = &s[i];
                let (l, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 25.0), Sense::click());
                let y = l.center().y;
                let sel = ici == Some(i);
                if sel {
                    ui.painter().rect_filled(Rect::from_center_size(pos2(l.left() + 1.5, y), vec2(2.5, 16.0)), CornerRadius::ZERO, p.accent);
                }
                let n = texte(ui, pos2(l.right(), y), Align2::RIGHT_CENTER, &format!("{}", page + 1), mono(12.0), p.muted);
                let x = l.left() + 12.0 + 14.0 * (*niveau).min(4) as f32;
                let c = if sel || resp.hovered() || *niveau == 0 { p.text } else { p.muted };
                texte_max(ui, pos2(x, y), Align2::LEFT_CENTER, titre, if *niveau == 0 || sel { fb(13.5) } else { f(13.5) }, c, n.left() - x - 12.0);
                if resp.clicked() {
                    aller = Some(*page);
                }
            }
        });
    });
    if aller.is_some() {
        v.scroll_to = aller;
    }
}

/// Contenu d'une archive : icône, nom, dossier en gris, taille, date. Seules les lignes visibles
/// sont dessinées.
pub(super) fn liste_zip(ui: &mut Ui, r: Rect, z: &[crate::archive::Entree], p: &Palette) {
    if z.is_empty() {
        texte(ui, r.center(), Align2::CENTER_CENTER, tr!("Archive vide"), f(15.0), p.muted);
        return;
    }
    ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("zip").auto_shrink([false, false]).show_rows(ui, 28.0, z.len(), |ui, lignes| {
            for e in &z[lignes] {
                let (l, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 28.0), Sense::hover());
                let y = l.center().y;
                icone(ui, pos2(l.left() + 10.0, y), 16.0, Icon::for_extension(&kind::ext(Path::new(&e.nom))), p.muted);
                texte(ui, pos2(l.right(), y), Align2::RIGHT_CENTER, &e.date, mono(12.0), p.muted);
                let t = texte(ui, pos2(l.right() - 150.0, y), Align2::RIGHT_CENTER, &kind::human_size(e.taille), mono(12.0), p.text);
                let (dir, nom) = e.nom.rsplit_once('/').unwrap_or(("", &e.nom));
                let n = texte_max(ui, pos2(l.left() + 30.0, y), Align2::LEFT_CENTER, nom, f(14.0), p.text, t.left() - l.left() - 50.0);
                if !dir.is_empty() {
                    texte_max(ui, pos2(n.right() + 12.0, y), Align2::LEFT_CENTER, dir, f(12.5), p.muted, t.left() - n.right() - 32.0);
                }
            }
        });
    });
}

// ---------------------------------------------------------------------------------------------
// Pièces partagées par A et B
// ---------------------------------------------------------------------------------------------

/// Format du papier d'une page PDF (« A4 », sinon en mm) ; Windows.Data.Pdf donne la taille en
/// DIP (1/96 de pouce).
pub(super) fn format_papier(w: f32, h: f32) -> String {
    let (a, b) = ((w.min(h) / 96.0 * 25.4).round(), (w.max(h) / 96.0 * 25.4).round());
    match (a as u32, b as u32) {
        (209..=211, 296..=298) => "A4".into(),
        (147..=149, 209..=211) => "A5".into(),
        (296..=298, 419..=421) => "A3".into(),
        (215..=216, 279..=280) => "Letter".into(),
        _ => format!("{a:.0} × {b:.0} mm"),
    }
}

/// Lecture en boucle : la plage choisie, sinon tout le fichier.
pub(super) fn boucle(pl: &mut Player, sel: &(Option<f64>, Option<f64>), on: bool) {
    if !on || !(pl.playing() || pl.ended) {
        return;
    }
    if let Some(t) = reprise(pl.time(), pl.ended, *sel) {
        pl.seek(t);
        pl.play();
    }
}

/// Où reprendre la lecture en boucle (`None` : continuer). `finie` : la fin du fichier est atteinte,
/// parfois un peu avant la fin de la plage.
pub(super) fn reprise(t: f64, finie: bool, sel: (Option<f64>, Option<f64>)) -> Option<f64> {
    match sel {
        (Some(a), Some(b)) if b > a => (finie || (t >= b && t < b + 0.6)).then_some(a),
        _ => finie.then_some(0.0),
    }
}

/// Crochets de l'extrait : traits pleins, temps au-dessus, durée au milieu. Sans coupe, des
/// crochets discrets aux deux bouts (à rapprocher pour couper).
#[allow(clippy::too_many_arguments)]
pub(super) fn crochets(ui: &Ui, xi: f32, xo: f32, yh: f32, yb: f32, coupe: bool, a: f64, b: f64, acc: Color32, doux: Color32) {
    let c = if coupe { acc } else { doux.gamma_multiply(0.7) };
    for (xx, t, dx) in [(xi, a, 1.0), (xo, b, -1.0)] {
        ui.painter().vline(xx, yh..=yb, Stroke::new(1.5, c));
        ui.painter().hline(xx..=xx + 8.0 * dx, yh, Stroke::new(1.5, c));
        ui.painter().hline(xx..=xx + 8.0 * dx, yb, Stroke::new(1.5, c));
        if coupe {
            texte(ui, pos2(xx + 14.0 * dx, yh + 1.0), if dx > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, &hms(t), mono(13.0), acc);
        }
    }
    if coupe && xo - xi > 200.0 {
        texte(ui, pos2((xi + xo) / 2.0, yh + 1.0), Align2::CENTER_CENTER, &duree(b - a), fb(15.0), acc);
    }
}

/// Glisser sur l'onde ou la frise : près d'un crochet, le déplacer (la plage) ; ailleurs, se
/// déplacer dans le fichier (un clic près d'un repère y saute exactement).
#[allow(clippy::too_many_arguments)]
pub(super) fn glisser(ui: &Ui, id: &str, zone: Rect, x0: f32, x1: f32, pl: &mut Player, sel: &mut (Option<f64>, Option<f64>), crochets: (f32, f32), snaps: &[f64]) {
    let dur = pl.duration.max(0.001);
    let resp = ui.interact(zone, egui::Id::unique(("glisser", id)), Sense::click_and_drag());
    let t_of = |x: f32| (((x - x0) / (x1 - x0)).clamp(0.0, 1.0) as f64) * dur;
    let x_of = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
    let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
    let mode_id = egui::Id::unique(("glisser-mode", id));
    let pres = |x: f32, c: f32| (x - c).abs() < 10.0;
    if resp.drag_started() || resp.clicked() {
        let q = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or_default();
        let mode: u8 = if pres(q.x, crochets.0) && (!pres(q.x, crochets.1) || q.x < crochets.0) {
            1
        } else if pres(q.x, crochets.1) {
            2
        } else {
            0
        };
        ui.data_mut(|d| d.insert_temp(mode_id, mode));
    }
    let mode: u8 = ui.data(|d| d.get_temp(mode_id)).unwrap_or(0);
    if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let t = t_of(q.x);
        let min_len = (dur * 0.005).max(0.1);
        match mode {
            1 => {
                let t = t.min(b - min_len).max(0.0);
                *sel = (Some(t), Some(b));
                pl.seek(t);
            }
            2 => {
                let t = t.max(a + min_len).min(dur);
                *sel = (Some(a), Some(t));
                pl.seek(t);
            }
            _ => {
                let snap = snaps.iter().copied().filter(|m| (x_of(*m) - q.x).abs() < 6.0).min_by(|a, b| (x_of(*a) - q.x).abs().total_cmp(&(x_of(*b) - q.x).abs()));
                pl.seek(snap.filter(|_| resp.clicked()).unwrap_or(t));
            }
        }
    }
    // plage = fichier entier : pas de coupe
    if let (Some(a), Some(b)) = *sel
        && a <= 0.01 && b >= dur - 0.01 {
            *sel = (None, None);
        }
    if let Some(h) = resp.hover_pos() {
        if pres(h.x, crochets.0) || pres(h.x, crochets.1) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let t = match mode {
            1 if resp.dragged() => a,
            2 if resp.dragged() => b,
            _ => t_of(h.x),
        };
        resp.on_hover_text_at_pointer(hms(t));
    }
}

/// Vitesse (clic : plus vite, clic droit : moins vite, double-clic : 1×) et volume.
pub(super) fn vitesse_volume(ui: &Ui, mut x: f32, ym: f32, pl: &mut Player, inv: bool, p: &Palette) -> f32 {
    let label = format!("{}×", kind::dec(pl.rate.to_string()));
    let rv = Rect::from_min_size(pos2(x, ym - 16.0), vec2(56.0, 32.0));
    let r = btn(ui, "vitesse", rv, Genre::Secondaire, false, inv, &label, None, tr!("Vitesse · clic : +, clic droit : −"), p);
    const RATES: [f64; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
    let cur = RATES.iter().position(|v| (pl.rate - v).abs() < 1e-3).unwrap_or(3);
    if r.double_clicked() {
        pl.set_rate(1.0);
    } else if r.clicked() {
        pl.set_rate(RATES[(cur + 1) % RATES.len()]);
    } else if r.secondary_clicked() {
        pl.set_rate(RATES[(cur + RATES.len() - 1) % RATES.len()]);
    }
    x += 70.0;
    volume(ui, x, ym, pl, p)
}

/// Volume : icône (couper le son) et réglette. Renvoie la position après.
pub(super) fn volume(ui: &Ui, x: f32, ym: f32, pl: &mut Player, p: &Palette) -> f32 {
    let muted = pl.volume <= 0.001;
    let lvl = if muted { 0 } else { ((pl.volume * 3.0).ceil() as u8).clamp(1, 3) };
    let ri = Rect::from_center_size(pos2(x + 8.0, ym), vec2(26.0, 26.0));
    let ri_resp = ui.interact(ri, egui::Id::unique("muet"), Sense::click());
    icone(ui, ri.center(), 18.0, if muted { Icon::Mute } else { Icon::VolumeLevel(lvl) }, if ri_resp.hovered() { p.text } else { p.muted });
    if ri_resp.on_hover_text(tr!("Muet")).clicked() {
        pl.set_volume(if muted { pl.avant } else { 0.0 });
    }
    let vol = Rect::from_min_size(pos2(x + 26.0, ym - 1.0), vec2(80.0, 2.0));
    ui.painter().rect_filled(vol, CornerRadius::ZERO, p.muted.gamma_multiply(0.5));
    ui.painter().rect_filled(Rect::from_min_size(vol.min, vec2(80.0 * pl.volume.clamp(0.0, 1.0) as f32, 2.0)), CornerRadius::ZERO, p.text);
    let vr = ui.interact(vol.expand2(vec2(4.0, 8.0)), egui::Id::unique("volume"), Sense::click_and_drag());
    if let Some(q) = vr.interact_pointer_pos().filter(|_| vr.dragged() || vr.clicked()) {
        pl.set_volume((((q.x - vol.left()) / vol.width()).clamp(0.0, 1.0)) as f64);
    }
    vr.on_hover_text(tr!("Volume (↑ ↓)"));
    x + 110.0
}

/// Menu « Redimensionner ».
pub(super) fn menu_taille(resp: &Response, acts: &mut Vec<Act>) {
    Popup::menu(resp).show(|ui| {
        if ui.button(tr!("Réduire 50 %")).clicked() {
            acts.push(Act::Edit("Réduire 50 %"));
        }
        if ui.button(tr!("Max 1920 px")).clicked() {
            acts.push(Act::Edit("Limiter à 1920 px"));
        }
    });
}

/// La vidéo, ajustée dans `area` : rectangle d'affichage (la carte graphique ou la copie CPU
/// y dessine), sous-titres, clic = lecture / pause, double-clic = plein écran.
pub(super) fn video_dans(ui: &mut Ui, area: Rect, m: &mut MedV, p: &Palette, bas_sous_titres: Option<f32>, acts: &mut Vec<Act>) {
    m.vrect = None;
    if let Some(e) = &m.err {
        texte(ui, area.center(), Align2::CENTER_CENTER, &tr!("Lecture impossible : {e}", e = e), f(16.0), p.del);
        return;
    }
    let Some(pl) = m.p.as_mut() else { return };
    if pl.size.0 > 0 {
        let ppp = ui.ctx().pixels_per_point();
        let ns = vec2(pl.size.0 as f32, pl.size.1 as f32);
        let s = (area.width() / ns.x).min(area.height() / ns.y);
        let rect = Rect::from_center_size(area.center(), ns * s);
        let (w, h) = ((rect.width() * ppp).round() as u32, (rect.height() * ppp).round() as u32);
        let k = ((3840.0 * 2160.0) / (w.max(1) * h.max(1)) as f32).sqrt().min(1.0);
        m.want = (((w as f32 * k) as u32) & !1, ((h as f32 * k) as u32) & !1);
        m.vrect = Some(rect);
    }
    if m.frame.is_none() && !pl.hw_render {
        texte(ui, area.center(), Align2::CENTER_CENTER, tr!("Chargement…"), f(16.0), p.text);
    }
    m.sub_rect = None;
    if let (true, Some((_, cues))) = (m.subs_on, &m.subs)
        && let Some(txt) = crate::subs::at(cues, pl.time() - m.sub_offset) {
            let vr = m.vrect.unwrap_or(area);
            let size = (vr.height() * 0.05).clamp(15.0, 42.0);
            let mut job = LayoutJob::simple(txt.to_string(), fb(size), Color32::WHITE, vr.width() * 0.8);
            job.halign = Align::Center;
            let g = ui.painter().layout_job(job);
            let gs = g.size();
            let bas = (vr.bottom() - vr.height() * 0.07).min(bas_sous_titres.unwrap_or(f32::MAX));
            let bx = Rect::from_center_size(pos2(vr.center().x, bas - gs.y / 2.0), gs + vec2(28.0, 14.0));
            ui.painter().rect_filled(bx, cr(8.0), if pl.hw_render { Color32::from_rgb(18, 18, 18) } else { Color32::from_black_alpha(185) });
            ui.painter().galley(pos2(bx.center().x, bx.top() + 7.0), g, Color32::WHITE);
            m.sub_rect = Some(bx);
        }
    let r = ui.interact(m.vrect.unwrap_or(area), egui::Id::unique("video_area"), Sense::click());
    if r.double_clicked() {
        pl.toggle(); // le premier clic vient de changer lecture ou pause : on y revient
        acts.push(Act::Fullscreen);
    } else if r.clicked() {
        pl.toggle();
    }
}

/// Texture de l'image (refaite après une modification) ; `None` tant que rien n'est décodé.
pub(super) fn texture_image(ui: &Ui, v: &mut ImgV) -> Option<egui::TextureId> {
    if v.orig.0 == 0 {
        return None;
    }
    if v.dirty || v.tex.is_none() {
        let ci = match &v.disp {
            Some(ci) => ci.clone(),
            None => display_copy(&v.img),
        };
        v.tex = Some(ui.ctx().load_texture("image", ci, TextureOptions::LINEAR));
        v.dirty = false;
    }
    v.tex.as_ref().map(|t| t.id())
}

/// Image dans `area` : ajustée (ou zoomée et déplaçable), damier sous la transparence. En
/// rognage (B), cadre à poignées : angles = redimensionner, dedans = déplacer, dehors = tracer
/// un nouveau cadre ; proportion imposée par `ratio` (largeur / hauteur). Renvoie (échelle en
/// pixels réels, rectangle de l'image).
pub(super) fn image_canvas(ui: &mut Ui, area: Rect, v: &mut ImgV, p: &Palette, ratio: Option<f32>, damier: bool) -> Option<(f32, Rect)> {
    let animated = v.anim.len() > 1;
    if animated && v.anim_tex.is_empty() {
        v.anim_tex = v.anim.iter().enumerate().map(|(i, (ci, _))| ui.ctx().load_texture(format!("gif{i}"), ci.clone(), TextureOptions::LINEAR)).collect();
    }
    if v.orig.0 == 0 {
        texte(ui, area.center(), Align2::CENTER_CENTER, tr!("Chargement…"), f(15.0), p.muted);
        return None;
    }
    let fixe = texture_image(ui, v)?;
    let tex_id = if animated {
        let total: f32 = v.anim.iter().map(|a| a.1).sum();
        let mut t = v.anim_t0.elapsed().as_secs_f32() % total.max(0.01);
        let mut idx = 0;
        for (i, (_, d)) in v.anim.iter().enumerate() {
            if t < *d {
                idx = i;
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32((d - t).max(0.01)));
                break;
            }
            t -= d;
        }
        v.anim_tex[idx].id()
    } else {
        fixe
    };
    let (iw, ih) = (v.dims().0 as f32, v.dims().1 as f32);
    let ppp = ui.ctx().pixels_per_point();
    let fit = (area.width() / iw).min(area.height() / ih).min(2.0 / ppp).max(0.01);
    let scroll = ui.input(|i| if i.modifiers.ctrl { i.smooth_scroll_delta.y } else { 0.0 });
    if scroll != 0.0 && ui.rect_contains_pointer(area) {
        v.zoom = Some((v.zoom.unwrap_or(fit) * (1.0 + scroll * 0.002)).clamp(0.02, 16.0));
    }
    let scale = v.zoom.unwrap_or(fit);
    v.echelle = scale;
    let size = vec2(iw * scale, ih * scale);
    let mut out = None;
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::both().id_salt("image").auto_shrink([false, false]).show(ui, |ui| {
            let canvas = vec2(size.x.max(area.width()), size.y.max(area.height()));
            let (rect, resp) = ui.allocate_exact_size(canvas, Sense::click_and_drag());
            let img_rect = Rect::from_center_size(rect.center(), size);
            let painter = ui.painter_at(rect);
            if damier {
                let cell = 12.0;
                let (c1, c2) = if p.dark { (Color32::from_gray(52), Color32::from_gray(62)) } else { (Color32::from_gray(238), Color32::from_gray(226)) };
                painter.rect_filled(img_rect, CornerRadius::ZERO, c1);
                let vis = img_rect.intersect(ui.clip_rect());
                let (x0, y0) = (((vis.left() - img_rect.left()) / cell).floor() as i32, ((vis.top() - img_rect.top()) / cell).floor() as i32);
                let (x1, y1) = (((vis.right() - img_rect.left()) / cell).ceil() as i32, ((vis.bottom() - img_rect.top()) / cell).ceil() as i32);
                if (x1 - x0) * (y1 - y0) < 20000 {
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            if (xx + yy) % 2 == 0 {
                                let r = Rect::from_min_size(img_rect.min + vec2(xx as f32 * cell, yy as f32 * cell), Vec2::splat(cell)).intersect(img_rect);
                                painter.rect_filled(r, CornerRadius::ZERO, c2);
                            }
                        }
                    }
                }
            }
            painter.image(tex_id, img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            if !animated {
                if v.geste.0 != img_rect {
                    v.geste = (img_rect, Instant::now());
                }
                let mut net = v.net.take();
                super::comparer::dessiner_net(ui, &painter, v, &mut net, v.geste.1, img_rect, img_rect.intersect(ui.clip_rect()));
                v.net = net;
            }
            out = Some((scale * ppp, img_rect.intersect(area)));
            if v.crop {
                rognage(ui, &painter, &resp, img_rect, scale, v, ratio);
            } else {
                if resp.double_clicked() {
                    v.zoom = if v.zoom.is_some() { None } else { Some(1.0 / ppp) };
                }
                if resp.dragged() {
                    ui.scroll_with_delta(resp.drag_delta());
                }
            }
        });
    });
    out
}

/// Cadre de rognage (coordonnées de l'image), poignées d'angle, tiers.
fn rognage(ui: &Ui, painter: &egui::Painter, resp: &Response, img_rect: Rect, scale: f32, v: &mut ImgV, ratio: Option<f32>) {
    let (iw, ih) = (v.dims().0 as f32, v.dims().1 as f32);
    let to_img = |q: Pos2| pos2(((q.x - img_rect.left()) / scale).clamp(0.0, iw), ((q.y - img_rect.top()) / scale).clamp(0.0, ih));
    let to_scr = |q: Pos2| pos2(img_rect.left() + q.x * scale, img_rect.top() + q.y * scale);
    // proportion dans le sens de l'image (3:2 devient 2:3 sur une photo en hauteur)
    let ratio = ratio.map(|r| if ih > iw && r > 1.0 { 1.0 / r } else { r });
    // cadre de départ : le plus grand à la proportion voulue, centré
    if v.crop_rect.is_none() {
        let (w, h) = match ratio {
            Some(r) => {
                if iw / ih > r { (ih * r, ih) } else { (iw, iw / r) }
            }
            None => (iw, ih),
        };
        v.crop_rect = Some((pos2((iw - w) / 2.0, (ih - h) / 2.0), pos2((iw + w) / 2.0, (ih + h) / 2.0)));
    }
    let id = egui::Id::unique("rognage-mode");
    let Some((a, b)) = v.crop_rect else { return };
    let r = Rect::from_two_pos(a, b);
    let sr = Rect::from_two_pos(to_scr(r.min), to_scr(r.max));
    // 0 rien, 1..=4 angles (nw, ne, sw, se), 5 déplacer, 6 nouveau cadre
    if resp.drag_started() {
        let q = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or_default();
        let coins = [sr.left_top(), sr.right_top(), sr.left_bottom(), sr.right_bottom()];
        let mode: u8 = match coins.iter().position(|c| c.distance(q) < 16.0) {
            Some(i) => i as u8 + 1,
            None if sr.contains(q) => 5,
            None => 6,
        };
        ui.data_mut(|d| d.insert_temp(id, (mode, to_img(q), r)));
    }
    if resp.dragged()
        && let (Some((mode, q0, r0)), Some(q)) = (ui.data(|d| d.get_temp::<(u8, Pos2, Rect)>(id)), resp.interact_pointer_pos()) {
            let q = to_img(q);
            let contraint = |fixe: Pos2, mobile: Pos2| -> Pos2 {
                let Some(r) = ratio else { return mobile };
                let (dx, dy) = (mobile.x - fixe.x, mobile.y - fixe.y);
                let w = dx.abs().max(dy.abs() * r);
                let (w, h) = (w, w / r);
                // reste dans l'image
                let (mx, my) = (if dx >= 0.0 { iw - fixe.x } else { fixe.x }, if dy >= 0.0 { ih - fixe.y } else { fixe.y });
                let k = (mx / w).min(my / h).min(1.0);
                pos2(fixe.x + w * k * dx.signum(), fixe.y + h * k * dy.signum())
            };
            let nouveau = match mode {
                1..=4 => {
                    let fixe = [r0.right_bottom(), r0.left_bottom(), r0.right_top(), r0.left_top()][mode as usize - 1];
                    Some((fixe, contraint(fixe, q)))
                }
                5 => {
                    let d = q - q0;
                    let d = vec2(d.x.clamp(-r0.left(), iw - r0.right()), d.y.clamp(-r0.top(), ih - r0.bottom()));
                    Some((r0.min + d, r0.max + d))
                }
                6 => Some((q0, contraint(q0, q))),
                _ => None,
            };
            if let Some((a, b)) = nouveau {
                v.crop_rect = Some((a, b));
            }
        }
    let Some((a, b)) = v.crop_rect else { return };
    let r = Rect::from_two_pos(to_scr(a), to_scr(b));
    let nuit = Color32::from_black_alpha(150);
    for z in [
        Rect::from_min_max(img_rect.min, pos2(img_rect.right(), r.top())),
        Rect::from_min_max(pos2(img_rect.left(), r.bottom()), img_rect.max),
        Rect::from_min_max(pos2(img_rect.left(), r.top()), pos2(r.left(), r.bottom())),
        Rect::from_min_max(pos2(r.right(), r.top()), pos2(img_rect.right(), r.bottom())),
    ] {
        painter.rect_filled(z, CornerRadius::ZERO, nuit);
    }
    let blanc = Color32::WHITE;
    painter.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, blanc.gamma_multiply(0.9)), egui::StrokeKind::Inside);
    for k in 1..3 {
        let fx = r.left() + r.width() * k as f32 / 3.0;
        let fy = r.top() + r.height() * k as f32 / 3.0;
        painter.vline(fx, r.y_range(), Stroke::new(1.0, blanc.gamma_multiply(0.3)));
        painter.hline(r.x_range(), fy, Stroke::new(1.0, blanc.gamma_multiply(0.3)));
    }
    let l = 20.0_f32.min(r.width() / 3.0).min(r.height() / 3.0);
    for (c, dx, dy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
        let s = Stroke::new(3.0, blanc);
        painter.line_segment([c, c + vec2(l * dx, 0.0)], s);
        painter.line_segment([c, c + vec2(0.0, l * dy)], s);
    }
    if let Some(h) = resp.hover_pos() {
        let coin = [r.left_top(), r.right_bottom()].iter().any(|c| c.distance(h) < 16.0);
        let coin2 = [r.right_top(), r.left_bottom()].iter().any(|c| c.distance(h) < 16.0);
        ui.ctx().set_cursor_icon(if coin { egui::CursorIcon::ResizeNwSe } else if coin2 { egui::CursorIcon::ResizeNeSw } else if r.contains(h) { egui::CursorIcon::Move } else { egui::CursorIcon::Crosshair });
    }
}

/// Recherche dans le PDF (Ctrl+F) : champ avec autocomplétion, « 3 / 7 » (page trouvée / pages
/// trouvées) ; Entrée = page suivante avec le mot. Renvoie les pages trouvées.
pub(super) fn pdf_find(ui: &mut Ui, r: Rect, v: &mut PdfV, p: &Palette, hist: &mut socle::autocomplete::History, inv: bool) -> Vec<u32> {
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F)) {
        v.find_open = true;
        v.focus_find = true;
    }
    let hits: Vec<(u32, usize)> = match &v.texts {
        Some(t) if !v.find.trim().is_empty() => {
            let n = v.find.to_lowercase();
            t.iter().enumerate().filter_map(|(i, s)| {
                let c = s.to_lowercase().matches(n.as_str()).count();
                (c > 0).then_some((i as u32, c))
            }).collect()
        }
        _ => Vec::new(),
    };
    if v.find_hit >= hits.len() {
        v.find_hit = 0;
    }
    let mut go = 0i32;
    let fw = (r.width() - 70.0).clamp(120.0, 300.0);
    ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| {
        if let Some(t) = v.texts.as_ref().filter(|_| !v.sac.is_built()) {
            v.sac.index(&t.join("\n"), hist);
        }
        let ar = v.sac.field(ui, p, egui::Id::unique("pdf_find"), &mut v.find, tr!("Rechercher"), fw, hist);
        let rr = ar.response.clone();
        if v.focus_find {
            rr.request_focus();
            v.focus_find = false;
        }
        if rr.has_focus() || !v.find.is_empty() {
            v.find_open = true;
        }
        if rr.changed() || ar.completed {
            v.find_hit = 0;
            go = 2;
        }
        if ar.submitted.is_some() {
            go = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
            v.focus_find = true;
        }
        let status = match (&v.texts, hits.is_empty()) {
            (None, _) if v.find_open && !v.find.is_empty() => tr!("lecture…").to_string(),
            (Some(t), _) if !v.find.is_empty() && t.iter().all(|s| s.trim().is_empty()) => tr!("pas de texte (scan)").into(),
            (_, true) if !v.find.trim().is_empty() => tr!("aucun résultat").into(),
            (_, true) => String::new(),
            (_, false) => format!("{} / {}", v.find_hit + 1, hits.len()),
        };
        ui.add_space(6.0);
        let l = ui.label(RichText::new(status).font(mono(13.0)).color(if hits.is_empty() { p.muted } else { p.accent }));
        // extrait autour de l'occurrence, en infobulle
        if let (Some(t), Some((pg, _))) = (&v.texts, hits.get(v.find_hit)) {
            let s = &t[*pg as usize];
            if let Some(b) = s.to_lowercase().find(&v.find.to_lowercase()) {
                let start = s.char_indices().map(|(i, _)| i).filter(|i| *i <= b).rev().nth(60).unwrap_or(0);
                let end = s.char_indices().map(|(i, _)| i).find(|i| *i >= b + v.find.len() + 80).unwrap_or(s.len());
                let snippet = s.get(start..end).unwrap_or("").replace('\n', " ");
                l.on_hover_text(format!("{} — … {snippet} …", tr!("page {p}", p = pg + 1)));
            }
        }
        let _ = inv;
    });
    if !hits.is_empty() && go != 0 {
        if go != 2 {
            v.find_hit = (v.find_hit as i64 + go as i64).rem_euclid(hits.len() as i64) as usize;
        }
        v.scroll_to = Some(hits[v.find_hit].0);
    }
    hits.into_iter().map(|h| h.0).collect()
}

/// Pages du PDF en continu dans `area` (zoom : Ctrl + molette, + / −). `pleine` : la page
/// remplit la hauteur (A), sinon la largeur (B).
pub(super) fn pdf_pages(ui: &mut Ui, area: Rect, v: &mut PdfV, p: &Palette, pleine: bool) {
    if let Some(e) = &v.err
        && v.pages == 0 {
            texte(ui, area.center(), Align2::CENTER_CENTER, e, f(15.0), p.del);
            return;
        }
    if v.pages == 0 {
        texte(ui, area.center(), Align2::CENTER_CENTER, tr!("Ouverture…"), f(15.0), p.muted);
        return;
    }
    let scroll = ui.input(|i| if i.modifiers.ctrl { i.smooth_scroll_delta.y } else { 0.0 });
    if scroll != 0.0 && ui.rect_contains_pointer(area) {
        v.zoom = (v.zoom * (1.0 + scroll * 0.002)).clamp(0.3, 4.0);
    }
    let ppp = ui.ctx().pixels_per_point();
    let (pw0, ph0) = v.sizes.first().copied().unwrap_or((595.0, 842.0));
    const ENTRE: f32 = 10.0;
    let large = if v.double { (area.width() - ENTRE) / 2.0 } else { area.width() };
    let base = if pleine { (area.height() * pw0 / ph0).min(large) } else { (large - 24.0).min(900.0) };
    let w = base * v.zoom;
    let mut first_visible = None;
    let scroll_to = v.scroll_to.take();
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::both().id_salt("pdf").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                let hauteur = |i: u32| v.sizes.get(i as usize).map_or(w * 1.294, |(pw, ph)| w * ph / pw);
                let mut ligne = Rect::NOTHING;
                for i in 0..v.pages {
                    let (a, b) = v.ligne(i);
                    if i == a {
                        let n = (b - a + 1) as f32;
                        (ligne, _) = ui.allocate_exact_size(vec2(w * n + ENTRE * (n - 1.0), hauteur(a).max(hauteur(b))), Sense::hover());
                        if scroll_to.is_some_and(|s| (a..=b).contains(&s)) {
                            ui.scroll_to_rect(ligne, Some(Align::TOP));
                        }
                    }
                    let rect = Rect::from_min_size(ligne.min + vec2((i - a) as f32 * (w + ENTRE), 0.0), vec2(w, hauteur(i)));
                    if ui.is_rect_visible(rect) {
                        if first_visible.is_none() && rect.bottom() > area.top() + area.height() * 0.4 {
                            first_visible = Some(i);
                        }
                        ui.painter().rect_filled(rect, cr(2.0), papier(v.teinte));
                        let want = (((w * ppp) / 256.0).ceil() as u32 * 256).clamp(256, 4096);
                        match v.tex.get(&i) {
                            Some((tw, tex)) => {
                                ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                if *tw < want && !v.pending.contains(&(i, want)) {
                                    v.pending.insert((i, want));
                                    let _ = v.w.req.send((i, want));
                                }
                            }
                            None => {
                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, tr!("page {p}", p = i + 1), f(14.0), Color32::GRAY);
                                if !v.pending.contains(&(i, want)) {
                                    v.pending.insert((i, want));
                                    let _ = v.w.req.send((i, want));
                                }
                            }
                        }
                    }
                    if i == b {
                        ui.add_space(16.0);
                    }
                }
            });
        });
    });
    if let Some(i) = first_visible {
        v.page = i;
    }
}

/// Document Word dans `area` : une page blanche qui défile (titres, gras, listes, tableaux,
/// images).
pub(super) fn docx_page(ui: &mut Ui, area: Rect, blocks: &[Block], p: &Palette) {
    let paper = Color32::from_rgb(0xFB, 0xFA, 0xF7);
    let ink = Color32::from_rgb(0x1B, 0x24, 0x33);
    let _ = p;
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::vertical().id_salt("docx").auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                let w = (ui.available_width() - 16.0).clamp(300.0, 780.0);
                let m = if w < 520.0 { 24 } else { 56 };
                Frame::new().fill(paper).corner_radius(cr(2.0)).inner_margin(Margin::symmetric(m, 48)).show(ui, |ui| {
                    // la page est toujours claire : les bandes des tableaux aussi, même en thème sombre
                    ui.visuals_mut().faint_bg_color = Color32::from_rgb(0xEF, 0xEC, 0xE4);
                    ui.set_width(w - 2.0 * m as f32);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        for b in blocks {
                            match b {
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
                                    for r in runs {
                                        let fam = if r.bold || *level > 0 { theme::bold() } else { FontFamily::Proportional };
                                        let mut tf = TextFormat::simple(FontId::new(size, fam), ink);
                                        tf.italics = r.italic;
                                        job.append(&r.text, 0.0, tf);
                                    }
                                    if runs.is_empty() {
                                        ui.add_space(8.0);
                                    } else {
                                        if *level > 0 {
                                            ui.add_space(10.0);
                                        }
                                        ui.label(job);
                                        ui.add_space(6.0);
                                    }
                                }
                                Block::Image(bytes) => {
                                    let key = egui::Id::unique(("docx_img", std::sync::Arc::as_ptr(bytes) as usize));
                                    let tex: Option<Option<TextureHandle>> = ui.ctx().data(|d| d.get_temp(key));
                                    let tex = match tex {
                                        Some(t) => t,
                                        None => {
                                            let t = image::load_from_memory(bytes).ok().map(|i| {
                                                let i = i.to_rgba8();
                                                let ci = ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
                                                ui.ctx().load_texture("docx_img", ci, TextureOptions::LINEAR)
                                            });
                                            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
                                            t
                                        }
                                    };
                                    match tex {
                                        Some(t) => {
                                            let s = t.size_vec2();
                                            let w = s.x.min(ui.available_width());
                                            let (r, _) = ui.allocate_exact_size(vec2(w, s.y * w / s.x), Sense::hover());
                                            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                            ui.add_space(8.0);
                                        }
                                        None => {
                                            ui.label(RichText::new(tr!("[image non lisible]")).italics().color(Color32::GRAY));
                                        }
                                    }
                                }
                                Block::Table(rows) => {
                                    ui.add_space(6.0);
                                    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
                                    egui::Grid::new(ui.next_auto_id()).striped(true).num_columns(cols).spacing(vec2(14.0, 6.0)).show(ui, |ui| {
                                        for (i, row) in rows.iter().enumerate() {
                                            for c in row {
                                                let t = RichText::new(c).color(ink).size(13.5);
                                                ui.label(if i == 0 { t.strong() } else { t });
                                            }
                                            ui.end_row();
                                        }
                                    });
                                    ui.add_space(10.0);
                                }
                            }
                        }
                    });
                });
                ui.add_space(16.0);
            });
        });
    });
}

/// L1 : barre « chercher une phrase » posée en haut de la vidéo. Entrée = réplique suivante,
/// Maj+Entrée = précédente, Échap ferme. Renvoie sa zone (à découper de la vidéo).
fn subs_find_bar(ctx: &egui::Context, m: &mut MedV, p: &Palette, hist: &mut socle::autocomplete::History) -> Option<Rect> {
    let cues = &m.subs.as_ref()?.1;
    if !m.sac.is_built() {
        m.sac.index(&crate::subs::all_text(cues), hist);
    }
    if m.sfind_last != m.sfind {
        m.sfind_hits = crate::subs::find(cues, &m.sfind);
        m.sfind_last = m.sfind.clone();
    }
    let top = m.vrect.map(|r| r.top()).unwrap_or(60.0).max(8.0) + 12.0;
    let mut go = 0i32;
    let mut close = false;
    let area = egui::Area::new(egui::Id::unique("subs_find")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, top)).show(ctx, |ui| {
        Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.border)).corner_radius(cr(10.0)).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let ar = m.sac.field(ui, p, egui::Id::unique("subs_find_field"), &mut m.sfind, tr!("Rechercher"), 280.0, hist);
                if m.sfind_focus {
                    ar.response.request_focus();
                    m.sfind_focus = false;
                }
                if ar.submitted.is_some() {
                    go = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
                    m.sfind_focus = true;
                }
                if ar.response.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
                let n = m.sfind_hits.len();
                let label = if m.sfind.trim().is_empty() { String::new() } else if n == 0 { tr!("aucun résultat").into() } else { tr!("{n} réplique|{n} répliques", n = n) };
                ui.label(RichText::new(label).size(12.0).color(if n == 0 && !m.sfind.trim().is_empty() { p.del } else { p.muted }));
                let lk = icons::Look { fg: p.text, bg: Color32::TRANSPARENT, hover: p.hover_bg, round: false };
                if icons::button(ui, Icon::StepBack, 28.0, lk, tr!("Précédent (Maj+Entrée)")).clicked() {
                    go = -1;
                }
                if icons::button(ui, Icon::StepFwd, 28.0, lk, tr!("Suivant (Entrée)")).clicked() {
                    go = 1;
                }
                if icons::button(ui, Icon::Close, 28.0, lk, tr!("Fermer (Échap)")).clicked() {
                    close = true;
                }
            });
        });
    });
    if go != 0
        && let Some(pl) = m.p.as_mut() {
            let now = pl.time() - m.sub_offset;
            let hits = &m.sfind_hits;
            let to = if go > 0 { hits.iter().find(|&&t| t > now + 0.3).or(hits.first()) } else { hits.iter().rev().find(|&&t| t < now - 0.8).or(hits.last()) };
            if let Some(&t) = to {
                pl.seek((t + m.sub_offset - 0.2).max(0.0));
            }
        }
    if close {
        m.sfind_open = false;
    }
    Some(area.response.rect)
}

/// Repère sur une frise : instant, couleur, infobulle (points forts, résultats de recherche).
pub(super) type Mark = (f64, Color32, String);
