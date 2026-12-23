//! Palette de commandes Ctrl+K (socle) et aide F1 : toutes les actions du lecteur au clavier,
//! filtrées en flou (« webp », « pivo », « sombre »…). La liste dépend de l'onglet actif et
//! n'est construite que quand la palette ou l'aide est ouverte.

use super::*;
use socle::icons::Icon;
use socle::tr;
use socle::ui::Command;

/// Teintes de lecture d'un PDF, dans l'ordre de `pdf::TEINTES`.
pub(super) fn teintes() -> [(&'static str, Icon); 3] {
    [(tr!("Lecture claire"), Icon::Sun), (tr!("Lecture sépia"), Icon::Eye), (tr!("Lecture sombre"), Icon::Moon)]
}

impl App {
    pub(crate) fn commands(&self) -> Vec<Command> {
        let mut v = Vec::new();
        let has = !self.tabs.is_empty();
        let kind = self.tabs.get(self.active).map(|t| t.kind);
        let f = tr!("Fichier");
        v.push(Command::new("open", tr!("Ouvrir…")).group(f).keys(self.touche("ouvrir")).icon(Icon::Open));
        v.push(Command::new("close", tr!("Fermer l'onglet")).group(f).keys(self.touche("fermer")).icon(Icon::Close).enabled(has));
        v.push(Command::new("rouvrir", tr!("Rouvrir l'onglet fermé")).group(f).keys(self.touche("rouvrir")).icon(Icon::Undo).enabled(!self.fermes.is_empty()));
        if self.jobs.iter().any(|j| j.apres == Apres::Sortie) {
            v.push(Command::new("arreter", tr!("Arrêter la conversion")).group(f).icon(Icon::Close));
        }
        v.push(Command::new("next", tr!("Fichier suivant")).group(f).keys("PgSuiv").icon(Icon::Next).enabled(has));
        v.push(Command::new("prev", tr!("Fichier précédent")).group(f).keys("PgPréc").icon(Icon::Back).enabled(has));
        v.push(Command::new("supprimer", tr!("Supprimer")).group(f).keys(self.touche("supprimer")).icon(Icon::Trash).enabled(has));
        v.push(Command::new("renommer", tr!("Renommer…")).group(f).keys(self.touche("renommer")).icon(Icon::Edit).enabled(has));
        v.push(Command::new("montrer", info_montrer()).group(f).keys(self.touche("montrer")).icon(Icon::Folder).enabled(has));
        v.push(Command::new("chemin", tr!("Copier le chemin")).group(f).keys(self.touche("chemin")).icon(Icon::Link).enabled(has));
        if let Some(a) = &self.annulable {
            v.push(Command::new("defaire", a.libelle()).group(f).keys(self.touche("annuler")).icon(Icon::Undo));
        }
        v.push(Command::new("openwith", tr!("Ajouter à « Ouvrir avec »")).group(f));
        v.push(Command::new("dossier", tr!("Convertir un dossier…")).group(f).icon(Icon::Folder));
        v.push(Command::new("update", tr!("Mises à jour")).group(f).icon(Icon::Refresh));
        let g = tr!("Vue");
        let sombre = self.hab.sombre();
        v.push(Command::new("table", if self.table { tr!("Quitter l'atelier") } else { tr!("Atelier") }).group(g).keys(self.touche("table")).icon(if self.table { Icon::Eye } else { Icon::Crop }).enabled(has));
        v.push(Command::new("theme", if sombre { tr!("Thème clair") } else { tr!("Thème sombre") }).group(g).icon(if sombre { Icon::Sun } else { Icon::Moon }));
        v.push(Command::new("volet", tr!("Volet")).group(g).keys(self.touche("volet")).icon(Icon::Panel).enabled(has));
        v.push(Command::new("clean", tr!("Vue épurée")).group(g).keys(self.touche("epuree")).icon(Icon::Clean).enabled(has));
        v.push(Command::new("full", tr!("Plein écran")).group(g).keys(self.touche("plein")).icon(Icon::Fullscreen).enabled(has));
        v.push(Command::new("dessus", if self.dessus { tr!("Ne plus garder au-dessus") } else { tr!("Garder au-dessus") }).group(g).icon(Icon::Pin));
        v.push(Command::new("reglages", tr!("Réglages…")).group(g).icon(Icon::Settings));
        v.push(Command::new("help", tr!("Raccourcis")).group(g).keys("F1").icon(Icon::Keyboard));
        match kind {
            Some(Kind::Image) => {
                let g = tr!("Image");
                v.push(Command::new("img:Pivoter à gauche", tr!("Pivoter à gauche")).group(g).keys(self.touche("pivoterg")).icon(Icon::RotL));
                v.push(Command::new("img:Pivoter à droite", tr!("Pivoter à droite")).group(g).keys(self.touche("pivoterd")).icon(Icon::RotR));
                v.push(Command::new("img:Miroir horizontal", tr!("Miroir horizontal")).group(g).icon(Icon::FlipH));
                v.push(Command::new("img:Miroir vertical", tr!("Miroir vertical")).group(g).icon(Icon::FlipV));
                v.push(Command::new("comparer", if self.cmp.is_some() { tr!("Fermer la comparaison") } else { tr!("Comparer") }).group(g).keys(self.touche("comparer")).icon(Icon::Half));
                v.push(Command::new("crop", tr!("Rogner")).group(g).icon(Icon::Crop));
                v.push(Command::new("img:Réduire 50 %", tr!("Réduire 50 %")).group(g));
                v.push(Command::new("img:Limiter à 1920 px", tr!("Max 1920 px")).group(g));
                v.push(Command::new("copier", tr!("Copier l'image")).group(g).keys("Ctrl+C").icon(Icon::Copy));
                v.push(Command::new("infos", tr!("Supprimer GPS et infos…")).group(g).icon(Icon::Shield));
                v.push(Command::new("undo", tr!("Annuler")).group(g).keys(self.touche("annuler")).icon(Icon::Undo));
                v.push(Command::new("savecopy", tr!("Enregistrer une copie")).group(g).keys("Ctrl+S").icon(Icon::Save));
                v.push(Command::new("replace", tr!("Remplacer l'original")).group(g).keys("Ctrl+Maj+S"));
            }
            Some(Kind::Pdf) => {
                let g = "PDF";
                v.push(Command::new("sommaire", tr!("Sommaire")).group(g).icon(Icon::ListView));
                v.push(Command::new("double", if self.s.pdf_double { tr!("Une page") } else { tr!("Deux pages") }).group(g).icon(Icon::Panel));
                for (i, (lab, ic)) in teintes().into_iter().enumerate() {
                    v.push(Command::new(format!("teinte:{i}"), lab).group(g).icon(ic).enabled(self.s.pdf_teinte as usize != i));
                }
            }
            Some(Kind::Docx) => v.push(Command::new("chercher", tr!("Rechercher")).group("Word").keys("Ctrl+F").icon(Icon::Search)),
            Some(Kind::Text) => {
                v.push(Command::new("save", tr!("Enregistrer")).group(tr!("Texte")).keys("Ctrl+S").icon(Icon::Save));
                v.push(Command::new("savecopy", tr!("Enregistrer une copie")).group(tr!("Texte")).keys("Ctrl+Maj+S"));
            }
            Some(Kind::Audio) | Some(Kind::Video) => {
                let g = tr!("Lecture");
                v.push(Command::new("play", tr!("Lecture / pause")).group(g).keys(self.touche("lecture")).icon(Icon::Play));
                v.push(Command::new("back10", tr!("−10 s")).group(g).keys(self.touche("recul10")).icon(Icon::Back10));
                v.push(Command::new("fwd10", tr!("+10 s")).group(g).keys(self.touche("avance10")).icon(Icon::Fwd10));
                v.push(Command::new("in", tr!("Début ici")).group(tr!("Montage")).keys(self.touche("debut")).icon(Icon::MarkIn));
                v.push(Command::new("out", tr!("Fin ici")).group(tr!("Montage")).keys(self.touche("fin")).icon(Icon::MarkOut));
                v.push(Command::new("keepall", tr!("Tout garder")).group(tr!("Montage")).keys(self.touche("toutgarder")));
                v.push(Command::new("loop", tr!("Boucle")).group(tr!("Montage")).icon(Icon::Loop));
                v.push(Command::new("extract", tr!("Extraire")).group(tr!("Montage")).keys("Ctrl+S").icon(Icon::Scissors));
                v.push(Command::new("cut_fast", tr!("Couper (rapide)")).group(tr!("Montage")).icon(Icon::Scissors));
                v.push(Command::new("cut_exact", tr!("Couper (précis)")).group(tr!("Montage")).icon(Icon::Scissors));
                if let Some(View::Media(m)) = self.tabs.get(self.active).map(|t| &t.view) {
                    for (i, x) in m.pistes.iter().enumerate() {
                        v.push(Command::new(format!("piste:{i}"), tr!("Piste audio : {p}", p = x.nom)).group(g).icon(Icon::Audio).enabled(!x.active));
                    }
                    for (f, n) in &m.st_pistes {
                        v.push(Command::new(format!("st:{f}"), tr!("Sous-titres : {l}", l = n)).group(g).icon(Icon::Subs).enabled(!m.subs_on || m.st_choix != Some(*f)));
                    }
                }
                if kind == Some(Kind::Video) {
                    v.push(Command::new("capture", tr!("Capturer l'image")).group(g).keys(self.touche("capture")).icon(Icon::Camera));
                    v.push(Command::new("subs", tr!("Sous-titres")).group(g).keys(self.touche("soustitres")).icon(Icon::Subs));
                    v.push(Command::new("sfind", tr!("Chercher dans les sous-titres")).group(g).keys("Ctrl+F").icon(Icon::Search));
                    v.push(Command::new("mom_next", tr!("Point fort suivant")).group(tr!("Points forts")).keys(self.touche("fortsuiv")).icon(Icon::Bolt));
                    v.push(Command::new("mom_prev", tr!("Point fort précédent")).group(tr!("Points forts")).keys(self.touche("fortprec")).icon(Icon::Bolt));
                    v.push(Command::new("mom_export", tr!("Exporter (±10 s)")).group(tr!("Points forts")).keys(self.touche("exporter")).icon(Icon::Scissors));
                }
            }
            _ => {}
        }
        // Conversions possibles pour l'onglet actif
        if let Some(t) = self.tabs.get(self.active) {
            for (i, tg) in convert::targets(t.kind, &kind::ext(&t.path)).iter().enumerate() {
                v.push(Command::new(format!("conv:{i}"), tr!("Convertir en {f}", f = tg.label())).group(tr!("Convertir")).icon(Icon::Convert));
            }
        }
        v.extend(socle::i18n::commands());
        v.extend(self.hab.commandes());
        v
    }

    pub(crate) fn run_command(&mut self, ctx: &egui::Context, id: &str) {
        if let Some(code) = socle::i18n::run_command(id) {
            self.s.langue = code.into();
            return;
        }
        match self.hab.executer(ctx, id) {
            Some(socle::theme::Retour::OuvrirApparence) => {
                self.reglages = true;
                return;
            }
            Some(socle::theme::Retour::Fait) => return,
            None => {}
        }
        match id {
            "open" => {
                let p = winx::open_dialog();
                self.open_paths(ctx, p);
            }
            "close" => self.close(self.active),
            "rouvrir" => self.rouvrir(ctx),
            "arreter" => self.arreter_conversions(),
            "dessus" => self.want_dessus = Some(!self.dessus),
            "copier" => self.copier_image(),
            "chercher" => {
                if let Some(View::Docx(d)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    (d.cherche.ouverte, d.cherche.focus) = (true, true);
                }
            }
            "next" => self.neighbour(ctx, 1),
            "prev" => self.neighbour(ctx, -1),
            "supprimer" => self.supprimer_fichier(ctx),
            "renommer" => self.ouvrir_renommer(),
            "montrer" => self.montrer_fichier(),
            "chemin" => self.copier_chemin(ctx),
            "subs" => self.basculer_sous_titres(),
            "comparer" => self.comparer(),
            "sommaire" => {
                self.ouvrir_volet(super::sobre::Volet::Pages);
                if let Some(View::Pdf(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.som_open = true;
                }
            }
            "double" => self.s.pdf_double = !self.s.pdf_double,
            "defaire" => self.annuler_fichier(),
            "openwith" => match winx::register_open_with() {
                Ok(n) => self.toasts.ok(tr!("Ajouté à « Ouvrir avec » ({n} types)", n = n)),
                Err(e) => self.toasts.error(e),
            },
            "update" => {
                self.maj.chercher(ctx);
                self.reglages = true;
            }
            "theme" => self.toggle_theme(ctx),
            "table" => self.set_table(!self.table),
            "reglages" => self.reglages = true,
            "extract" => self.extraire(),
            "volet" => self.basculer_volet(),
            "palette" => self.palette.open(),
            "chercher_pdf" => self.chercher_pdf(),
            "clean" => self.panels = !self.panels,
            "full" => self.want_fullscreen = Some(!self.fullscreen),
            "help" => self.help_open = true,
            "crop" => {
                self.set_table(true);
                if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.crop = true;
                    v.crop_rect = None;
                }
            }
            "undo" => self.undo_image(),
            "infos" => self.ouvrir_infos(),
            "dossier" => self.dialogue_dossier(),
            "savecopy" => self.save_current(false),
            "save" | "replace" => self.save_current(true),
            "capture" => self.capture(),
            "cut_fast" => self.cut_media(false),
            "cut_exact" => self.cut_media(true),
            "mom_export" => self.export_moment(),
            "sfind" => {
                if let Some(View::Media(m)) = self.tabs.get_mut(self.active).map(|t| &mut t.view)
                    && m.subs.is_some() {
                        m.sfind_open = true;
                        m.sfind_focus = true;
                        m.sac.reset();
                        return;
                    }
                self.toasts.error(tr!("Pas de sous-titres. Déposez un .srt ou .vtt."));
            }
            _ => {
                if let Some(f) = id.strip_prefix("st:").and_then(|n| n.parse().ok()) {
                    self.choisir_sous_titres(Some(f));
                } else if let Some(i) = id.strip_prefix("piste:").and_then(|n| n.parse().ok()) {
                    self.choisir_piste(i);
                } else if let Some(n) = id.strip_prefix("teinte:").and_then(|n| n.parse().ok()) {
                    self.s.pdf_teinte = n;
                } else if let Some(what) = id.strip_prefix("img:") {
                    self.edit_image(what);
                } else if let Some(i) = id.strip_prefix("conv:").and_then(|i| i.parse::<usize>().ok()) {
                    let tg = self.tabs.get(self.active).and_then(|t| convert::targets(t.kind, &kind::ext(&t.path)).get(i).copied());
                    if let Some(tg) = tg {
                        self.start_convert(tg, vec![self.active]);
                    }
                } else {
                    self.media_command(id);
                }
            }
        }
    }

    fn media_command(&mut self, id: &str) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        if id == "keepall" {
            t.sel = (None, None);
            return;
        }
        if id == "loop" {
            if let View::Media(m) = &mut t.view {
                m.loop_sel = !m.loop_sel;
            }
            return;
        }
        let moments: Vec<f64> = match &t.view {
            View::Media(m) => m.moments.iter().flatten().map(|x| x.t).collect(),
            _ => Vec::new(),
        };
        let Some(p) = t.player() else { return };
        let (now, dur) = (p.time(), p.duration);
        match id {
            "mom_next" => {
                if let Some(&x) = moments.iter().find(|&&x| x > now + 0.5) {
                    p.seek(x);
                }
            }
            "mom_prev" => {
                if let Some(&x) = moments.iter().rev().find(|&&x| x < now - 1.0) {
                    p.seek(x);
                }
            }
            "play" => p.toggle(),
            "back10" => p.seek(now - 10.0),
            "fwd10" => p.seek(now + 10.0),
            "in" => t.sel = (Some(now), Some(t.sel.1.filter(|b| *b > now + 0.05).unwrap_or(dur))),
            "out" => t.sel = (Some(t.sel.0.filter(|a| *a < now - 0.05).unwrap_or(0.0)), Some(now)),
            _ => {}
        }
    }

    /// Ctrl+K (palette) et F1 (aide) : à appeler à chaque image, après le reste de l'interface.
    pub(crate) fn draw_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.is_open() && !self.help_open {
            return;
        }
        let cmds = self.commands();
        let p = self.pal;
        if self.palette.is_open()
            && let Some(id) = self.palette.show(ctx, &p, &cmds) {
                self.run_command(ctx, &id);
                self.s.palette_recent = self.palette.recent.clone();
            }
        if self.help_open {
            socle::ui::help_window(ctx, &p, &mut self.help_open, &cmds);
        }
        // En lecture GPU, la vidéo est une sous-fenêtre au-dessus de l'interface : on y découpe
        // la palette et l'aide pour qu'elles restent visibles.
        for (id, open) in [("socle-palette", self.palette.is_open()), ("socle-aide", self.help_open)] {
            if let Some(r) = ctx.memory(|m| m.area_rect(egui::Id::unique(id))).filter(|_| open) {
                self.occl.push(r);
            }
        }
    }
}
