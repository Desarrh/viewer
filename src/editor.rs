//! Éditeur de texte / code : recherche et remplacement, aller à la ligne,
//! numéros de ligne alignés sur les lignes affichées, aperçu Markdown.

use socle::tr;
use crate::icons::{self, Icon, Look};
use crate::theme::Palette;
use egui::text::{CCursor, CCursorRange, Galley, LayoutJob};
use egui::{Align, Color32, CornerRadius, FontId, Frame, Key, Margin, Modifiers, Rect, RichText, Stroke, Ui, pos2, vec2};

use socle::autocomplete::{Autocomplete, History};
use std::sync::{Arc, mpsc::Receiver};

/// Autocomplétion d'un champ de recherche (socle) : les mots du document, indexés dans un fil
/// à l'ouverture de la recherche, plus les recherches récentes (communes à tous les fichiers).
#[derive(Default)]
pub struct SearchAc {
    ac: Autocomplete,
    field: socle::ui::AutoField,
    rx: Option<Receiver<Vec<String>>>,
    built: bool,
}

impl SearchAc {
    /// Indexe (une fois) les mots de `text` dans un fil ; l'interface ne l'attend jamais.
    pub fn index(&mut self, text: &str, hist: &History) {
        if self.built {
            return;
        }
        self.built = true;
        self.ac.history = hist.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let t = text.to_owned();
        std::thread::spawn(move || {
            let _ = tx.send(words(&t));
        });
        self.rx = Some(rx);
    }

    pub fn is_built(&self) -> bool {
        self.built
    }

    /// À refaire la prochaine fois (le document a pu changer).
    pub fn reset(&mut self) {
        self.built = false;
    }

    /// Champ de recherche avec suggestions. Une recherche validée (Entrée) entre dans l'historique.
    #[allow(clippy::too_many_arguments)]
    pub fn field(&mut self, ui: &mut Ui, p: &Palette, id: egui::Id, text: &mut String, hint: &str, width: f32, hist: &mut History) -> socle::ui::AutoResponse {
        if let Some(rx) = &self.rx
            && let Ok(w) = rx.try_recv() {
                self.ac.set_candidates(w);
                self.rx = None;
            }
        let r = socle::ui::autocomplete_field(ui, p, id, &mut self.field, &self.ac, text, hint, width);
        if let Some(s) = r.submitted.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            hist.record(s);
            self.ac.history.record(s);
        }
        r
    }
}

/// Mots distincts d'un texte (3 lettres ou plus), les plus fréquents d'abord, au plus 20 000.
pub fn words(text: &str) -> Vec<String> {
    let mut count: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' || c == '\'')) {
        let w = w.trim_matches(|c: char| c == '-' || c == '\'');
        if w.chars().count() >= 3 && w.len() <= 48 {
            *count.entry(w).or_default() += 1;
        }
    }
    let mut v: Vec<(&str, u32)> = count.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    v.into_iter().take(20_000).map(|(w, _)| w.to_string()).collect()
}

#[derive(Default)]
pub struct EditState {
    pub find_open: bool,
    pub replace_open: bool,
    pub find: String,
    pub repl: String,
    pub case: bool,
    pub hit: usize,
    pub goto_open: bool,
    pub goto: String,
    /// Markdown : vrai = vue Lecture (mise en forme), faux = Édition
    pub preview: bool,
    pub md: crate::md::MdView,
    /// Le fichier a changé sur le disque depuis son ouverture ; `reload` : l'utilisateur veut le relire
    pub disk_changed: bool,
    pub reload: bool,
    /// Couleur (opaque) du panneau sous le texte : la coloration s'y règle (thème clair)
    pub fond: Color32,
    focus_find: bool,
    focus_goto: bool,
    /// Après « aller à la ligne » : rendre le focus à l'éditeur (pas après une recherche)
    focus_editor: bool,
    /// Sélection à appliquer (plage en caractères) et à faire défiler jusqu'à elle.
    jump: Option<(usize, usize)>,
    /// Autocomplétion du champ « Rechercher »
    sac: SearchAc,
    /// Mise en page et résultats de la recherche, gardés tant que le texte ne change pas
    mise: Option<Mise>,
    trouves: Option<Trouves>,
}

