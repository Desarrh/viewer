//! Gérer le fichier ouvert sans quitter Viewer : Suppr, F2, « Afficher dans Files », copier le
//! chemin, et annuler (Ctrl+Z). Le travail sur le disque est dans `crate::fichier`.

use super::*;

/// Action sur un fichier, en cours ou annulable.
pub(super) enum Op {
    /// `corbeille` : sa place dans la Corbeille, connue une fois l'action finie
    Supprimer { origine: PathBuf, corbeille: PathBuf },
    Renommer { de: PathBuf, vers: PathBuf, lecture: bool },
    /// Annulation d'une suppression
    Restaurer { origine: PathBuf },
}

impl Op {
    /// Libellé de l'annulation (palette de commandes).
    pub(super) fn libelle(&self) -> String {
        match self {
            Op::Renommer { vers, .. } => tr!("Annuler le renommage de « {f} »", f = nom(vers)),
            Op::Supprimer { origine, .. } | Op::Restaurer { origine } => tr!("Sortir « {f} » de la corbeille", f = nom(origine)),
        }
    }
}

pub(super) struct Renommer {
    path: PathBuf,
    texte: String,
    /// À faire : prendre le focus, puis sélectionner le nom sans son extension
    neuf: bool,
    err: Option<String>,
}

fn nom(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

impl App {
    pub(super) fn montrer_fichier(&mut self) {
        if let Some(t) = self.tabs.get(self.active) {
            crate::fichier::montrer(&t.path);
        }
    }

    pub(super) fn copier_chemin(&mut self, ctx: &egui::Context) {
        if let Some(t) = self.tabs.get(self.active) {
            ctx.copy_text(t.path.to_string_lossy().into_owned());
            self.say(tr!("Chemin copié"), false);
        }
    }

    fn lancer(&mut self, op: Op, f: impl FnOnce() -> Result<PathBuf, String> + Send + 'static) {
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            wake();
        });
        self.fich = Some((op, rx));
    }

    /// Suppr : le fichier suivant prend sa place (ou l'onglet se ferme), puis il va à la Corbeille.
    pub(super) fn supprimer_fichier(&mut self, ctx: &egui::Context) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if self.fich.is_some() {
            return;
        }
        if t.dirty() {
            self.say(tr!("Enregistrez d'abord."), true);
            return;
        }
        let path = t.path.clone();
        let list = self.neighbours(self.active);
        let i = list.iter().position(|p| *p == path);
        let suivant = i.and_then(|i| list.get(i + 1).or(i.checked_sub(1).and_then(|j| list.get(j)))).cloned();
        // l'onglet quitte le fichier d'abord : un lecteur vidéo ou PDF le tient ouvert
        match suivant {
            Some(n) => {
                let tab = self.load(ctx, n, true);
                self.tabs[self.active] = tab;
            }
            None => {
                self.close(self.active);
                if self.preview_only || self.preview.is_some() {
                    self.close_preview();
                }
            }
        }
        self.target = None;
        let cle = path.to_string_lossy().to_string();
        self.s.recents.retain(|r| *r != cle);
        let p = path.clone();
        self.lancer(Op::Supprimer { origine: path, corbeille: PathBuf::new() }, move || crate::fichier::recycler(&p));
    }

    pub(super) fn ouvrir_renommer(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if self.fich.is_none() {
            self.renommer = Some(Renommer { path: t.path.clone(), texte: t.name(), neuf: true, err: None });
        }
    }

    fn renommer_en(&mut self, de: PathBuf, vers: PathBuf) {
        let mut lecture = false;
        for i in 0..self.tabs.len() {
            if self.tabs[i].path == de {
                self.store_position(i);
                if let Some(p) = self.tabs[i].player() {
                    lecture = p.playing();
                }
                // son, vidéo, PDF : le lecteur lâche le fichier ; la vue est refaite ensuite
                if matches!(self.tabs[i].view, View::Media(_) | View::Pdf(_)) {
                    self.tabs[i].view = View::Error(tr!("Renommage…").into());
                }
            }
        }
        let (a, b) = (de.clone(), vers.clone());
        self.lancer(Op::Renommer { de, vers, lecture }, move || crate::fichier::deplacer(&a, &b).map(|_| b));
    }

    /// Ctrl+Z : la dernière retouche de l'image, sinon la dernière suppression ou le dernier renommage.
    pub(super) fn annuler(&mut self) {
        if matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Image(v)) if !v.undo.is_empty() || v.calcul.is_some()) {
            self.undo_image();
        } else {
            self.annuler_fichier();
        }
    }

    pub(super) fn annuler_fichier(&mut self) {
        if self.fich.is_some() {
            return;
        }
        match self.annulable.take() {
            Some(Op::Supprimer { origine, corbeille }) => {
                let o = origine.clone();
                self.lancer(Op::Restaurer { origine }, move || crate::fichier::restaurer(&corbeille, &o).map(|_| o));
            }
            Some(Op::Renommer { de, vers, .. }) => self.renommer_en(vers, de),
            _ => {}
        }
    }

    /// À chaque image : suite d'une suppression, d'un renommage ou d'une annulation.
    pub(super) fn suivi_fichier(&mut self, ctx: &egui::Context) {
        let Some(r) = self.fich.as_ref().and_then(|(_, rx)| rx.try_recv().ok()) else { return };
        let Some((op, _)) = self.fich.take() else { return };
        match (op, r) {
            (Op::Supprimer { origine, .. }, Ok(corbeille)) => {
                let place = !corbeille.as_os_str().is_empty();
                let f = nom(&origine);
                self.say(if place { tr!("« {f} » à la corbeille · Ctrl+Z : annuler", f = f) } else { tr!("« {f} » à la corbeille", f = f) }, false);
                self.annulable = place.then_some(Op::Supprimer { origine, corbeille });
            }
            (Op::Supprimer { origine, .. }, Err(e)) => self.say(tr!("« {f} » non supprimé : {e}", f = nom(&origine), e = e), true),
            (Op::Restaurer { origine }, Ok(_)) => {
                self.say(tr!("« {f} » restauré", f = nom(&origine)), false);
                // il reprend l'onglet du fichier suivant, sauf si celui-ci a été modifié ou est ailleurs
                if self.tabs.get(self.active).is_some_and(|t| !t.dirty() && t.path.parent() == origine.parent()) {
                    let tab = self.load(ctx, origine, true);
                    self.tabs[self.active] = tab;
                } else {
                    self.open_paths(ctx, vec![origine]);
                }
            }
            (Op::Restaurer { origine }, Err(e)) => self.say(tr!("« {f} » non restauré : {e}", f = nom(&origine), e = e), true),
            (Op::Renommer { de, vers, lecture }, r) => self.apres_renommage(ctx, de, vers, lecture, r.err()),
        }
    }

    fn apres_renommage(&mut self, ctx: &egui::Context, de: PathBuf, vers: PathBuf, lecture: bool, err: Option<String>) {
        let bon = if err.is_none() { vers.clone() } else { de.clone() };
        if err.is_none() {
            let (a, b) = (de.to_string_lossy().to_string(), vers.to_string_lossy().to_string());
            if let Some(v) = self.s.positions.remove(&a) {
                self.s.positions.insert(b.clone(), v);
            }
            if let Some(v) = self.s.positions_used.remove(&a) {
                self.s.positions_used.insert(b.clone(), v);
            }
            self.s.recents.iter_mut().filter(|r| **r == a).for_each(|r| *r = b.clone());
            self.planche = None; // l'ordre du dossier a pu changer
        }
        for i in 0..self.tabs.len() {
            if self.tabs[i].path != de {
                continue;
            }
            // vue lâchée, ou autre type de fichier (a.txt → a.md) : on relit ; sinon la vue reste
            // telle quelle, retouches non enregistrées comprises
            if matches!(self.tabs[i].view, View::Error(_)) || (!self.tabs[i].dirty() && kind::ext(&de) != kind::ext(&bon)) {
                let tab = self.load(ctx, bon.clone(), lecture);
                self.tabs[i] = tab;
            } else {
                self.tabs[i].path = bon.clone();
                if let View::Image(v) = &mut self.tabs[i].view {
                    v.src = ImgSrc::Fichier(bon.clone());
                }
            }
        }
        match err {
            None => {
                self.say(tr!("Renommé · Ctrl+Z : annuler", f = nom(&vers)), false);
                self.annulable = Some(Op::Renommer { de, vers, lecture });
            }
            Some(e) => self.say(tr!("« {f} » non renommé : {e}", f = nom(&de), e = e), true),
        }
    }

    /// Fenêtre « Renommer » : le nom, sélectionné sans son extension. Entrée valide, Échap ferme.
    pub(super) fn draw_renommer(&mut self, ctx: &egui::Context) {
        let Some(r) = self.renommer.as_mut() else { return };
        let p = self.pal;
        let id = egui::Id::unique("renommer-champ");
        let mut valider = false;
        let m = socle::ui::modal(ctx, "renommer", &p, 460.0, ctx.content_rect().height() * 0.3, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(tr!("Renommer")).font(FontId::new(theme::taille::TITRE, theme::bold())).color(p.text));
            ui.add_space(8.0);
            // une fois le focus pris (image suivante) : egui réduit à un curseur la sélection d'un
            // champ qui ne l'a pas
            if r.neuf && ui.memory(|m| m.has_focus(id)) {
                r.neuf = false;
                use egui::text::{CCursor, CCursorRange};
                let n = Path::new(&r.texte).file_stem().map_or(0, |s| s.to_string_lossy().chars().count());
                let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                s.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(n))));
                s.store(ui.ctx(), id);
            }
            let c = ui.add(egui::TextEdit::singleline(&mut r.texte).id(id).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 8)).font(FontId::proportional(15.0)));
            if r.neuf {
                c.request_focus();
                ui.ctx().request_repaint();
            }
            if c.changed() {
                r.err = None;
            }
            valider |= c.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.set_height(34.0);
                ui.label(RichText::new(r.err.as_deref().unwrap_or("")).size(12.5).color(p.del));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    valider |= ui.add(egui::Button::new(RichText::new(tr!("Renommer")).color(p.on_accent)).fill(p.accent).min_size(vec2(104.0, 32.0))).clicked();
                });
            });
        });
        if let Some(z) = ctx.memory(|mem| mem.area_rect(egui::Id::unique("renommer"))) {
            self.occl.push(z);
        }
        if m.close {
            self.renommer = None;
        } else if valider {
            match crate::fichier::nouveau_nom(&r.path, &r.texte) {
                Ok(v) => {
                    let de = r.path.clone();
                    self.renommer = None;
                    if v != de {
                        self.renommer_en(de, v);
                    }
                }
                Err(e) => {
                    r.err = Some(e);
                    ctx.memory_mut(|mem| mem.request_focus(id));
                }
            }
        }
    }
}