/// Texte mis en page. Sans elle, un fichier de plusieurs Mo est recopié et relu à chaque image.
struct Mise {
    cle: (f32, f32, bool, Color32, Color32),
    /// Petite mise en page du cache d'egui : refaite, elle dit que les dessins des lettres ont bougé
    temoin: Arc<Galley>,
    galley: Arc<Galley>,
    lignes: usize,
}

/// Résultats de `find` dans le texte de `de`.
struct Trouves {
    de: Arc<Galley>,
    find: String,
    case: bool,
    hits: Arc<Vec<(usize, usize)>>,
}

impl EditState {
    /// Ouvre la recherche (comme Ctrl+F).
    pub fn open_find(&mut self) {
        if !self.find_open {
            self.sac.reset();
        }
        self.find_open = true;
        self.focus_find = true;
    }
}

/// Contraste visé pour le texte coloré sur son panneau (le minimum est 4,5 ; la marge couvre le
/// réglage par défaut sur un fond chargé).
const CONTRASTE_CIBLE: f32 = 5.5;

/// Assombrit `c` (teinte gardée) jusqu'à un contraste d'au moins `CONTRASTE_CIBLE` sur `fond`.
pub fn assombrir(c: Color32, fond: Color32) -> Color32 {
    use socle::theme::couleur::contraste;
    let mut k = 1.0f32;
    let mut o = c;
    while contraste(o, fond) < CONTRASTE_CIBLE && k > 0.0 {
        k = (k - 0.02).max(0.0);
        o = Color32::from_rgb((c.r() as f32 * k) as u8, (c.g() as f32 * k) as u8, (c.b() as f32 * k) as u8);
    }
    o
}

/// Au plus autant d'occurrences listées (« Tout remplacer » les prend toutes).
const MAX_TROUVES: usize = 20_000;

/// Occurrences de `needle` dans `hay`, en indices de caractères (au plus `MAX_TROUVES`).
pub fn find_all(hay: &str, needle: &str, case: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let (h, n);
    let (hs, ns) = if case {
        (hay, needle)
    } else {
        h = hay.to_lowercase();
        n = needle.to_lowercase();
        // si la mise en minuscules change les longueurs, on cherche en respectant la casse
        if h.len() == hay.len() && n.len() == needle.len() { (h.as_str(), n.as_str()) } else { (hay, needle) }
    };
    let nlen = needle.chars().count();
    let mut out = Vec::new();
    let mut last_b = 0usize;
    let mut last_c = 0usize;
    for (b, _) in hs.match_indices(ns) {
        last_c += hay[last_b..b].chars().count();
        last_b = b;
        out.push((last_c, last_c + nlen));
        if out.len() >= MAX_TROUVES {
            break;
        }
    }
    out
}

/// Remplace toutes les occurrences de `needle`, sans plafond.
pub fn tout_remplacer(text: &mut String, needle: &str, par: &str, case: bool) {
    if needle.is_empty() {
        return;
    }
    let (h, n) = (text.to_lowercase(), needle.to_lowercase());
    // même règle que `find_all` : casse respectée si les minuscules changent les longueurs
    if case || h.len() != text.len() || n.len() != needle.len() {
        *text = text.replace(needle, par);
        return;
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (b, _) in h.match_indices(&n) {
        let (Some(avant), true) = (text.get(last..b), text.is_char_boundary(b + n.len())) else { continue };
        out.push_str(avant);
        out.push_str(par);
        last = b + n.len();
    }
    out.push_str(&text[last..]);
    *text = out;
}

/// Champ de recherche, nombre de résultats, précédent et suivant. Renvoie 0, −1 ou +1 (aller au
/// précédent, au suivant), 2 (la recherche a changé : aller au premier).
fn champ_recherche(ui: &mut Ui, st: &mut EditState, text: &str, n: usize, p: &Palette, hist: &mut History) -> i32 {
    st.sac.index(text, hist);
    let ar = st.sac.field(ui, p, egui::Id::unique("find_field"), &mut st.find, tr!("Rechercher"), 240.0, hist);
    let r = ar.response.clone();
    if st.focus_find {
        r.request_focus();
        st.focus_find = false;
    }
    let mut go: i32 = if r.changed() || ar.completed { 2 } else { 0 };
    let vide = st.find.is_empty();
    let count = if vide { String::new() } else if n == 0 { tr!("aucun résultat").into() } else { format!("{} / {}", st.hit + 1, combien(n)) };
    ui.label(RichText::new(count).size(12.0).color(if n == 0 && !vide { p.del } else { p.muted }));
    let lk = Look { fg: p.text, bg: Color32::TRANSPARENT, hover: p.hover_bg, round: false };
    if icons::button(ui, Icon::StepBack, 28.0, lk, tr!("Précédent (Maj+Entrée)")).clicked() {
        go = -1;
    }
    if icons::button(ui, Icon::StepFwd, 28.0, lk, tr!("Suivant (Entrée)")).clicked() {
        go = 1;
    }
    if ar.submitted.is_some() {
        go = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
        st.focus_find = true;
    }
    if n > 0 && go.abs() == 1 {
        st.hit = (st.hit as i64 + go as i64).rem_euclid(n as i64) as usize;
    }
    go
}

/// Nombre de résultats ; la liste s'arrête à `MAX_TROUVES`.
fn combien(n: usize) -> String {
    if n >= MAX_TROUVES { format!("{MAX_TROUVES}+") } else { n.to_string() }
}

fn byte_of(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

fn line_start(s: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut n = 1;
    for (ci, ch) in s.chars().enumerate() {
        if ch == '\n' {
            n += 1;
            if n == line {
                return ci + 1;
            }
        }
    }
    s.chars().count()
}

/// Barre d'outils + éditeur. Renvoie vrai si le texte a été modifié par un remplacement.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut Ui, text: &mut String, lang: &str, wrap: &mut bool, st: &mut EditState, read_only: bool, p: &Palette, hist: &mut History) {
    let id = egui::Id::unique("editor");
    let is_md = matches!(lang, "md" | "markdown");
    // Raccourcis (même quand l'éditeur a le focus)
    let (f, h, g, e, esc) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::CTRL, Key::F),
            i.consume_key(Modifiers::CTRL, Key::H),
            i.consume_key(Modifiers::CTRL, Key::G),
            i.consume_key(Modifiers::CTRL, Key::E),
            i.key_pressed(Key::Escape),
        )
    });
    let selected = egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range()).filter(|r| !r.is_empty()).map(|r| {
        let (pi, si): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
        let (a, b) = (pi.min(si), pi.max(si));
        text.chars().skip(a).take(b - a).collect::<String>()
    });
    if f || h {
        if !st.find_open {
            st.sac.reset();
        }
        st.find_open = true;
        st.replace_open = h || st.replace_open;
        st.focus_find = true;
        if let Some(s) = selected.filter(|s| !s.contains('\n') && s.len() < 200) {
            st.find = s;
        }
    }
    if g {
        st.goto_open = true;
        st.focus_goto = true;
    }
    if e && is_md {
        st.preview = !st.preview;
    }
    if is_md {
        st.md.fond = st.fond;
        st.md.check_len(text.len());
    }
    if is_md && st.preview {
        // Lecture : la page mise en forme ; la recherche va d'un paragraphe à l'autre
        st.find_open &= !esc;
        st.md.cherche = if st.find_open { st.find.trim().to_lowercase() } else { String::new() };
        let trouves = st.md.trouves();
        st.hit = if st.hit < trouves.len() { st.hit } else { 0 };
        Frame::new().fill(p.surface).inner_margin(Margin::symmetric(10, 6)).stroke(Stroke::new(1.0, p.border)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                mode_md(ui, st, p, read_only);
                let lk = Look { fg: p.text, bg: Color32::TRANSPARENT, hover: p.hover_bg, round: false };
                if !st.find_open {
                    if icons::button(ui, Icon::Search, 28.0, lk, tr!("Rechercher (Ctrl+F)")).clicked() {
                        (st.find_open, st.focus_find) = (true, true);
                    }
                    return;
                }
                let go = champ_recherche(ui, st, text, trouves.len(), p, hist);
                if go == 2 {
                    st.hit = 0;
                    st.md.cherche = st.find.trim().to_lowercase();
                    st.md.aller(st.md.trouves().first().copied());
                } else if go != 0 {
                    st.md.aller(trouves.get(st.hit).copied());
                }
                if icons::button(ui, Icon::Close, 28.0, lk, tr!("Fermer (Échap)")).clicked() {
                    st.find_open = false;
                }
            });
        });
        crate::md::show(ui, &mut st.md, text, p);
        return;
    }
    if esc {
        st.find_open = false;
        st.goto_open = false;
    }
    // le texte est-il celui de la dernière mise en page ?
    let inchange = st.mise.as_ref().is_some_and(|m| m.galley.text() == text.as_str());
    let lignes = match &st.mise {
        Some(m) if inchange => m.lignes,
        _ => text.matches('\n').count() + 1,
    };
    if !st.find_open || !inchange {
        st.trouves = None;
    }
    let deja = st.trouves.as_ref().filter(|t| t.find == st.find && t.case == st.case && st.mise.as_ref().is_some_and(|m| Arc::ptr_eq(&m.galley, &t.de)));
    let hits = match deja {
        Some(t) => t.hits.clone(),
        None if st.find_open => {
            let hits = Arc::new(find_all(text, &st.find, st.case));
            st.trouves = st.mise.as_ref().filter(|_| inchange).map(|m| Trouves { de: m.galley.clone(), find: st.find.clone(), case: st.case, hits: hits.clone() });
            hits
        }
        None => Arc::default(),
    };
    if st.hit >= hits.len() {
        st.hit = 0;
    }

    // ---- Barre d'outils
    Frame::new().fill(p.surface).inner_margin(Margin::symmetric(10, 6)).stroke(Stroke::new(1.0, p.border)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let lk = Look { fg: p.text, bg: Color32::TRANSPARENT, hover: p.hover_bg, round: false };
            let choisi = |on: bool| Look { bg: if on { p.sel_bg } else { Color32::TRANSPARENT }, ..lk };
            if is_md {
                mode_md(ui, st, p, read_only);
            } else {
                modifie_ailleurs(ui, st, p);
            }
            if !st.find_open {
                if icons::button(ui, Icon::Search, 28.0, lk, tr!("Rechercher (Ctrl+F)")).clicked() {
                    st.find_open = true;
                    st.focus_find = true;
                }
                if !read_only && icons::button(ui, Icon::Edit, 28.0, lk, tr!("Remplacer (Ctrl+H)")).clicked() {
                    st.find_open = true;
                    st.replace_open = true;
                    st.focus_find = true;
                }
            } else {
                match champ_recherche(ui, st, text, hits.len(), p, hist) {
                    0 => {}
                    2 => {
                        st.hit = 0;
                        st.jump = find_all(text, &st.find, st.case).first().copied().or(st.jump);
                    }
                    _ => st.jump = hits.get(st.hit).copied().or(st.jump),
                }
                if ui.add(egui::Button::new(RichText::new("Aa").size(12.5).strong()).selected(st.case)).on_hover_text(tr!("Respecter la casse")).clicked() {
                    st.case = !st.case;
                }
                if !read_only && icons::button(ui, Icon::Edit, 28.0, choisi(st.replace_open), tr!("Remplacer (Ctrl+H)")).clicked() {
                    st.replace_open = !st.replace_open;
                }
                if icons::button(ui, Icon::Close, 28.0, lk, tr!("Fermer (Échap)")).clicked() {
                    st.find_open = false;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if icons::button(ui, Icon::ListView, 28.0, choisi(*wrap), tr!("Retour à la ligne")).clicked() {
                    *wrap = !*wrap;
                }
                if st.goto_open {
                    let r = ui.add(egui::TextEdit::singleline(&mut st.goto).hint_text(tr!("n°")).desired_width(60.0).id(egui::Id::unique("goto_field")));
                    if st.focus_goto {
                        r.request_focus();
                        st.focus_goto = false;
                    }
                    ui.label(RichText::new(tr!("Aller à la ligne")).size(12.5).color(p.muted));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        if let Ok(n) = st.goto.trim().parse::<usize>() {
                            let c = line_start(text, n);
                            st.jump = Some((c, c));
                            st.focus_editor = true;
                        }
                        st.goto_open = false;
                    }
                } else if icons::button(ui, Icon::ArrowDown, 28.0, lk, tr!("Aller à la ligne (Ctrl+G)")).clicked() {
                    st.goto_open = true;
                    st.focus_goto = true;
                }
            });
        });
        if st.find_open && st.replace_open && !read_only {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add(egui::TextEdit::singleline(&mut st.repl).hint_text(tr!("Remplacer par")).desired_width(240.0));
                if ui.add_enabled(!hits.is_empty(), egui::Button::new(RichText::new(tr!("Remplacer")).size(12.5))).clicked() {
                    let (a, b) = hits[st.hit];
                    let (ba, bb) = (byte_of(text, a), byte_of(text, b));
                    text.replace_range(ba..bb, &st.repl);
                    let next = find_all(text, &st.find, st.case);
                    if let Some(h) = next.iter().find(|h| h.0 >= a + st.repl.chars().count()).or(next.first()) {
                        st.jump = Some(*h);
                    }
                }
                if ui.add_enabled(!hits.is_empty(), egui::Button::new(RichText::new(tr!("Tout remplacer ({c})", c = combien(hits.len()))).size(12.5))).clicked() {
                    tout_remplacer(text, &st.find, &st.repl, st.case);
                }
            });
        }
    });

    // Édition d'un .md : l'aperçu se place à droite quand la fenêtre est assez large
    if is_md && ui.available_width() >= 980.0 {
        let w = ui.available_width();
        egui::Panel::right("md-apercu").resizable(true).default_size(w * 0.46).size_range(280.0..=w - 360.0).show(ui, |ui| {
            crate::md::show(ui, &mut st.md, text, p);
        });
    }

    // ---- Éditeur
    let theme = egui_extras::syntax_highlighting::CodeTheme::from_style(ui.style());
    let lang_s = lang.to_string();
    let (clair, fond) = (!p.dark, if st.fond.a() == 255 { st.fond } else { p.code });
    let wrap_on = *wrap;
    let big = text.len() > 400_000;
    let temoin = ui.painter().layout_no_wrap("0123456789".into(), FontId::monospace(13.5), Color32::WHITE);
    let mut mise = st.mise.take().filter(|m| Arc::ptr_eq(&m.temoin, &temoin));
    let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, wrap_w: f32| {
        let cle = (if wrap_on { wrap_w } else { f32::INFINITY }, ui.ctx().pixels_per_point(), clair, fond, ui.visuals().text_color());
        if let Some(m) = mise.as_ref().filter(|m| m.cle == cle && m.galley.text() == buf.as_str()) {
            return m.galley.clone();
        }
        mise = None; // libère l'ancienne avant de faire la nouvelle
        let mut job = if big {
            LayoutJob::simple(buf.as_str().to_owned(), FontId::monospace(13.5), ui.visuals().text_color(), f32::INFINITY)
        } else {
            egui_extras::syntax_highlighting::highlight(ui.ctx(), ui.style(), &theme, buf.as_str(), &lang_s)
        };
        for sec in &mut job.sections {
            sec.format.font_id = FontId::monospace(13.5);
            if clair {
                sec.format.color = assombrir(sec.format.color, fond);
            }
        }
        job.wrap.max_width = if wrap_on { wrap_w } else { f32::INFINITY };
        let galley = ui.painter().layout_job(job);
        let lignes = galley.rows.iter().filter(|r| r.ends_with_newline).count() + 1;
        mise = Some(Mise { cle, temoin: temoin.clone(), galley: galley.clone(), lignes });
        galley
    };
    // Sélection demandée (recherche / aller à la ligne)
    let jump = st.jump.take();
    if let Some((a, b)) = jump {
        let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        s.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
        s.store(ui.ctx(), id);
    }
    let digits = lignes.to_string().len().max(3);
    let col_w = digits as f32 * 8.2 + 18.0;
    Frame::new().fill(p.code).inner_margin(Margin { left: 0, right: 0, top: 6, bottom: 0 }).show(ui, |ui| {
        let ecran = ui.available_height();
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            crate::app::defiler(ui, ecran);
            ui.horizontal_top(|ui| {
                ui.add_space(col_w);
                let out = egui::TextEdit::multiline(text)
                    .code_editor()
                    .font(FontId::monospace(13.5))
                    .frame(Frame::NONE)
                    .interactive(!read_only)
                    .desired_width(if wrap_on { ui.available_width() } else { f32::INFINITY })
                    .desired_rows(40)
                    .lock_focus(true)
                    .id(id)
                    .layouter(&mut layouter)
                    .show(ui);
                if out.response.changed() {
                    st.md.touch();
                }
                let gp = out.galley_pos;
                let galley = &out.galley;
                let clip = ui.clip_rect();
                let painter = ui.painter();
                // Ligne courante
                if let Some(cr) = out.cursor_range {
                    let r = galley.pos_from_cursor(cr.primary);
                    let row = Rect::from_min_max(pos2(clip.left(), gp.y + r.top()), pos2(clip.right(), gp.y + r.bottom()));
                    painter.rect_filled(row, CornerRadius::ZERO, p.accent.gamma_multiply(0.07));
                }
                // Seules les lignes à l'écran sont parcourues
                let a = galley.rows.partition_point(|r| gp.y + r.rect().bottom() < clip.top());
                let b = galley.rows.partition_point(|r| gp.y + r.rect().top() <= clip.bottom());
                // Occurrences de la recherche
                if !hits.is_empty() {
                    let mut debut: usize = galley.rows[..a].iter().map(|r| usize::from(r.char_count_including_newline())).sum();
                    for row in &galley.rows[a..b] {
                        let n: usize = row.char_count_excluding_newline().into();
                        let premier = hits.partition_point(|h| h.1 <= debut);
                        for (i, h) in hits.iter().enumerate().skip(premier).take_while(|(_, h)| h.0 < debut + n.max(1)) {
                            let x = |c: usize| gp.x + row.pos.x + row.x_offset((c.clamp(debut, debut + n) - debut).into());
                            let r = Rect::from_min_max(pos2(x(h.0), gp.y + row.rect().top()), pos2(x(h.1), gp.y + row.rect().bottom()));
                            let c = Color32::from_rgba_unmultiplied(242, 184, 75, if i == st.hit { 130 } else { 55 });
                            painter.rect_filled(r.expand(1.0), CornerRadius::same(2), c);
                        }
                        debut += usize::from(row.char_count_including_newline());
                    }
                }
                // Numéros de ligne alignés sur les lignes affichées (justes même avec retour à la ligne)
                let mut line = 1 + galley.rows[..a].iter().filter(|r| r.ends_with_newline).count();
                let font = FontId::monospace(13.5);
                let cur_row_y = out.cursor_range.map(|cr| galley.pos_from_cursor(cr.primary).top());
                for (i, row) in galley.rows.iter().enumerate().take(b).skip(a) {
                    if i == 0 || galley.rows[i - 1].ends_with_newline {
                        let rr = row.rect();
                        let active = cur_row_y.is_some_and(|cy| (cy - rr.top()).abs() < 1.0);
                        painter.text(
                            pos2(gp.x - 12.0, gp.y + rr.top()),
                            egui::Align2::RIGHT_TOP,
                            line.to_string(),
                            font.clone(),
                            if active { p.text } else if clair { assombrir(p.muted, fond) } else { p.muted.gamma_multiply(0.6) },
                        );
                    }
                    line += usize::from(row.ends_with_newline);
                }
                if jump.is_some() {
                    if let Some(cr) = out.cursor_range {
                        let r = galley.pos_from_cursor(cr.primary);
                        ui.scroll_to_rect(Rect::from_min_size(gp + r.min.to_vec2(), vec2(40.0, r.height())), Some(Align::Center));
                    }
                    if std::mem::take(&mut st.focus_editor) {
                        out.response.response.request_focus();
                    }
                }
            });
        });
    });
    st.mise = mise;
}

/// Bascule Lecture / Édition d'un fichier Markdown.
fn mode_md(ui: &mut Ui, st: &mut EditState, p: &Palette, read_only: bool) {
    let mut i = usize::from(!st.preview);
    if read_only {
        i = 0;
    }
    let items = [(Some(Icon::Eye), tr!("Lire")), (Some(Icon::Edit), tr!("Éditer"))];
    // choix actif à la couleur d'accent du thème (le socle a un bleu fixe en thème sombre)
    let pc = Palette { dark: false, surface: p.accent.gamma_multiply(0.45), ..*p };
    if socle::ui::segmented(ui, &pc, &mut i, if read_only { &items[..1] } else { &items[..] }) {
        st.preview = i == 0;
    }
    ui.label(RichText::new(tr!("Ctrl+E")).size(11.5).color(p.muted));
    modifie_ailleurs(ui, st, p);
}

/// Avertissement et bouton « Recharger » quand le fichier a changé sur le disque.
fn modifie_ailleurs(ui: &mut Ui, st: &mut EditState, p: &Palette) {
    if st.disk_changed {
        ui.label(RichText::new(tr!("⚠ Fichier modifié ailleurs")).size(12.5).color(p.live));
        if ui.add(egui::Button::new(RichText::new(tr!("Recharger")).size(12.5))).on_hover_text(tr!("Vos modifications seront perdues")).clicked() {
            st.reload = true;
        }
    }
}

#[cfg(test)]
mod tests_coloration {
    use super::*;
    use socle::theme::couleur::contraste;

    /// Thème clair : chaque couleur de coloration, des numéros de ligne et du texte atteint 4,5
    /// (visé 5,5) sur le panneau, y compris le panneau le plus sombre (code ou surface).
    #[test]
    fn coloration_lisible_en_clair() {
        let pal = socle::theme::palette(false);
        let fond = if socle::theme::couleur::luminance(pal.code) < socle::theme::couleur::luminance(pal.surface) { pal.code } else { pal.surface };
        let ctx = egui::Context::default();
        let theme = egui_extras::syntax_highlighting::CodeTheme::from_style(&ctx.global_style());
        let ex = "// commentaire\nfn main() { let s = \"chaîne\"; let n: u32 = 42; println!(\"{s}\"); } /* bloc */\n[section]\nclé = \"valeur\"\n";
        let mut n = 0;
        for lang in ["rs", "toml", "py", "js", "json"] {
            let job = egui_extras::syntax_highlighting::highlight(&ctx, &ctx.global_style(), &theme, ex, lang);
            for s in &job.sections {
                let c = assombrir(s.format.color, fond);
                assert!(contraste(c, fond) >= CONTRASTE_CIBLE, "{lang}: {c:?} sur {fond:?} = {}", contraste(c, fond));
                n += 1;
            }
        }
        assert!(n > 10);
        for c in [pal.muted, pal.text] {
            assert!(contraste(assombrir(c, fond), fond) >= 4.5);
        }
        // la teinte est gardée : un vert reste vert
        let v = assombrir(Color32::from_rgb(120, 200, 120), fond);
        assert!(v.g() > v.r() && v.g() > v.b());
    }
}
