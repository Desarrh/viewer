use crate::convert::{self, Opts, Source, Target};
use crate::docx;
use crate::kind::{self, Kind, hms};
use crate::media::Player;
use crate::pdf::{self, PdfWorker};
use crate::theme::{self, Palette};
use socle::theme::Habillage;
use crate::winx;
use socle::tr;

#[path = "app_ui.rs"]
mod ui;
#[path = "commands.rs"]
mod commands;
#[path = "dialogues.rs"]
mod dialogues;
#[path = "comparer.rs"]
mod comparer;
#[path = "fichiers.rs"]
mod fichiers;
#[path = "sobre.rs"]
mod sobre;
#[path = "app_b.rs"]
mod table;
#[path = "word.rs"]
mod word;
#[cfg(test)]
#[path = "essais.rs"]
mod essais;

use crate::retouche::{Anim, Retouche};
use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Frame, Key, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke,
    TextFormat, TextureHandle, TextureOptions, Ui, Vec2, pos2, text::LayoutJob, vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;

// ---------------------------------------------------------------------------
// Réglages persistants

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Ancien thème (avant la v0.6) : converti une fois en `apparence.theme`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    pub recents: Vec<String>,
    pub positions: HashMap<String, f64>,
    pub window: Option<(f32, f32)>,
    pub volume: Option<f64>,
    /// Niveau rendu par « Muet », quand le son était coupé
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_avant: Option<f64>,
    /// Mises à jour (socle) : vérification automatique, dernière vérification
    pub maj: socle::ui::maj::Reglages,
    /// Anciens réglages de mise à jour (avant la v0.13), repris une fois dans `maj`
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_auto_update: bool,
    #[serde(skip_serializing_if = "is_zero")]
    pub last_update_check: u64,
    /// Dernier usage (secondes Unix) de chaque position de reprise
    pub positions_used: HashMap<String, u64>,
    /// Commandes récentes de la palette Ctrl+K (en tête de liste)
    pub palette_recent: Vec<String>,
    /// Recherches récentes (autocomplétion des champs Ctrl+F)
    pub search_history: socle::autocomplete::History,
    /// Langue de l'interface ("fr", "en") ; "" = celle de Windows
    pub langue: String,
    /// Apparence (thème, fond, verre, accent) ; `None` = celle du lecteur (A : fond net sans
    /// verre, B : fond flou ; accent ambre)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apparence: Option<socle::theme::Apparence>,
    /// Raccourcis changés par l'utilisateur : identifiant → touches (« » = aucun). Absent = celui
    /// par défaut (les réglages d'avant la v0.6.1 n'en ont pas : rien à convertir).
    pub raccourcis: std::collections::BTreeMap<String, String>,
    /// PDF : deux pages côte à côte, et teinte de lecture (0 telle quelle, 1 sépia, 2 sombre)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pdf_double: bool,
    #[serde(skip_serializing_if = "nul")]
    pub pdf_teinte: u8,
    /// Images : la molette seule zoome (sinon, avec Ctrl)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub molette_zoom: bool,
    /// Volet de droite ouvert, et son onglet pour chaque type de fichier
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub volet: bool,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub volet_onglet: std::collections::BTreeMap<String, String>,
}

/// Raccourcis réglables du lecteur (Réglages › Raccourcis) : (identifiant, nom, défaut).
/// Les touches de structure restent fixes : flèches, Début, Fin, PgPréc / PgSuiv, Échap, Entrée,
/// Ctrl+Tab, Ctrl+K, F1, F11, Ctrl+S, + − 0 1, K et [ ] (doublons de Espace, I et O).
pub fn raccourcis_lecteur(s: &Settings) -> Vec<socle::ui::raccourcis::Entree> {
    use egui::{Key as K, Modifiers as M};
    use socle::ui::raccourcis::{Entree, Raccourci};
    let maj = M::SHIFT;
    let ctrl_maj = M { shift: true, ..M::COMMAND };
    let defauts: [(&str, &str, M, K); 30] = [
        ("table", tr!("Atelier"), M::NONE, K::T),
        ("volet", tr!("Volet"), M::NONE, K::P),
        ("epuree", tr!("Vue épurée"), M::NONE, K::Tab),
        ("plein", tr!("Plein écran"), M::NONE, K::F),
        ("ouvrir", tr!("Ouvrir…"), M::COMMAND, K::O),
        ("fermer", tr!("Fermer l'onglet"), M::COMMAND, K::W),
        ("rouvrir", tr!("Rouvrir l'onglet fermé"), ctrl_maj, K::T),
        ("annuler", tr!("Annuler"), M::COMMAND, K::Z),
        ("supprimer", tr!("Supprimer"), M::NONE, K::Delete),
        ("renommer", tr!("Renommer…"), M::NONE, K::F2),
        ("montrer", info_montrer(), ctrl_maj, K::E),
        ("chemin", tr!("Copier le chemin"), ctrl_maj, K::C),
        ("comparer", tr!("Comparer"), M::NONE, K::M),
        ("lecture", tr!("Lecture / pause"), M::NONE, K::Space),
        ("recul10", tr!("−10 s"), M::NONE, K::J),
        ("avance10", tr!("+10 s"), M::NONE, K::L),
        ("imgprec", tr!("Image vidéo précédente"), M::NONE, K::Comma),
        ("imgsuiv", tr!("Image vidéo suivante"), M::NONE, K::Period),
        ("debut", tr!("Début ici"), M::NONE, K::I),
        ("fin", tr!("Fin ici"), M::NONE, K::O),
        ("toutgarder", tr!("Tout garder"), M::NONE, K::X),
        ("capture", tr!("Capturer l'image"), M::NONE, K::C),
        ("soustitres", tr!("Sous-titres"), M::NONE, K::V),
        ("stmoins", tr!("Sous-titres plus tôt"), M::NONE, K::G),
        ("stplus", tr!("Sous-titres plus tard"), M::NONE, K::H),
        ("fortsuiv", tr!("Point fort suivant"), M::NONE, K::N),
        ("fortprec", tr!("Point fort précédent"), maj, K::N),
        ("exporter", tr!("Exporter (±10 s)"), M::NONE, K::E),
        ("pivoterd", tr!("Pivoter à droite"), M::NONE, K::R),
        ("pivoterg", tr!("Pivoter à gauche"), maj, K::R),
    ];
    defauts
        .into_iter()
        .map(|(id, nom, m, k)| {
            let mut e = Entree::new(id, nom, Some(Raccourci::new(m, k)));
            if let Some(t) = s.raccourcis.get(id) {
                e.raccourci = Raccourci::lire(t);
            }
            e
        })
        .collect()
}

/// Identifiants des raccourcis réglables (chaînes statiques pour `keys`).
const ID_TOUCHES: [&str; 30] = [
    "volet", "rouvrir",
    "supprimer", "renommer", "montrer", "chemin", "comparer",
    "table", "epuree", "plein", "ouvrir", "fermer", "annuler", "lecture", "recul10", "avance10", "imgprec", "imgsuiv", "debut", "fin", "toutgarder", "capture",
    "soustitres", "stmoins", "stplus", "fortsuiv", "fortprec", "exporter", "pivoterd", "pivoterg",
];

/// « Afficher dans Files », ou dans l'Explorateur Windows si Files n'est pas là.
fn info_montrer() -> &'static str {
    if crate::fichier::files().is_some() { tr!("Afficher dans Files") } else { tr!("Voir dans le dossier") }
}

/// Accent des maquettes : ambre pour A (regarder) ; B (retoucher) passe au rouge tant que
/// l'utilisateur garde cet accent.
pub const ACCENT_A: u32 = 0xE8A33D;
pub const ACCENT_B: u32 = 0xE5533C;

fn nul(n: &u8) -> bool {
    *n == 0
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// Apparence par défaut du lecteur : A sur le fond d'écran net, avec un verre léger sous les textes
/// (teinte 0,45, flou 1) ; B (« table ») sur le même fond, flou, avec un verre plus fort.
pub fn apparence_lecteur() -> socle::theme::Apparence {
    use socle::theme::fond::{Cadrage, Fond, Source};
    let a = Fond { source: Source::FondWindows, flou: 0.0, voile: 0.32, verre: 0.45, exact: false, flou_verre: 1.0, cadrage: Cadrage::Remplir, ancre: [0.5, 0.5] };
    let b = Fond { flou: 0.3, voile: 0.18, verre: 0.55, exact: false, flou_verre: 1.0, ..a.clone() };
    let mut vues = std::collections::BTreeMap::new();
    vues.insert("table".to_string(), b);
    socle::theme::Apparence { fond: Some(a), vues, accent: socle::theme::ModeAccent::Perso(ACCENT_A), ..Default::default() }
}

/// Réglages illisibles ou en partie refusés : à dire à l'ouverture de la fenêtre.
static AVIS_REGLAGES: Mutex<Option<String>> = Mutex::new(None);

impl Settings {
    /// Réglages de l'utilisateur ; en mode discret (tests), ceux par défaut : une capture ne
    /// montre jamais ses fichiers récents.
    pub fn load() -> Settings {
        // LECTEUR_REGLAGES=<fichier> (essais) : réglages d'un fichier de test, jamais les vrais
        if crate::discret() {
            return std::env::var_os("LECTEUR_REGLAGES").and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        }
        let (s, lecture) = socle::settings::lire(crate::app_name());
        *AVIS_REGLAGES.lock().unwrap_or_else(|e| e.into_inner()) = lecture.message();
        s
    }
    /// Niveau sonore choisi : repris au prochain son, à la prochaine vidéo.
    fn retenir_volume(&mut self, p: &Player) {
        self.volume = Some(p.volume);
        self.volume_avant = (p.volume <= 0.001).then_some(p.avant);
    }
    pub fn save(&self) {
        if !crate::discret() {
            let _ = socle::settings::save(crate::app_name(), self);
        }
    }
}

// ---------------------------------------------------------------------------
// Onglets et vues

/// Largeur (pixels) des vignettes de pages PDF : en dessous, une page rendue va dans `mini`.
const MINI_PAGE: u32 = 96;

struct ImgV {
    /// D'où elle vient : décodée quand on la regarde (`demarrer`), libérée quand on s'en éloigne
    src: ImgSrc,
    img: Arc<image::RgbaImage>,
    orig: (u32, u32),
    tex: Option<TextureHandle>,
    dirty: bool,
    zoom: Option<f32>,
    /// Échelle affichée à la dernière image (départ du zoom quand l'image est ajustée)
    echelle: f32,
    crop: bool,
    crop_rect: Option<(Pos2, Pos2)>,
    /// Pour Annuler : l'image et l'animation d'avant chaque retouche (les 8 dernières)
    undo: Vec<(Arc<image::RgbaImage>, Arc<Anim>)>,
    /// Retouches depuis le fichier, rejouées sur chaque image d'un GIF animé à l'enregistrement
    history: Vec<Retouche>,
    /// Augmente à chaque retouche ou annulation ; `rev_sauve` : celle de la dernière copie faite
    rev: u32,
    rev_sauve: u32,
    /// Retouche calculée dans un fil, celles qui attendent leur tour, et l'enregistrement
    /// demandé pendant ce temps (`true` : remplacer l'original)
    calcul: Option<Receiver<Option<Retouchee>>>,
    attente: std::collections::VecDeque<Retouche>,
    enregistrer: Option<bool>,
    frames: usize,
    /// GIF animé : images + durée (s) ; textures créées au premier affichage.
    anim: Arc<Anim>,
    anim_tex: Vec<TextureHandle>,
    anim_t0: Instant,
    /// Chargement en arrière-plan : aperçu réduit d'abord, pleine définition ensuite
    pending: Option<Receiver<ImgMsg>>,
    /// Son fil, tant qu'il travaille en priorité basse
    fil: Option<std::thread::JoinHandle<()>>,
    /// Vrai quand `img` est en pleine définition (les modifications attendent ce moment)
    full: bool,
    /// Préparée d'avance sans succès : on n'insiste pas
    illisible: bool,
    /// Annule le décodage si l'onglet disparaît
    _load: crate::moments::CancelOnDrop,
    /// Image d'affichage déjà prête pour la texture (≤ 2560 px, préparée dans le fil),
    /// absente après une modification
    disp: Option<ColorImage>,
    /// Petite copie (≤ 480 px) : fond flou de A sous la photo
    fond_img: Option<Arc<image::RgbaImage>>,
    /// Date de prise de vue et appareil, pour « Infos »
    prise: Option<Box<crate::meta::Found>>,
    /// Très zoomée : la partie visible en pleine définition, et le dernier mouvement
    net: Option<comparer::Net>,
    geste: (Rect, Instant),
    /// Double-clic : le zoom suivant garde en place le point sous la souris
    ancrer: bool,
}

impl ImgV {
    /// Vue vide ; rien n'est lu avant `demarrer`.
    fn new(src: ImgSrc) -> ImgV {
        ImgV {
            src,
            orig: (0, 0),
            img: Arc::new(image::RgbaImage::new(1, 1)),
            tex: None,
            dirty: false,
            zoom: None,
            echelle: 1.0,
            crop: false,
            crop_rect: None,
            undo: Vec::new(),
            history: Vec::new(),
            rev: 0,
            rev_sauve: 0,
            calcul: None,
            attente: Default::default(),
            enregistrer: None,
            frames: 1,
            anim: Arc::default(),
            anim_tex: Vec::new(),
            anim_t0: Instant::now(),
            pending: None,
            fil: None,
            _load: crate::moments::CancelOnDrop(socle::Cancel::new()),
            full: false,
            illisible: false,
            disp: None,
            fond_img: None,
            prise: None,
            net: None,
            geste: (Rect::NOTHING, Instant::now()),
            ancrer: false,
        }
    }

    /// Lance le décodage dans un fil, s'il n'est ni fait ni en route. `avance` : image préparée
    /// d'avance, en priorité basse.
    fn demarrer(&mut self, wake: &Arc<dyn Fn() + Send + Sync>, avance: bool) {
        if !self.full && self.pending.is_none() {
            let cancel = socle::Cancel::new(); // décodage arrêté si la vue disparaît
            let (rx, fil) = spawn_image_load(self.src.clone(), wake.clone(), cancel.clone(), avance);
            (self.pending, self.fil) = (Some(rx), avance.then_some(fil));
            self._load = crate::moments::CancelOnDrop(cancel);
        } else if !avance && let Some(fil) = self.fil.take() {
            // préparée d'avance, et regardée avant d'être prête : elle passe devant
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::System::Threading::{SetThreadPriority, THREAD_PRIORITY_NORMAL};
            let _ = unsafe { SetThreadPriority(windows::Win32::Foundation::HANDLE(fil.as_raw_handle()), THREAD_PRIORITY_NORMAL) };
        }
    }

    fn charger(src: ImgSrc, wake: Arc<dyn Fn() + Send + Sync>) -> ImgV {
        let mut v = ImgV::new(src);
        v.demarrer(&wake, false);
        v
    }

    /// Rien de l'utilisateur n'est perdu si l'image est relue plus tard.
    fn intacte(&self) -> bool {
        self.history.is_empty() && self.undo.is_empty() && self.calcul.is_none() && self.attente.is_empty()
    }

    /// Mémoire tenue par l'image et ses copies (octets).
    fn poids(&self) -> usize {
        let px = |c: &ColorImage| c.pixels.len() * 4;
        self.img.as_raw().len() + self.disp.as_ref().map_or(0, px) * 2 + self.anim.iter().map(|a| px(&a.0)).sum::<usize>() * 2
    }

    /// Rend la mémoire d'une image intacte ; zoom, taille et fond restent.
    fn liberer(&mut self) {
        let (zoom, orig, fond) = (self.zoom, self.orig, self.fond_img.take());
        *self = ImgV::new(self.src.clone());
        (self.zoom, self.orig, self.fond_img) = (zoom, orig, fond);
    }

    /// Prend ce que le fil a déjà envoyé ; renvoie son erreur éventuelle.
    fn recevoir(&mut self) -> Option<String> {
        let mut err = None;
        let mut fini = false;
        if let Some(rx) = &self.pending {
            while let Ok(m) = rx.try_recv() {
                match m {
                    ImgMsg::Preview(ci, orig) => {
                        self.disp = Some(ci);
                        self.orig = orig;
                        self.dirty = true;
                    }
                    ImgMsg::Full(img, disp, anim) => {
                        self.orig = img.dimensions();
                        self.img = Arc::new(img);
                        // sans copie d'écran : l'aperçu déjà affiché est à la bonne taille
                        if let Some(d) = disp {
                            self.disp = Some(d);
                            self.dirty = true;
                        }
                        self.frames = anim.len().max(1);
                        self.anim = Arc::new(anim);
                        self.full = true;
                    }
                    ImgMsg::Fond(i, prise) => {
                        self.fond_img = Some(Arc::new(i));
                        self.prise = prise;
                        fini = true;
                    }
                    ImgMsg::Err(e) => err = Some(e),
                }
            }
        }
        if fini {
            self.pending = None;
        }
        err
    }

    /// Taille affichée : réelle une fois chargée (modifications comprises), d'origine pendant le chargement.
    fn dims(&self) -> (u32, u32) {
        if self.full { self.img.dimensions() } else { self.orig }
    }

    /// Calcule la retouche suivante dans un fil, s'il est libre.
    fn retoucher(&mut self, wake: &Arc<dyn Fn() + Send + Sync>) {
        if self.calcul.is_some() {
            return;
        }
        let Some(r) = self.attente.pop_front() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let (img, anim, wake) = (self.img.clone(), self.anim.clone(), wake.clone());
        std::thread::spawn(move || {
            let _ = tx.send(r.appliquer(&img).map(|i| {
                let anim = if anim.len() > 1 { r.animer(&anim) } else { Vec::new() };
                Retouchee { disp: display_copy(&i), img: i, anim, r }
            }));
            wake();
        });
        self.calcul = Some(rx);
    }

    /// Prend la retouche finie, s'il y en a une, et lance la suivante.
    fn retouche_finie(&mut self, wake: &Arc<dyn Fn() + Send + Sync>) {
        let Some(recu) = self.calcul.as_ref().map(|rx| rx.try_recv()) else { return };
        if matches!(recu, Err(std::sync::mpsc::TryRecvError::Empty)) {
            return;
        }
        self.calcul = None;
        if let Ok(Some(n)) = recu {
            self.undo.push((self.img.clone(), self.anim.clone()));
            // au plus 8 étapes et ~512 Mo d'images gardées pour Annuler (une photo 24 Mpx = 96 Mo)
            let poids = |u: &(Arc<image::RgbaImage>, Arc<Anim>)| u.0.as_raw().len() + u.1.iter().map(|a| a.0.pixels.len() * 4).sum::<usize>();
            while self.undo.len() > 8 || (self.undo.len() > 1 && self.undo.iter().map(poids).sum::<usize>() > 512 << 20) {
                self.undo.remove(0);
            }
            self.remplacer(Arc::new(n.img), Arc::new(n.anim), n.disp);
            self.history.push(n.r);
            self.zoom = None;
        }
        self.retoucher(wake);
    }

    /// Nouvelle image après une retouche ou son annulation.
    fn remplacer(&mut self, img: Arc<image::RgbaImage>, anim: Arc<Anim>, disp: ColorImage) {
        self.disp = Some(disp);
        (self.img, self.anim) = (img, anim);
        self.anim_tex.clear();
        self.net = None;
        self.dirty = true;
        self.rev += 1;
    }
}

/// Résultat d'une retouche calculée dans un fil.
struct Retouchee {
    r: Retouche,
    img: image::RgbaImage,
    disp: ColorImage,
    anim: Anim,
}

enum ImgMsg {
    Preview(ColorImage, (u32, u32)),
    /// Pleine définition, et sa copie d'écran si aucun aperçu n'est parti avant
    Full(image::RgbaImage, Option<ColorImage>, Anim),
    /// petite copie pour le fond de A, et date et appareil (EXIF), envoyés après l'image (ne la
    /// retardent pas)
    Fond(image::RgbaImage, Option<Box<crate::meta::Found>>),
    Err(String),
}

/// Image prête pour une texture, réduite à 2560 px au plus (préparée hors du fil d'affichage).
fn display_copy(img: &image::RgbaImage) -> ColorImage {
    let m = img.width().max(img.height());
    if m > 2560 {
        let k = 2560.0 / m as f32;
        let r = image::imageops::resize(img, ((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle);
        ColorImage::from_rgba_unmultiplied([r.width() as usize, r.height() as usize], r.as_raw())
    } else {
        ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
    }
}

/// D'où vient une image : un fichier, ou une page d'un CBZ (archive, nom dans l'archive).
#[derive(Clone)]
enum ImgSrc {
    Fichier(PathBuf),
    Page(PathBuf, String),
}

/// Contenu d'une archive, lu dans un fil.
enum Archive {
    Zip(Vec<crate::archive::Entree>),
    Cbz(Vec<String>),
}

/// Pages d'un CBZ : celle affichée, et la suivante déjà décodée.
struct CbzV {
    pages: Vec<String>,
    page: usize,
    img: ImgV,
    suivante: Option<(usize, ImgV)>,
}

impl CbzV {
    /// Va à la page `n` (bornée) : tout de suite si elle est déjà prête.
    fn aller(&mut self, archive: &Path, n: usize, wake: &Arc<dyn Fn() + Send + Sync>) {
        let n = n.min(self.pages.len().saturating_sub(1));
        if n == self.page {
            return;
        }
        self.page = n;
        self.img = match self.suivante.take() {
            Some((i, v)) if i == n => v,
            _ => ImgV::charger(ImgSrc::Page(archive.to_path_buf(), self.pages[n].clone()), wake.clone()),
        };
    }
}

/// Décode une image dans un fil : aperçu rapide (gros JPEG), puis pleine définition
/// et copie réduite pour l'écran.
fn spawn_image_load(src: ImgSrc, wake: Arc<dyn Fn() + Send + Sync>, cancel: socle::Cancel, avance: bool) -> (Receiver<ImgMsg>, std::thread::JoinHandle<()>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let fil = std::thread::spawn(move || {
        if avance {
            priorite_basse();
        }
        let mut apercu = false;
        let (path, page) = match src {
            ImgSrc::Fichier(p) => (p, None),
            ImgSrc::Page(p, n) => (p, Some(n)),
        };
        let ext = kind::ext(&path);
        let big = page.is_none() && std::fs::metadata(&path).map(|m| m.len() > 300_000).unwrap_or(false);
        if big && matches!(ext.as_str(), "jpg" | "jpeg" | "jfif" | "heic" | "heif" | "avif" | "tif" | "tiff")
            && let Ok((img, orig)) = crate::wic::decode_scaled(&path.to_string_lossy(), 2560)
                && orig.0.max(orig.1) > 2560 {
                    let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    let _ = tx.send(ImgMsg::Preview(ci, orig));
                    apercu = true;
                    wake();
                }
        if cancel.is_cancelled() {
            return;
        }
        let lue = match &page {
            Some(n) => crate::archive::page(&path, n),
            None => crate::wic::open_any_with(&path, &cancel),
        };
        match lue {
            Ok(img) => {
                let disp = (!apercu).then(|| display_copy(&img));
                let anim = if ext == "gif" { load_gif(&path) } else { Vec::new() };
                let k = 480.0 / img.width().max(img.height()).max(1) as f32;
                let (w, h) = (((img.width() as f32 * k.min(1.0)) as u32).max(1), ((img.height() as f32 * k.min(1.0)) as u32).max(1));
                let petite = if k < 1.0 { Some(image::imageops::thumbnail(&img, w, h)) } else { None };
                let petite = petite.unwrap_or_else(|| img.clone());
                let _ = tx.send(ImgMsg::Full(img, disp, anim));
                wake();
                let lisible = page.is_none() && matches!(ext.as_str(), "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "webp") && std::fs::metadata(&path).is_ok_and(|m| m.len() < 100 << 20);
                let prise = lisible.then(|| std::fs::read(&path).ok().and_then(|b| crate::meta::analyse(&b).ok())).flatten();
                let _ = tx.send(ImgMsg::Fond(petite, prise.map(Box::new)));
            }
            Err(e) => {
                let _ = tx.send(ImgMsg::Err(e));
            }
        }
        wake();
    });
    (rx, fil)
}

struct TxtV {
    text: String,
    saved: String,
    lang: String,
    wrap: bool,
    /// Encodage et fins de ligne d'origine, remis tels quels à l'enregistrement
    enc: crate::textdoc::Enc,
    eol: crate::textdoc::Eol,
    /// Taille et date du fichier à l'ouverture (ou au dernier enregistrement)
    stamp: Option<crate::textdoc::Stamp>,
    truncated: bool,
    ed: crate::editor::EditState,
}

struct PdfV {
    w: PdfWorker,
    pages: u32,
    sizes: Vec<(f32, f32)>,
    tex: HashMap<u32, (u32, TextureHandle)>,
    /// Pages demandées au fil ; `demandes` : celles de l'image en cours, envoyées ensemble
    pending: HashSet<(u32, u32)>,
    demandes: Vec<(u32, u32)>,
    page: u32,
    zoom: f32,
    err: Option<String>,
    scroll_to: Option<u32>,
    /// Texte des pages (extrait à la demande) et recherche
    texts: Option<Vec<String>>,
    texts_rx: Option<Receiver<Result<Vec<String>, String>>>,
    find_open: bool,
    find: String,
    find_hit: usize,
    focus_find: bool,
    /// Autocomplétion du champ de recherche
    sac: crate::editor::SearchAc,
    /// Page dont copier le texte dès qu'il est extrait (fil)
    copy_page: Option<u32>,
    /// Sommaire : affiché ?, lecture en cours (fil), contenu (niveau, titre, page)
    som_open: bool,
    som_rx: Option<Receiver<Vec<(usize, String, u32)>>>,
    som: Option<Vec<(usize, String, u32)>>,
    /// Deux pages côte à côte (la couverture seule), teinte de lecture : suivent les réglages
    double: bool,
    teinte: u8,
    /// Vignettes des pages (bande de A), rendues petites par le même fil
    mini: HashMap<u32, TextureHandle>,
    /// Première vignette visible : on garde celles d'autour
    mini_vu: u32,
}

impl PdfV {
    /// Demande la page `i` en `largeur` pixels, si ce n'est déjà fait.
    fn demander(&mut self, i: u32, largeur: u32) {
        if self.pending.insert((i, largeur)) {
            self.demandes.push((i, largeur));
        }
    }

    /// Envoie les demandes de cette image, dans l'ordre où elles ont été faites (de haut en bas).
    fn envoyer(&mut self) {
        if !self.demandes.is_empty() {
            let _ = self.w.req.send(std::mem::take(&mut self.demandes));
        }
    }

    /// Pages affichées ensemble avec la page `i` : seule, ou couverture puis 2-3, 4-5…
    fn ligne(&self, i: u32) -> (u32, u32) {
        if !self.double || i == 0 {
            return (i, i);
        }
        let a = (i - 1) / 2 * 2 + 1;
        (a, (a + 1).min(self.pages.saturating_sub(1)))
    }
    /// Va à la page (ou à la double page) suivante ou précédente.
    fn tourner(&mut self, avant: bool) {
        let (a, b) = self.ligne(self.page);
        self.scroll_to = Some(if avant { (b + 1).min(self.pages.saturating_sub(1)) } else { a.saturating_sub(1) });
    }
}

struct MedV {
    p: Option<Player>,
    /// Pistes audio, lues une fois le fichier ouvert (vide : pas encore lues, ou une seule)
    pistes: Vec<crate::media::Piste>,
    pistes_lues: bool,
    /// Pistes de sous-titres intégrées (flux, langue), cherchées dans un fil ; celle affichée, et
    /// ses répliques en cours de lecture. `st_fichier` : le .srt remplacé, pour pouvoir y revenir.
    st_pistes: Vec<(u64, String)>,
    st_rx: Option<Receiver<Vec<(u64, String)>>>,
    st_choix: Option<u64>,
    st_lu: Option<(Receiver<crate::subs::Cue>, crate::moments::CancelOnDrop)>,
    st_fichier: Option<(String, Vec<crate::subs::Cue>)>,
    err: Option<String>,
    peaks: Option<Vec<f32>>,
    peaks_rx: Option<Receiver<Vec<f32>>>,
    restore: Option<f64>,
    autoplay: bool,
    /// Vignettes de la frise de montage (remplies en arrière-plan)
    thumbs: Vec<Option<TextureHandle>>,
    thumbs_rx: Option<Receiver<(usize, image::RgbaImage)>>,
    thumbs_started: bool,
    loop_sel: bool,
    /// Dernière image vidéo (taille d'affichage), rectangle d'affichage (points), taille voulue (pixels)
    frame: Option<(u32, u32, Vec<u32>)>,
    vrect: Option<Rect>,
    want: (u32, u32),
    /// Sous-fenêtre où la carte graphique affiche la vidéo
    vw: Option<crate::vidwin::VideoWindow>,
    /// Sous-titres (nom du fichier, répliques), affichés ?, décalage (s), zone à l'écran
    subs: Option<(String, Vec<crate::subs::Cue>)>,
    subs_on: bool,
    sub_offset: f64,
    sub_rect: Option<Rect>,
    /// L1 : recherche d'une phrase dans les sous-titres (Ctrl+F) : barre ouverte, saisie,
    /// instants trouvés (recalculés quand la saisie change), autocomplétion
    sfind_open: bool,
    sfind: String,
    sfind_hits: Vec<f64>,
    sfind_last: String,
    sfind_focus: bool,
    sac: crate::editor::SearchAc,
    /// L2 : points forts (montées du son) calculés en arrière-plan, annulés à la fermeture
    moments: Option<Vec<crate::moments::Moment>>,
    moments_rx: Option<Receiver<Vec<crate::moments::Moment>>>,
    moments_job: Option<crate::moments::CancelOnDrop>,
    /// Annule le calcul de la forme d'onde si l'onglet se ferme
    _peaks_job: crate::moments::CancelOnDrop,
    /// Une image de la vidéo (vignette) : fond flou de A autour de la vidéo
    fond_img: Option<Arc<image::RgbaImage>>,
    /// Affichage GPU direct en pause : l'image arrêtée, décodée dans un fil, remplace la
    /// sous-fenêtre vidéo (l'interface de A se pose alors dessus sans découpe). (instant, w, h, pixels)
    still: Option<(f64, u32, u32, Vec<u32>)>,
    still_job: Option<(f64, (u32, u32), Receiver<(u32, u32, Vec<u32>)>)>,
}

enum View {
    Image(Box<ImgV>),
    Text(Box<TxtV>),
    Pdf(Box<PdfV>),
    Docx(Box<word::DocV>),
    /// Document Word en cours de lecture (fil)
    DocxLoading(Receiver<Result<word::DocV, String>>),
    Media(Box<MedV>),
    /// Archive en cours de lecture (fil)
    Attente(Receiver<Result<Archive, String>>),
    Zip(Vec<crate::archive::Entree>),
    Cbz(Box<CbzV>),
    Error(String),
}

struct Tab {
    id: u64,
    path: PathBuf,
    kind: Kind,
    size: u64,
    modified: Option<std::time::SystemTime>,
    view: View,
    sel: (Option<f64>, Option<f64>),
    /// Fermeture refusée une fois : la suivante passe (dans les 10 s)
    confirm_close: Option<Instant>,
    /// Numéro de la dernière image où l'onglet était affiché (les plus anciens rendent leur mémoire)
    vu: u64,
}

/// Fichiers voisins d'un dossier, gardés tant que sa date ne change pas.
struct ListeDossier {
    dossier: PathBuf,
    date: Option<std::time::SystemTime>,
    fichiers: Arc<Vec<PathBuf>>,
}

impl Tab {
    fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    fn dirty(&self) -> bool {
        match &self.view {
            View::Text(t) => t.text != t.saved,
            View::Image(i) => i.calcul.is_some() || !i.history.is_empty() && i.rev != i.rev_sauve,
            _ => false,
        }
    }
    fn range(&self) -> Option<(f64, f64)> {
        match self.sel {
            (Some(a), Some(b)) if b > a => Some((a, b)),
            _ => None,
        }
    }
    fn player(&mut self) -> Option<&mut Player> {
        match &mut self.view {
            View::Media(m) => m.p.as_mut(),
            _ => None,
        }
    }
}

/// Format de l'extrait (bouton à côté de « Extraire ») : copie sans réencodage (MP3, vidéo),
/// coupe à l'image près (vidéo), ou conversion de la plage vers un format.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Extrait {
    Copie,
    Precis,
    Vers(Target),
}

struct Job {
    label: String,
    progress: Arc<AtomicU32>,
    done: Arc<Mutex<Option<Result<Vec<PathBuf>, String>>>>,
    /// Demande d'arrêt, vue au prochain pas du travail
    arret: Arc<AtomicBool>,
    apres: Apres,
}

impl Job {
    /// Enregistre l'image de cet onglet.
    fn concerne(&self, onglet: u64) -> bool {
        matches!(self.apres, Apres::Copie(i, _) | Apres::Original(i, ..) if i == onglet)
    }
}

/// Suite à donner à un travail fini.
#[derive(Clone, Copy, PartialEq)]
enum Apres {
    /// Montrer les fichiers produits
    Sortie,
    /// Image enregistrée à côté : (onglet, état enregistré)
    Copie(u64, u32),
    /// Original remplacé : (onglet, état enregistré, nombre de retouches écrites)
    Original(u64, u32, usize),
}

/// Un avertissement ne vaut confirmation que pendant 10 s.
fn averti(t: Option<Instant>) -> bool {
    t.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(10))
}

pub struct App {
    pub s: Settings,
    pub pal: Palette,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    pub panels: bool,
    pub want_fullscreen: Option<bool>,
    pub fullscreen: bool,
    /// Habillage du socle : thème, fond, verre, accent, onglet Apparence
    pub hab: Habillage,
    /// B « Table » (retoucher, convertir, planche contact) ; sinon A « Onde » (regarder)
    pub table: bool,
    /// Fenêtre Réglages (Apparence + lecteur) ouverte
    reglages: bool,
    /// Taille de la fenêtre en pixels (préparation du fond tiré du contenu), et dernier changement
    pub px: (u32, u32),
    px_vu: ((u32, u32), Instant),
    /// Fond tiré du contenu (image, vidéo) : clé du fond imposé, travail en cours
    fond_cle: Option<FondCle>,
    fond_rx: Option<(FondCle, Receiver<socle::theme::fond::Calques>, socle::Cancel)>,
    /// Vignettes du dossier (bande de A, planche contact de B)
    planche: Option<table::Planche>,
    /// Listes des derniers dossiers regardés (un par onglet affiché, 4 au plus)
    listes: Vec<ListeDossier>,
    /// Images prêtes d'avance : la suivante (dans le dernier sens choisi) et celle qu'on vient de
    /// quitter, avec la taille et la date du fichier au moment de la lecture
    avance: Vec<(PathBuf, Option<crate::textdoc::Stamp>, Box<ImgV>)>,
    sens: i32,
    /// Tailles des fichiers voisins (liste du dossier)
    tailles: HashMap<PathBuf, u64>,
    /// Proportion du rognage (index dans `table::RATIOS`)
    ratio: usize,
    extrait: Extrait,
    target: Option<Target>,
    opts: Opts,
    batch: bool,
    /// Conversions, coupes, captures et enregistrements en cours (fils)
    jobs: Vec<Job>,
    last_out: Vec<PathBuf>,
    /// Messages éphémères (socle) : dans la barre d'état, ou en bulle en vue épurée
    pub(crate) toasts: socle::ui::Toasts,
    pub drag_out: Option<Vec<PathBuf>>,
    pub drop_hover: bool,
    wake: Arc<dyn Fn() + Send + Sync>,
    last_move: Instant,
    pub title: String,
    /// Compteur d'images vidéo nouvelles (mesure de fluidité)
    pub video_frames: u64,
    /// Fenêtre principale (parent des sous-fenêtres vidéo)
    pub parent_hwnd: Option<isize>,
    /// Zones d'interface posées sur la vidéo (barre du haut, toasts, menus), en points
    occl: Vec<Rect>,
    /// Zones sur fond opaque (éditeur, page Word) : leur texte n'est pas détouré
    pub nets: Vec<Rect>,
    /// Commandes de A affichées à la dernière image (une vidéo en lecture les cache)
    chrome: bool,
    /// Hauteur de la barre du bas : les messages s'affichent au-dessus
    marge_bas: f32,
    /// Images dessinées (la 1re ne lit pas le dossier : liste et bande arrivent à la 2e)
    dessins: u64,
    /// Raccourcis réglables (rebâtis quand la langue ou les réglages changent)
    pub(crate) touches: Vec<socle::ui::raccourcis::Entree>,
    touches_cle: (&'static str, std::collections::BTreeMap<String, String>),
    /// Mises à jour (socle) : recherche, bloc des réglages, pastille, bandeau
    maj: socle::ui::maj::MiseAJour,
    /// Garde Copper : l'appli ne doit pas être fermée (texte non enregistré, conversion)
    occupe: Option<socle::copper::Occupe>,
    /// Fenêtres « Supprimer les infos » et « Convertir un dossier »
    infos: Option<dialogues::InfosDlg>,
    lot: Option<dialogues::LotDlg>,
    modale_test: bool,
    /// Chemin de l'exe au démarrage (avant son éventuel renommage par une mise à jour)
    exe: Option<PathBuf>,
    /// Demande de fermeture (après installation d'une mise à jour)
    pub want_exit: bool,
    /// Fermeture de la fenêtre déjà refusée une fois à cause de modifications non enregistrées
    quit_warned: Option<Instant>,
    last_disk_check: Instant,
    /// Corbeille, renommage ou leur annulation en cours (fil), et la dernière action annulable
    fich: Option<(fichiers::Op, Receiver<Result<PathBuf, String>>)>,
    annulable: Option<fichiers::Op>,
    /// Comparaison de deux images ouverte
    cmp: Option<comparer::Comparer>,
    /// Fenêtre « Renommer » ouverte
    renommer: Option<fichiers::Renommer>,
    /// Aperçu rapide en cours (Espace dans l'Explorateur) : Échap le referme
    preview: Option<Preview>,
    /// Fichiers des derniers onglets fermés (Ctrl+Maj+T)
    fermes: Vec<PathBuf>,
    /// Image en cours de copie dans le presse-papiers (fil)
    copie: Option<Receiver<bool>>,
    /// Fenêtre gardée au-dessus des autres, et la demande de changement
    pub dessus: bool,
    pub want_dessus: Option<bool>,
    /// Récents encore présents sur le disque, vérifiés dans un fil
    accueil: Option<ui::Accueil>,
    /// Palette de commandes Ctrl+K et aide F1 (socle)
    palette: socle::ui::Palette,
    help_open: bool,
    /// Instance dédiée à l'aperçu (lancée par --apercu) : un seul fichier à la fois
    pub preview_only: bool,
    /// Une vidéo a été ouverte : le pilote graphique est chargé dans le processus (≈ 90 Mo
    /// que Windows ne rend jamais) → l'instance d'aperçu se recycle en se cachant.
    pub video_used: bool,
    /// Aperçu refermé : masquer la fenêtre (plus d'onglet) ou la réduire ; l'instance reste prête
    pub want_hide: bool,
    /// Écriture différée des réglages (2 s après un changement, sur un fil), et dernier état écrit
    saver: socle::settings::Saver,
    saved: Settings,
}

/// État à rétablir quand l'aperçu rapide se ferme.
/// Fond imposé : onglet, taille de la fenêtre, thème.
#[derive(Clone, Copy, PartialEq, Debug)]
struct FondCle {
    tab: u64,
    /// image utilisée (une vignette plus représentative peut remplacer la première)
    img: usize,
    w: u32,
    h: u32,
    sombre: bool,
}

struct Preview {
    path: PathBuf,
    /// Faux si le fichier était déjà ouvert : Échap ne ferme alors pas son onglet
    own_tab: bool,
    prev_active: usize,
    prev_panels: bool,
    /// La fenêtre était cachée ou réduite avant l'aperçu : elle le redevient
    hide_after: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, mut s: Settings) -> App {
        // Gras pour les titres (Word, Markdown, sous-titres) ; pas d'emoji (13 Mo de RAM).
        // Segoe UI Black pour les titres et compteurs d'affiche de A.
        theme::install_fonts_with(ctx, theme::FontOptions { bold: true, ..Default::default() });
        if !crate::discret() {
            std::thread::spawn(|| {
                crate::moments::prune_cache();
                table::cache_vignettes().prune(100 << 20);
            });
        }
        // Ancien bouton soleil / lune : « sombre » devient le thème choisi ; « clair » était le
        // défaut, il laisse le thème suivre Windows.
        if s.dark.take() == Some(true) {
            s.apparence.get_or_insert_with(apparence_lecteur).theme.get_or_insert(socle::theme::ModeTheme::Sombre);
        }
        // Anciens réglages de mise à jour (avant la v0.13) : repris une fois
        if std::mem::take(&mut s.no_auto_update) {
            s.maj.auto = false;
        }
        if s.maj.derniere == 0 {
            s.maj.derniere = std::mem::take(&mut s.last_update_check);
        }
        s.last_update_check = 0;
        let mut app = s.apparence.clone().unwrap_or_else(apparence_lecteur);
        crate::fond_de_test(&mut app);
        let mut hab = Habillage::new(ctx, socle::theme::identite::LECTEUR, app, theme::system_dark(ctx));
        if crate::app_name() == "lecteur-universel" {
            hab.set_dossier_cache("LecteurUniversel"); // ancien nom gardé pour cette session
        }
        if crate::discret() {
            // règle n° 0 : rien dans les vrais dossiers (fonds, thèmes partagés, niveau du Centre)
            if std::env::var_os("SOCLE_RENOMMAGE").is_none() {
                hab.set_dossier_cache("ViewerTest");
            }
            let tmp = std::env::temp_dir().join("ViewerTest");
            // LECTEUR_SOCLE : dossier d'essai pour les thèmes partagés (copie, jamais le vrai)
            hab.set_dossier_socle(std::env::var_os("LECTEUR_SOCLE").map(PathBuf::from).unwrap_or_else(|| tmp.join("Socle")));
            hab.set_fichier_centre(tmp.join("niveau-ecran.txt"));
        }
        let pal = *hab.palette();
        let c2 = ctx.clone();
        App {
            hab,
            table: false,
            reglages: false,
            px: (1280, 800),
            px_vu: ((1280, 800), Instant::now()),
            fond_cle: None,
            fond_rx: None,
            planche: None,
            listes: Vec::new(),
            avance: Vec::new(),
            sens: 1,
            tailles: HashMap::new(),
            ratio: 0,
            extrait: Extrait::Copie,
            panels: true,
            pal,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            want_fullscreen: None,
            fullscreen: false,
            target: None,
            opts: Opts::default(),
            batch: false,
            jobs: Vec::new(),
            last_out: Vec::new(),
            toasts: socle::ui::Toasts::default(),
            drag_out: None,
            drop_hover: false,
            wake: Arc::new(move || c2.request_repaint()),
            last_move: Instant::now(),
            video_frames: 0,
            parent_hwnd: None,
            occl: Vec::new(),
            nets: Vec::new(),
            chrome: true,
            marge_bas: 0.0,
            dessins: 0,
            touches: Vec::new(),
            touches_cle: ("", std::collections::BTreeMap::new()),
            maj: socle::ui::maj::MiseAJour::new(crate::update::updater(), s.maj.clone()),
            occupe: None,
            infos: None,
            lot: None,
            modale_test: false,
            exe: std::env::current_exe().ok(),
            want_exit: false,
            quit_warned: None,
            last_disk_check: Instant::now(),
            fich: None,
            annulable: None,
            renommer: None,
            cmp: None,
            preview: None,
            fermes: Vec::new(),
            copie: None,
            dessus: false,
            want_dessus: None,
            accueil: None,
            palette: { let mut pl = socle::ui::Palette::default(); pl.recent = s.palette_recent.clone(); pl },
            help_open: false,
            preview_only: false,
            video_used: false,
            want_hide: false,
            // écrit 300 ms après le dernier changement, au plus tard 2 s après le premier
            saver: socle::settings::Saver::debounced(std::time::Duration::from_millis(300), std::time::Duration::from_secs(2)),
            saved: s.clone(),
            title: "Viewer".into(),
            s,
        }
    }

    /// Copper (« Tout mettre à jour ») ne ferme pas l'appli tant qu'un texte est modifié et non
    /// enregistré, ou qu'une conversion tourne.
    pub fn occupe_copper(&mut self) {
        let occupe = self.travaille() || self.tabs.iter().any(|t| t.dirty());
        if occupe != self.occupe.is_some() {
            self.occupe = occupe.then(socle::copper::Occupe::nouveau);
        }
    }

    /// Fichiers ouverts, pour `<exe>.reprise` (Copper rouvre l'appli avec eux).
    pub fn chemins_ouverts(&self) -> Vec<PathBuf> {
        self.tabs.iter().map(|t| t.path.clone()).filter(|p| p.is_file()).collect()
    }

    /// Réglages de test (captures automatiques) : LECTEUR_DARK=0|1, LECTEUR_TABLE (mode B),
    /// LECTEUR_SCENE=crop|reglages|palette|conversion.
    pub fn test_env(&mut self, ctx: &egui::Context) {
        // LECTEUR_IMPORT=<thème.json> : importe un thème comme le bouton des réglages ; le message
        // est écrit dans <LECTEUR_SHOT>.import.txt
        if let Some(f) = std::env::var_os("LECTEUR_IMPORT") {
            let r = self.hab.importer_theme(ctx, Path::new(&f));
            if let Some(s) = std::env::var_os("LECTEUR_SHOT") {
                let _ = std::fs::write(format!("{}.import.txt", s.to_string_lossy()), format!("{r:?}"));
            }
        }
        if let Ok(d) = std::env::var("LECTEUR_DARK") {
            self.hab.set_mode_theme(ctx, if d == "1" { socle::theme::ModeTheme::Sombre } else { socle::theme::ModeTheme::Clair });
            let _ = self.hab.modifie();
        }
        if std::env::var_os("LECTEUR_TABLE").is_some() {
            self.set_table(true);
        }
        match std::env::var("LECTEUR_SCENE").as_deref() {
            Ok("crop") => {
                self.set_table(true);
                if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.crop = true;
                }
                self.ratio = 3;
            }
            Ok("reglages") => self.reglages = true,
            Ok("palette") => self.palette.open(),
            Ok("conversion") => self.start_job("→ MP4".into(), |pr| {
                loop {
                    pr(0.42);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }),
            _ => {}
        }
    }

    /// Après la 1re image : Segoe UI Black pour les titres d'affiche (lue sur disque à ce moment).
    pub fn installer_affiche(&self, ctx: &egui::Context) {
        if !ui::AFFICHE.load(Ordering::Relaxed) && theme::install_display(ctx) {
            ui::AFFICHE.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    }

    /// La fenêtre Réglages est ouverte (une image déposée y devient le fond, pas un onglet).
    pub fn reglages_ouverts(&self) -> bool {
        self.reglages
    }

    /// Passe en B « Table » (retoucher) ou revient en A « Onde » (regarder).
    pub fn set_table(&mut self, on: bool) {
        self.table = on;
        self.hab.vue(if on { "table" } else { "" });
    }

    /// Image vidéo à recopier dans la fenêtre : (rectangle en points, largeur, hauteur, pixels).
    /// En affichage direct (GPU), pixels vides : la zone est seulement laissée libre.
    pub fn video_blit(&self) -> Option<(Rect, u32, u32, &[u32])> {
        match &self.tabs.get(self.active)?.view {
            View::Media(m) => {
                let r = m.vrect?;
                if m.p.as_ref().is_some_and(|p| p.hw_render) {
                    return Some(match &m.still {
                        Some((_, w, h, px)) => (r, *w, *h, px.as_slice()),
                        None => (r, 0, 0, &[]),
                    });
                }
                let (w, h, px) = m.frame.as_ref()?;
                Some((r, *w, *h, px.as_slice()))
            }
            _ => None,
        }
    }

    /// Statistiques de l'onglet vidéo actif : (affichage direct ?, images affichées, abandonnées).
    pub fn video_stats(&self) -> Option<(bool, u64, u64)> {
        match &self.tabs.get(self.active)?.view {
            View::Media(m) => m.p.as_ref().map(|p| {
                let (r, d) = p.stats();
                (p.hw_render, r, d)
            }),
            _ => None,
        }
    }

    /// Place / masque les sous-fenêtres vidéo (après chaque image d'interface).
    pub fn sync_video(&mut self, ppp: f32) {
        let px = |r: &Rect| ((r.left() * ppp).round() as i32, (r.top() * ppp).round() as i32, (r.width() * ppp).round() as i32, (r.height() * ppp).round() as i32);
        let cuts: Vec<(i32, i32, i32, i32)> = self.occl.iter().map(px).collect();
        let active = self.active;
        let hide_all = self.drop_hover;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let View::Media(m) = &mut t.view {
                let Some(vw) = m.vw.as_mut() else { continue };
                match (i == active && !hide_all && m.still.is_none(), m.vrect) {
                    (true, Some(r)) => {
                        let r = px(&r);
                        let mut cuts = cuts.clone();
                        if let Some(sr) = m.sub_rect {
                            cuts.push(px(&sr));
                        }
                        if vw.place(r, &cuts)
                            && let Some(p) = &m.p {
                                p.set_output(r.2, r.3);
                            }
                    }
                    _ => vw.hide(),
                }
            }
        }
    }

    /// Captures : une conversion (ou un autre travail de fond) est en cours.
    #[cfg(feature = "capture")]
    pub fn travail_en_cours(&self) -> bool {
        self.busy()
    }

    /// État de l'onglet actif (mode test) : type + détails, ou ERREUR.
    pub fn status_line(&self) -> String {
        let s = self.status_tab();
        if std::env::var_os("LECTEUR_SOCLE").is_some() {
            let a = self.hab.palette().accent;
            return format!("{s} | accent={:02X}{:02X}{:02X} arrondi={} fond={:?} aspect_recu={}", a.r(), a.g(), a.b(), self.hab.arrondi(), self.hab.fond_affiche().source, self.hab.apparence.aspect.is_some());
        }
        s
    }

    fn status_tab(&self) -> String {
        let Some(t) = self.tabs.get(self.active) else { return "accueil".into() };
        let d = match &t.view {
            View::Error(e) => return format!("ERREUR {e}"),
            View::Image(v) => format!("{}x{} images={}{} zoom={:?}", v.dims().0, v.dims().1, v.frames, if v.full { "" } else { " (chargement)" }, v.zoom),
            View::Text(v) => format!("{} lignes", v.text.lines().count()),
            View::Docx(d) => format!("{} blocs", d.blocs.len()),
            View::DocxLoading(_) | View::Attente(_) => "lecture".into(),
            View::Zip(z) => format!("{} entrées", z.len()),
            View::Cbz(v) => format!("page {}/{} {}x{}", v.page + 1, v.pages.len(), v.img.dims().0, v.img.dims().1),
            View::Pdf(v) => match &v.err {
                Some(e) => return format!("ERREUR {e}"),
                None => format!("{} pages, {} rendues", v.pages, v.tex.len()),
            },
            View::Media(m) => match (&m.err, &m.p) {
                (Some(e), _) => return format!("ERREUR {e}"),
                (None, Some(p)) => format!(
                    "durée {:.1}s video={} {}x{} t={:.1} image={} gpu={} arret={} vrect={:?} lecture={}",
                    p.duration,
                    p.has_video,
                    p.size.0,
                    p.size.1,
                    p.time(),
                    m.frame.is_some(),
                    p.hw_render,
                    m.still.is_some(),
                    m.vrect.map(|r| (r.left().round(), r.top().round(), r.right().round(), r.bottom().round())),
                    p.playing()
                ),
                _ => "ERREUR pas de lecteur".into(),
            },
        };
        format!("OK {} {d}", kind::label(t.kind))
    }

    fn say(&mut self, msg: impl Into<String>, err: bool) {
        if err {
            self.toasts.error(msg);
        } else {
            self.toasts.ok(msg);
        }
    }

    // ---------- Ouverture ----------

    pub fn open_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if let Some(m) = AVIS_REGLAGES.lock().ok().and_then(|mut a| a.take()) {
            self.toasts.error(m);
        }
        for p in paths {
            let p = std::path::absolute(&p).map(|a| PathBuf::from(a.to_string_lossy().replace('/', "\\"))).unwrap_or(p);
            if p.is_dir() {
                // un dossier glissé (ou donné en argument) : conversion de tout son contenu
                self.ouvrir_lot(p);
                continue;
            }
            if matches!(kind::ext(&p).as_str(), "srt" | "vtt") && self.attach_subs(&p) {
                continue;
            }
            if let Some(i) = self.tabs.iter().position(|t| t.path == p) {
                self.active = i;
                continue;
            }
            let tab = self.load(ctx, p, true);
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
        self.target = None;
        self.last_out.clear();
        self.charger_images(); // sans attendre la première image dessinée
    }

    /// Aperçu rapide : ouvre le fichier en vue épurée ; Échap (ou Espace hors vidéo) le referme
    /// et rend la main à l'Explorateur. Un nouvel aperçu remplace le précédent.
    pub fn open_preview(&mut self, ctx: &egui::Context, path: PathBuf, hide_after: bool) {
        let (mut prev_active, mut prev_panels, mut hide_after) = (self.active, self.panels, hide_after);
        if let Some(old) = self.preview.take() {
            (prev_active, prev_panels, hide_after) = (old.prev_active, old.prev_panels, old.hide_after);
            if old.own_tab
                && let Some(i) = self.tabs.iter().position(|t| t.path == old.path)
                    && !self.tabs[i].dirty() {
                        self.close(i);
                    }
        }
        if self.preview_only {
            for i in (0..self.tabs.len()).rev() {
                if !self.tabs[i].dirty() {
                    self.close(i);
                }
            }
        }
        let had = self.tabs.len();
        self.open_paths(ctx, vec![path]);
        let Some(t) = self.tabs.get(self.active) else { return };
        self.preview = Some(Preview { path: t.path.clone(), own_tab: self.tabs.len() > had, prev_active, prev_panels, hide_after });
        self.panels = false;
    }

    pub fn close_preview(&mut self) {
        if self.preview_only {
            // Instance d'aperçu : tout fermer (fichiers voisins compris) puis cacher
            self.preview = None;
            for i in (0..self.tabs.len()).rev() {
                self.close(i);
            }
            self.want_hide = self.tabs.is_empty();
            return;
        }
        let Some(pv) = self.preview.take() else { return };
        if pv.own_tab
            && let Some(i) = self.tabs.iter().position(|t| t.path == pv.path) {
                self.close(i);
                if self.tabs.iter().any(|t| t.path == pv.path) {
                    // modifications non enregistrées : on garde l'onglet (le toast l'explique)
                    self.preview = Some(pv);
                    return;
                }
            }
        self.panels = pv.prev_panels;
        if pv.prev_active < self.tabs.len() {
            self.active = pv.prev_active;
        }
        self.want_hide = self.tabs.is_empty() || pv.hide_after;
    }

    /// Son ou vidéo de l'onglet actif, pour le panneau multimédia de Windows.
    pub fn media_now(&self) -> Option<crate::smtc::Now<'_>> {
        let t = self.tabs.get(self.active)?;
        let View::Media(m) = &t.view else { return None };
        let p = m.p.as_ref()?;
        Some(crate::smtc::Now { id: t.path.to_str()?, title: t.path.file_name()?.to_str()?, video: t.kind == Kind::Video, playing: p.playing() })
    }

    /// Touche multimédia (ou bouton du panneau Windows) : lecture/pause, fichier suivant/précédent.
    pub fn media_button(&mut self, ctx: &egui::Context, b: crate::smtc::Btn) {
        use crate::smtc::Btn;
        match b {
            Btn::PlayPause => {
                if let Some(View::Media(m)) = self.tabs.get_mut(self.active).map(|t| &mut t.view)
                    && let Some(p) = m.p.as_mut() {
                        p.toggle();
                    }
            }
            Btn::Next => self.neighbour(ctx, 1),
            Btn::Previous => self.neighbour(ctx, -1),
        }
    }

    /// Un travail (conversion, coupe…) est en cours
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// … ou la conversion d'un dossier
    fn travaille(&self) -> bool {
        self.busy() || self.lot.as_ref().is_some_and(|l| l.en_cours())
    }

    #[cfg(test)]
    fn jobs_finis(&self) -> bool {
        !self.busy()
    }

    /// L'appli se ferme : arrête les travaux et attend qu'ils effacent leurs fichiers incomplets.
    pub fn arreter_travaux(&mut self) {
        self.jobs.iter().for_each(|j| j.arret.store(true, Ordering::Relaxed));
        if let Some(l) = &self.lot {
            l.arreter();
        }
        let t0 = Instant::now();
        while t0.elapsed() < std::time::Duration::from_secs(3) && (self.jobs.iter().any(|j| j.done.lock().is_ok_and(|d| d.is_none())) || self.lot.as_ref().is_some_and(|l| l.tourne())) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Fermeture sans question (Copper met à jour, Windows s'arrête) : les conversions s'arrêtent
    /// proprement et chaque texte non enregistré part dans une copie à côté du fichier. Renvoie les
    /// copies écrites. Moins de 4 s, sinon Windows n'attend plus.
    pub fn fermeture_imposee(&mut self) -> Vec<PathBuf> {
        let ecrire = |t: &Tab| {
            let View::Text(v) = &t.view else { return None };
            if v.truncated || v.text == v.saved {
                return None;
            }
            let stem = t.path.file_stem().unwrap_or_default().to_string_lossy();
            let f = kind::free_path(t.path.parent()?, &format!("{stem} ({})", tr!("modifié")), &kind::ext(&t.path));
            crate::textdoc::encode(&v.text, v.enc, v.eol).and_then(|o| socle::paths::write_atomic(&f, &o)).ok()?;
            Some(f)
        };
        let copies = self.tabs.iter().filter_map(ecrire).collect();
        self.arreter_travaux();
        self.want_exit = true;
        copies
    }

    pub fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
    }

    /// Attache des sous-titres à l'onglet vidéo actif. Faux s'il n'y a pas de vidéo active.
    fn attach_subs(&mut self, p: &Path) -> bool {
        let Some(t) = self.tabs.get_mut(self.active) else { return false };
        let View::Media(m) = &mut t.view else { return false };
        if t.kind != Kind::Video {
            return false;
        }
        match crate::subs::load(p) {
            Some(c) => {
                let n = c.len();
                (m.st_choix, m.st_lu, m.st_fichier) = (None, None, None);
                m.subs = Some((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), c));
                m.subs_on = true;
                m.sub_offset = 0.0;
                self.say(tr!("Sous-titres chargés ({n} réplique)|Sous-titres chargés ({n} répliques)", n = n), false);
            }
            None => self.say(tr!("Sous-titres illisibles"), true),
        }
        true
    }

    fn remember(&mut self, p: &Path) {
        let s = p.to_string_lossy().to_string();
        self.s.recents.retain(|r| *r != s);
        self.s.recents.insert(0, s);
        self.s.recents.truncate(12);
    }

    /// Ctrl+Maj+T : le dernier onglet fermé, à la même page ou au même instant.
    pub(crate) fn rouvrir(&mut self, ctx: &egui::Context) {
        while let Some(p) = self.fermes.pop() {
            if !self.tabs.iter().any(|t| t.path == p) && p.is_file() {
                return self.open_paths(ctx, vec![p]);
            }
        }
        self.toasts.info(tr!("Rien à rouvrir."));
    }

    /// Ctrl+C : l'image affichée, retouches comprises.
    pub(crate) fn copier_image(&mut self) {
        let v = match self.tabs.get(self.active).map(|t| &t.view) {
            Some(View::Image(v)) => v,
            Some(View::Cbz(v)) => &v.img,
            _ => return,
        };
        if !v.full || v.calcul.is_some() {
            self.toasts.info(tr!("Chargement…"));
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (img, wake) = (v.img.clone(), self.wake.clone());
        std::thread::spawn(move || {
            // un essai ne touche pas au presse-papiers
            let _ = tx.send(crate::discret() || arboard_copy(img.as_raw(), img.width(), img.height()));
            wake();
        });
        self.copie = Some(rx);
    }

    /// Arrête les conversions et les coupes en cours ; un enregistrement va au bout.
    pub(crate) fn arreter_conversions(&mut self) {
        self.jobs.iter().filter(|j| j.apres == Apres::Sortie).for_each(|j| j.arret.store(true, Ordering::Relaxed));
    }

    fn load(&mut self, _ctx: &egui::Context, path: PathBuf, autoplay: bool) -> Tab {
        self.remember(&path);
        let mut k = kind::of(&path);
        // Vidéo et PDF chargent le pilote graphique (rendu GPU / Direct2D) : l'aperçu se recycle ensuite
        self.video_used |= k == Kind::Video || k == Kind::Pdf;
        let meta = std::fs::metadata(&path).ok();
        let ps = path.to_string_lossy().to_string();
        let restore = self.s.positions.get(&ps).copied();
        let view = match k {
            // Rien n'est décodé ici : l'onglet apparaît tout de suite, l'image arrive du fil.
            // Lue quand l'onglet est affiché (`charger_images`) : vingt photos ouvertes d'un coup n'en
            // décodent qu'une. Peut-être déjà prête, si elle est voisine de la précédente.
            Kind::Image => View::Image(match self.avance.iter().position(|a| a.0 == path && a.1 == crate::textdoc::stamp(&path)) {
                Some(i) => self.avance.remove(i).2,
                None => Box::new(ImgV::new(ImgSrc::Fichier(path.clone()))),
            }),
            Kind::Zip | Kind::Cbz => self.lire_archive(&path, k),
            Kind::Text | Kind::Unknown => {
                const MAX: usize = 8 << 20;
                let read = std::fs::File::open(&path).and_then(|f| {
                    use std::io::Read;
                    let mut b = Vec::new();
                    f.take(MAX as u64 + 1).read_to_end(&mut b).map(|_| b)
                });
                match read {
                    Ok(mut b) => {
                        let truncated = b.len() > MAX;
                        b.truncate(MAX);
                        match crate::textdoc::decode(&b, truncated) {
                            // extension inconnue mais contenu ZIP (.jar, .apk, .epub…) : sa liste
                            None if crate::archive::est_zip(&b) => {
                                k = Kind::Zip;
                                self.lire_archive(&path, k)
                            }
                            None => View::Error(tr!("Fichier binaire, pas d'aperçu.").into()),
                            Some(d) => {
                                k = Kind::Text; // extension inconnue, mais c'est du texte
                                let lang = kind::ext(&path);
                                let mut ed = crate::editor::EditState::default();
                                // un .md s'ouvre en Lecture (mise en forme) ; Ctrl+E passe en Édition
                                ed.preview = matches!(lang.as_str(), "md" | "markdown");
                                ed.md.base = path.parent().map(|d| d.to_path_buf());
                                View::Text(Box::new(TxtV { saved: d.text.clone(), text: d.text, lang, wrap: false, enc: d.enc, eol: d.eol, stamp: crate::textdoc::stamp(&path), truncated, ed }))
                            }
                        }
                    }
                    Err(e) => View::Error(e.to_string()),
                }
            }
            Kind::Pdf => {
                let w = pdf::open(&ps, self.wake.clone(), self.s.pdf_teinte);
                let page = restore.unwrap_or(0.0) as u32;
                View::Pdf(Box::new(PdfV {
                    w,
                    pages: 0,
                    sizes: vec![],
                    tex: HashMap::new(),
                    pending: HashSet::new(),
                    demandes: Vec::new(),
                    page,
                    zoom: 1.0,
                    err: None,
                    scroll_to: if page > 0 { Some(page) } else { None },
                    texts: None,
                    texts_rx: None,
                    find_open: false,
                    find: String::new(),
                    find_hit: 0,
                    focus_find: false,
                    sac: Default::default(),
                    copy_page: None,
                    som_open: false,
                    som_rx: None,
                    som: None,
                    double: self.s.pdf_double,
                    teinte: self.s.pdf_teinte,
                    mini: HashMap::new(),
                    mini_vu: 0,
                }))
            }
            // Word : lu dans un fil (un gros document ne bloque pas l'ouverture de l'onglet)
            Kind::Docx => {
                let (tx, rx) = std::sync::mpsc::channel();
                let (ps2, wake) = (ps.clone(), self.wake.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(docx::parse(&ps2).map(word::DocV::new));
                    wake();
                });
                View::DocxLoading(rx)
            }
            Kind::Audio | Kind::Video => {
                let audio = k == Kind::Audio;
                let vw = if audio { None } else { self.parent_hwnd.and_then(crate::vidwin::VideoWindow::new) };
                let hw = vw.as_ref().map(|v| v.hwnd.0 as isize);
                crate::trace("lecteur média : ouverture");
                let opened = Player::open(&ps, audio, self.wake.clone(), hw);
                crate::trace("lecteur média : ouvert");
                let (p, err) = match opened {
                    Ok(mut p) => {
                        p.avant = self.s.volume_avant.unwrap_or(1.0);
                        p.set_volume(if crate::discret() { 0.0 } else { self.s.volume.unwrap_or(1.0) });
                        (Some(p), None)
                    }
                    Err(e) => (None, Some(convert::message(&e))),
                };
                // Forme d'onde lue en flux (mémoire indépendante de la durée), annulée à la fermeture
                let peaks_cancel = socle::Cancel::new();
                let peaks_rx = if audio {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let wake = self.wake.clone();
                    let (ps2, c) = (ps.clone(), peaks_cancel.clone());
                    std::thread::spawn(move || {
                        crate::media::init_thread();
                        if let Ok(pk) = crate::media::peaks_stream(&ps2, 1200, &c) {
                            let _ = tx.send(pk);
                            wake();
                        }
                    });
                    Some(rx)
                } else {
                    None
                };
                View::Media(Box::new(MedV {
                    p,
                    pistes: Vec::new(),
                    pistes_lues: false,
                    st_pistes: Vec::new(),
                    st_rx: None,
                    st_choix: None,
                    st_lu: None,
                    st_fichier: None,
                    err,
                    peaks: None,
                    peaks_rx,
                    restore: restore.filter(|t| *t > 3.0),
                    autoplay,
                    thumbs: Vec::new(),
                    thumbs_rx: None,
                    thumbs_started: false,
                    loop_sel: false,
                    frame: None,
                    vrect: None,
                    want: (0, 0),
                    vw,
                    subs: if audio { None } else { crate::subs::find_sidecar(&path).and_then(|p| crate::subs::load(&p).map(|c| (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), c))) },
                    subs_on: true,
                    sub_offset: 0.0,
                    sub_rect: None,
                    sfind_open: false,
                    sfind: String::new(),
                    sfind_hits: Vec::new(),
                    sfind_last: String::new(),
                    sfind_focus: false,
                    sac: Default::default(),
                    moments: None,
                    moments_rx: None,
                    moments_job: None,
                    _peaks_job: crate::moments::CancelOnDrop(peaks_cancel),
                    fond_img: None,
                    still: None,
                    still_job: None,
                }))
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        Tab {
            id,
            path,
            kind: k,
            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: meta.and_then(|m| m.modified().ok()),
            view,
            sel: (None, None),
            confirm_close: None,
            vu: 0,
        }
    }

    /// Lit la table d'une archive dans un fil.
    fn lire_archive(&self, path: &Path, k: Kind) -> View {
        let (tx, rx) = std::sync::mpsc::channel();
        let (p, wake) = (path.to_path_buf(), self.wake.clone());
        std::thread::spawn(move || {
            let _ = tx.send(if k == Kind::Cbz { crate::archive::pages(&p).map(Archive::Cbz) } else { crate::archive::lister(&p).map(Archive::Zip) });
            wake();
        });
        View::Attente(rx)
    }

    fn store_position(&mut self, i: usize) {
        let Some(t) = self.tabs.get(i) else { return };
        let key = t.path.to_string_lossy().to_string();
        let v = match &t.view {
            View::Media(m) => m.p.as_ref().map(|p| {
                let x = p.time();
                if p.duration > 0.0 && x > p.duration - 5.0 { 0.0 } else { x }
            }),
            View::Pdf(p) => Some(p.page as f64),
            View::Cbz(v) => Some(v.page as f64),
            _ => None,
        };
        if let Some(v) = v {
            if v > 0.5 {
                self.s.positions_used.insert(key.clone(), now_secs());
                self.s.positions.insert(key, v);
            } else {
                self.s.positions_used.remove(&key);
                self.s.positions.remove(&key);
            }
            // au plus 300 : on retire la position utilisée le moins récemment
            while self.s.positions.len() > 300 {
                let Some(k) = self.s.positions.keys().min_by_key(|k| self.s.positions_used.get(*k).copied().unwrap_or(0)).cloned() else { break };
                self.s.positions.remove(&k);
                self.s.positions_used.remove(&k);
            }
        }
    }

    /// À chaque trame : si les réglages ont changé, écriture différée sur un fil ; une erreur
    /// d'écriture s'affiche en toast rouge. Jamais pour l'aperçu ni en test.
    fn autosave(&mut self, ctx: &egui::Context) {
        if self.preview_only || crate::discret() {
            return;
        }
        if self.s != self.saved {
            self.saved = self.s.clone();
            self.saver.touch();
        }
        if let Some(d) = self.saver.tick(crate::app_name(), &self.s) {
            ctx.request_repaint_after(d);
        }
        if let Some(e) = self.saver.take_error() {
            self.toasts.error(tr!(socle::i18n::txt::REGLAGES_ERREUR, e = e));
        }
    }

    /// Attend la fin d'une écriture en cours (avant l'enregistrement final à la fermeture).
    pub fn settings_flush(&mut self) {
        let _ = self.saver.flush(crate::app_name(), &self.s);
    }

    /// Essais : écrit les réglages dans LECTEUR_REGLAGES (jamais les vrais) avant de quitter.
    pub fn save_test(&self) {
        if let Some(f) = std::env::var_os("LECTEUR_REGLAGES").filter(|_| crate::discret())
            && let Ok(t) = serde_json::to_string_pretty(&self.s) {
                let _ = std::fs::write(f, t);
            }
    }

    pub fn save_state(&mut self) -> Settings {
        for i in 0..self.tabs.len() {
            self.store_position(i);
        }
        self.s.clone()
    }

    fn close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs[i].dirty() && !averti(self.tabs[i].confirm_close) {
            self.tabs[i].confirm_close = Some(Instant::now());
            self.say(tr!("Non enregistré. Fermez encore pour abandonner."), true);
            return;
        }
        self.store_position(i);
        let t = self.tabs.remove(i);
        if self.preview.is_none() && !self.preview_only {
            self.fermes.retain(|p| *p != t.path);
            self.fermes.push(t.path);
            let trop = self.fermes.len().saturating_sub(20);
            self.fermes.drain(..trop);
        }
        if i < self.active {
            self.active -= 1; // l'onglet affiché reste affiché
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        }
        self.target = None;
    }

    fn neighbour(&mut self, ctx: &egui::Context, dir: i32) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if t.dirty() {
            self.say(tr!("Enregistrez d'abord."), true);
            return;
        }
        self.sens = dir;
        let list = self.neighbours(self.active);
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(pos) = list.iter().position(|p| *p == t.path) else { return };
        let n = (pos as i32 + dir).rem_euclid(list.len() as i32) as usize;
        let next = list[n].clone();
        self.remplacer_onglet(ctx, next);
    }

    /// Ouvre un autre fichier dans l'onglet actif. D'une image à l'autre, le zoom choisi est gardé
    /// (et la place dans l'image) ; « 0 » revient à l'image entière.
    fn remplacer_onglet(&mut self, ctx: &egui::Context, p: PathBuf) {
        let zoom = |t: &Tab| if let View::Image(v) = &t.view { v.zoom } else { None };
        self.store_position(self.active);
        let z = zoom(&self.tabs[self.active]);
        let mut tab = self.load(ctx, p, true);
        if let View::Image(v) = &mut tab.view {
            v.zoom = z;
        }
        let quitte = std::mem::replace(&mut self.tabs[self.active], tab);
        // récents : le dernier fichier vu du dossier, pas tous ceux qu'on a fait défiler
        let q = quitte.path.to_string_lossy();
        self.s.recents.retain(|r| *r != q);
        // celle qu'on quitte reste prête : revenir en arrière est immédiat
        if let View::Image(mut v) = quitte.view
            && v.full && v.intacte() && !self.preview_only {
                (v.zoom, v.crop, v.crop_rect, v.net) = (None, false, None, None);
                self.avance.push((quitte.path.clone(), Some(crate::textdoc::Stamp::new(quitte.modified, quitte.size)), v));
            }
        self.target = None;
    }

    /// Décode l'image de l'onglet affiché, prépare la suivante du dossier, et rend la mémoire des
    /// onglets qu'on ne regarde plus. Appelée après chaque dessin et à l'ouverture de fichiers.
    fn charger_images(&mut self) {
        /// Images gardées en mémoire hors de l'onglet affiché (octets), et la plus grande préparée
        const RESERVE: usize = 400 << 20;
        const MAX_AVANCE: u64 = 64_000_000;
        let dessin = self.dessins;
        let Some(t) = self.tabs.get_mut(self.active) else {
            self.avance.clear();
            return;
        };
        t.vu = dessin;
        let (path, mut prete) = (t.path.clone(), false);
        if let View::Image(v) = &mut t.view {
            v.demarrer(&self.wake, false);
            prete = v.full;
        }
        // onglets : les derniers regardés restent prêts, dans la limite de la réserve
        let mut autres: Vec<(u64, usize)> = self.tabs.iter().enumerate().filter(|(i, t)| *i != self.active && matches!(&t.view, View::Image(v) if (v.full || v.pending.is_some()) && v.intacte())).map(|(i, t)| (t.vu, i)).collect();
        autres.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        let mut total = 0;
        for (_, i) in autres {
            let View::Image(v) = &mut self.tabs[i].view else { continue };
            total += v.poids();
            if total > RESERVE || !v.full {
                v.liberer(); // en route : arrêtée, elle repartira si on y revient
            }
        }
        // dossier : la suivante, une fois celle-ci affichée et la liste lue (2e image dessinée)
        if self.preview_only || self.cmp.is_some() || kind::of(&path) != Kind::Image {
            self.avance.clear();
            return;
        }
        if dessin == 0 || !prete {
            return;
        }
        let list = self.neighbours(self.active);
        let Some(pos) = list.iter().position(|p| *p == path) else { return };
        let voisin = |d: i32| &list[(pos as i32 + d).rem_euclid(list.len() as i32) as usize];
        let (suivant, precedent) = (voisin(self.sens), voisin(-self.sens));
        self.avance.retain(|a| a.0 != path && (a.0 == *suivant || a.0 == *precedent));
        if *suivant != path && kind::of(suivant) == Kind::Image && !self.avance.iter().any(|a| a.0 == *suivant) {
            self.avance.push((suivant.clone(), crate::textdoc::stamp(suivant), Box::new(ImgV::new(ImgSrc::Fichier(suivant.clone())))));
        }
        for (p, _, v) in &mut self.avance {
            if v.recevoir().is_some() {
                v.liberer(); // relue en y arrivant : c'est là que l'erreur se dit
                v.illisible = true;
            }
            let trop = v.orig.0 as u64 * v.orig.1 as u64 > MAX_AVANCE;
            if p == suivant && !trop && !v.illisible {
                v.demarrer(&self.wake, true);
            } else if trop && (v.full || v.pending.is_some()) {
                v.liberer();
            }
        }
    }

    /// Fichiers voisins de l'onglet `i`, gardés en mémoire tant que la date du dossier ne change pas.
    pub(crate) fn neighbours(&mut self, i: usize) -> Arc<Vec<PathBuf>> {
        let Some(d) = self.tabs.get(i).and_then(|t| t.path.parent()) else { return Arc::default() };
        let date = std::fs::metadata(d).ok().and_then(|m| m.modified().ok());
        if let Some(l) = self.listes.iter().find(|l| l.dossier == d && l.date == date) {
            return l.fichiers.clone();
        }
        let (dossier, fichiers) = (d.to_path_buf(), Arc::new(kind::neighbours(d)));
        self.listes.retain(|l| l.dossier != dossier);
        self.listes.truncate(3);
        self.listes.insert(0, ListeDossier { dossier, date, fichiers: fichiers.clone() });
        fichiers
    }

    /// Bascule clair / sombre (raccourci de l'ancien bouton soleil / lune).
    fn toggle_theme(&mut self, ctx: &egui::Context) {
        let m = if self.hab.sombre() { socle::theme::ModeTheme::Clair } else { socle::theme::ModeTheme::Sombre };
        self.hab.set_mode_theme(ctx, m);
    }

    // ---------- Boucle ----------

    /// Fermeture de la fenêtre : refusée une fois s'il reste des modifications non enregistrées.
    pub fn quit_ok(&mut self) -> bool {
        let modifie = self.tabs.iter().any(|t| t.dirty());
        if averti(self.quit_warned) || !(modifie || self.travaille()) {
            return true;
        }
        self.quit_warned = Some(Instant::now());
        self.say(if modifie { tr!("Non enregistré. Fermez encore pour abandonner.") } else { tr!("Travail en cours. Fermez encore pour l'arrêter.") }, true);
        false
    }

    /// Clic sur un lien d'un fichier Markdown, relecture demandée, et fichier modifié ailleurs.
    fn suivi_markdown(&mut self, ctx: &egui::Context) {
        let i = self.active;
        let Some(View::Text(v)) = self.tabs.get_mut(i).map(|t| &mut t.view) else { return };
        let (lien, base) = (v.ed.md.link.take(), v.ed.md.base.clone());
        let recharger = std::mem::take(&mut v.ed.reload);
        if self.last_disk_check.elapsed() >= std::time::Duration::from_millis(1500) {
            self.last_disk_check = Instant::now();
            let path = self.tabs[i].path.clone();
            if let View::Text(v) = &mut self.tabs[i].view
                && !v.ed.disk_changed && crate::textdoc::stamp(&path) != v.stamp {
                    v.ed.disk_changed = true;
                    self.toasts.info(tr!("Fichier modifié ailleurs : rechargez-le d'abord."));
                }
        }
        if recharger {
            let path = self.tabs[i].path.clone();
            let tab = self.load(ctx, path, false);
            self.tabs[i] = tab;
        }
        if let Some(url) = lien {
            match crate::md::link_action(base.as_deref(), &url) {
                crate::md::LinkAct::Web(u) => {
                    if !crate::discret() {
                        ctx.open_url(egui::OpenUrl::new_tab(u));
                    }
                }
                crate::md::LinkAct::File(p) => self.open_paths(ctx, vec![p]),
                crate::md::LinkAct::Ignore => self.toasts.info(tr!("Lien non ouvert : {l}", l = url)),
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        self.suivi_fichier(ctx);
        self.suivi_markdown(ctx);
        self.modale_de_test();
        // Travail de conversion
        let mut finis = Vec::new();
        self.jobs.retain(|j| match j.done.lock().ok().and_then(|mut d| d.take()) {
            Some(r) => {
                finis.push((j.label.clone(), j.apres, r));
                false
            }
            None => true,
        });
        if self.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        for (label, apres, r) in finis {
            self.travail_fini(label, apres, r);
        }
        // plus rien à enregistrer : la prochaine retouche redonnera l'avertissement
        for t in &mut self.tabs {
            if t.confirm_close.is_some() && !t.dirty() {
                t.confirm_close = None;
            }
        }
        if self.quit_warned.is_some() && !self.travaille() && !self.tabs.iter().any(|t| t.dirty()) {
            self.quit_warned = None;
        }
        let mut new_frames = 0u64;
        let mut a_enregistrer = None;
        let active = self.active;
        let chrome = self.chrome;
        let preview_only = self.preview_only;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            match &mut t.view {
                View::Media(m) => {
                    if let Some(rx) = &m.peaks_rx
                        && let Ok(pk) = rx.try_recv() {
                            m.peaks = Some(pk);
                            m.peaks_rx = None;
                        }
                    if let Some(rx) = &m.thumbs_rx {
                        while let Ok((i, img)) = rx.try_recv() {
                            let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                            // une image du premier quart sert de fond flou à la vidéo (A)
                            if m.fond_img.is_none() || i == m.thumbs.len() / 4 {
                                m.fond_img = Some(Arc::new(img));
                            }
                            if let Some(slot) = m.thumbs.get_mut(i) {
                                *slot = Some(ctx.load_texture(format!("thumb{i}"), ci, TextureOptions::LINEAR));
                            }
                        }
                    }
                    if let Some(rx) = &m.moments_rx
                        && let Ok(v) = rx.try_recv() {
                            m.moments = Some(v);
                            m.moments_rx = None;
                        }
                    if let Some(v) = m.st_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
                        (m.st_pistes, m.st_rx) = (v, None);
                    }
                    if let Some((rx, _)) = &m.st_lu {
                        use std::sync::mpsc::TryRecvError;
                        let Some((_, cues)) = &mut m.subs else { continue };
                        let avant = cues.len();
                        let fini = loop {
                            match rx.try_recv() {
                                Ok(c) => cues.push(c),
                                Err(e) => break e == TryRecvError::Disconnected,
                            }
                        };
                        if cues.len() > avant || fini {
                            cues.sort_by(|a, b| a.start.total_cmp(&b.start));
                            // la recherche de phrase reprend avec les nouvelles répliques
                            m.sfind_last = "\0".into();
                            m.sac.reset();
                        }
                        if fini {
                            m.st_lu = None;
                        } else {
                            ctx.request_repaint_after(std::time::Duration::from_millis(250));
                        }
                    }
                    let Some(p) = m.p.as_mut() else { continue };
                    p.poll();
                    // L2 : points forts d'une vidéo de plus de 20 s (pas dans l'aperçu rapide, qui reste léger)
                    if t.kind == Kind::Video && p.ready && p.duration > 20.0 && m.moments_job.is_none() && !preview_only {
                        let c = socle::Cancel::new();
                        m.moments_rx = Some(crate::moments::spawn(t.path.clone(), self.wake.clone(), c.clone()));
                        m.moments_job = Some(crate::moments::CancelOnDrop(c));
                    }
                    if p.ready && p.has_video && !m.thumbs_started {
                        m.thumbs_started = true;
                        const N: usize = 40;
                        m.thumbs = vec![None; N];
                        let (tx, rx) = std::sync::mpsc::channel();
                        m.thumbs_rx = Some(rx);
                        let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                        std::thread::spawn(move || {
                            crate::media::init_thread();
                            let _ = crate::montage::video_thumbs(&ps, N, 200, &|i, img| {
                                let alive = tx.send((i, img)).is_ok();
                                wake();
                                alive
                            });
                        });
                    }
                    if p.ready && !m.pistes_lues {
                        m.pistes_lues = true;
                        m.pistes = p.pistes(titres_surs(&t.path));
                        if m.pistes.len() < 2 {
                            m.pistes.clear();
                        }
                        if t.kind == Kind::Video {
                            let (tx, rx) = std::sync::mpsc::channel();
                            let (p, wake) = (t.path.clone(), self.wake.clone());
                            std::thread::spawn(move || {
                                let _ = tx.send(crate::media::pistes_texte(&p));
                                wake();
                            });
                            m.st_rx = Some(rx);
                        }
                    }
                    if p.ready {
                        if let Some(r) = m.restore.take() {
                            p.seek(r);
                        }
                        if m.autoplay && i == active {
                            m.autoplay = false;
                            p.play();
                        }
                    }
                    if let Some(e) = p.error.take() {
                        m.err = Some(e);
                    }
                    if i != active {
                        if p.playing() && p.has_video {
                            p.pause();
                        }
                        continue;
                    }
                    // GPU direct en pause : image arrêtée décodée dans un fil (≈ 100 ms), qui remplace
                    // la sous-fenêtre ; elle disparaît dès la lecture.
                    if p.hw_render && p.ready {
                        let (now, want) = (p.time(), m.want);
                        if p.playing() || want.0 < 2 {
                            m.still = None;
                            m.still_job = None;
                        } else {
                            if let Some((_, _, rx)) = &m.still_job
                                && let Ok((w, h, px)) = rx.try_recv() {
                                    let t = m.still_job.take().map(|j| j.0).unwrap_or(now);
                                    m.still = Some((t, w, h, px));
                                }
                            let a_jour = |t: f64| (t - now).abs() < 0.05;
                            let ok = m.still.as_ref().is_some_and(|s| a_jour(s.0) && (s.1, s.2) == want);
                            let en_cours = m.still_job.as_ref().is_some_and(|j| a_jour(j.0) && j.1 == want);
                            if !ok && !en_cours {
                                let (tx, rx) = std::sync::mpsc::channel();
                                let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                                std::thread::spawn(move || {
                                    crate::media::init_thread();
                                    let img = crate::media::video_frames(&ps, now, now + 0.5, 30.0, 0, &|_| {}).ok().and_then(|v| v.into_iter().next());
                                    if let Some(img) = img {
                                        let img = if img.dimensions() != want { image::imageops::resize(&img, want.0, want.1, image::imageops::FilterType::Triangle) } else { img };
                                        let px = img.pixels().map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32).collect();
                                        let _ = tx.send((want.0, want.1, px));
                                        wake();
                                    }
                                });
                                m.still_job = Some((now, want, rx));
                            }
                        }
                    }
                    if p.has_video && m.want.0 > 1 {
                        // Windows met l'image à l'échelle d'affichage ; on la recopie telle quelle à l'écran.
                        let force = m.frame.as_ref().map(|f| (f.0, f.1) != m.want).unwrap_or(true);
                        if let Some(f) = p.frame_px(m.want.0, m.want.1, force) {
                            m.frame = Some(f);
                            new_frames += 1;
                        }
                    }
                    if p.playing() {
                        // Affichage direct : la vidéo s'affiche seule, l'interface (temps, frise) peut aller
                        // moins vite ; rien à redessiner quand elle est cachée (A), sauf des sous-titres.
                        let sous_titres = m.subs_on && m.subs.is_some();
                        let ms = if p.hw_render && !chrome && !sous_titres { 250 } else if p.hw_render { 40 } else if p.has_video { 12 } else { 120 };
                        ctx.request_repaint_after(std::time::Duration::from_millis(ms));
                    } else if p.has_video && m.frame.is_none() {
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                }
                View::Image(v) => {
                    let err = v.recevoir();
                    v.retouche_finie(&self.wake);
                    if v.calcul.is_none() && let Some(r) = v.enregistrer.take() {
                        a_enregistrer = Some((i, r));
                    }
                    if let Some(e) = err {
                        t.view = View::Error(tr!("Image illisible : {e}", e = e));
                    }
                }
                View::Attente(rx) => {
                    let got = rx.try_recv().ok();
                    if let Some(r) = got {
                        t.view = match r {
                            Ok(Archive::Zip(l)) => View::Zip(l),
                            Ok(Archive::Cbz(pages)) => {
                                let page = (self.s.positions.get(&*t.path.to_string_lossy()).copied().unwrap_or(0.0) as usize).min(pages.len() - 1);
                                let img = ImgV::charger(ImgSrc::Page(t.path.clone(), pages[page].clone()), self.wake.clone());
                                View::Cbz(Box::new(CbzV { pages, page, img, suivante: None }))
                            }
                            Err(e) => View::Error(tr!("Archive illisible : {e}", e = e)),
                        };
                    }
                }
                View::Cbz(v) => {
                    if let Some(e) = v.img.recevoir() {
                        self.toasts.error(tr!("page {p} : {e}", p = v.page + 1, e = e));
                    }
                    // une fois la page affichée, la suivante est décodée d'avance
                    let n = v.page + 1;
                    if v.img.full && n < v.pages.len() && v.suivante.as_ref().is_none_or(|s| s.0 != n) {
                        v.suivante = Some((n, ImgV::charger(ImgSrc::Page(t.path.clone(), v.pages[n].clone()), self.wake.clone())));
                    }
                }
                View::DocxLoading(rx) => {
                    let got = rx.try_recv().ok();
                    if let Some(r) = got {
                        t.view = match r {
                            Ok(d) => View::Docx(Box::new(d)),
                            Err(e) => View::Error(tr!("Document illisible : {e}", e = e)),
                        };
                    }
                }
                View::Pdf(v) => {
                    if v.double != self.s.pdf_double {
                        v.double = self.s.pdf_double;
                        v.scroll_to = Some(v.page); // la mise en page change : on reste à la même page
                    }
                    if v.teinte != self.s.pdf_teinte {
                        v.teinte = self.s.pdf_teinte;
                        v.w.teinte.store(v.teinte, Ordering::Relaxed);
                        v.tex.clear();
                        v.mini.clear();
                        v.pending.clear();
                    }
                    if let Some(rx) = &v.som_rx
                        && let Ok(s) = rx.try_recv() {
                            v.som_rx = None;
                            if s.is_empty() {
                                v.som_open = false;
                                self.toasts.info(tr!("Pas de sommaire."));
                            }
                            v.som = Some(s);
                        }
                    if v.som_open && v.som.is_none() && v.som_rx.is_none() {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::pdf::sommaire(&ps));
                            wake();
                        });
                        v.som_rx = Some(rx);
                    }
                    if let Some(rx) = &v.texts_rx
                        && let Ok(r) = rx.try_recv() {
                            v.texts_rx = None;
                            match r {
                                Ok(t) => v.texts = Some(t),
                                Err(e) => {
                                    v.texts = Some(Vec::new());
                                    self.toasts.error(e);
                                }
                            }
                        }
                    if let (Some(pg), Some(t)) = (v.copy_page, v.texts.as_ref()) {
                        let txt = t.get(pg as usize).cloned().unwrap_or_default();
                        v.copy_page = None;
                        if txt.trim().is_empty() {
                            self.toasts.error(tr!("Pas de texte (scan ?)"));
                        } else {
                            ctx.copy_text(txt);
                            self.toasts.ok(tr!("Page copiée"));
                        }
                    }
                    if (v.find_open || v.copy_page.is_some() || std::env::var("LECTEUR_PDF_TEXTE").is_ok()) && v.texts.is_none() && v.texts_rx.is_none() {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::pdf::page_texts(&ps));
                            wake();
                        });
                        v.texts_rx = Some(rx);
                    }
                    while let Ok(msg) = v.w.rx.try_recv() {
                        match msg {
                            pdf::Msg::Opened { pages, sizes } => {
                                v.pages = pages;
                                v.sizes = sizes;
                            }
                            // rendue avant un changement de teinte : déjà redemandée
                            pdf::Msg::Page { teinte, .. } if teinte != v.teinte => {}
                            pdf::Msg::Page { index, width, img, .. } => {
                                v.pending.remove(&(index, width));
                                let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                                let keep = v.tex.get(&index).map(|(w, _)| *w > width).unwrap_or(false);
                                if width <= MINI_PAGE {
                                    // vignette de la bande des pages (A)
                                    v.mini.insert(index, ctx.load_texture(format!("pdfmini{index}"), ci, TextureOptions::LINEAR));
                                } else if !keep {
                                    v.tex.insert(index, (width, ctx.load_texture(format!("pdf{index}"), ci, TextureOptions::LINEAR)));
                                }
                            }
                            pdf::Msg::Error(e) => v.err = Some(e),
                            pdf::Msg::Dropped { index, width } => {
                                v.pending.remove(&(index, width));
                            }
                        }
                    }
                    // Libère la mémoire des pages loin de la page courante
                    let cur = v.page;
                    v.tex.retain(|k, _| k.abs_diff(cur) <= 6);
                    let vu = v.mini_vu;
                    v.mini.retain(|k, _| k.abs_diff(vu) <= 60);
                }
                _ => {}
            }
        }
        if let Some(ok) = self.copie.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.copie = None;
            if ok { self.toasts.ok(tr!("Image copiée")) } else { self.toasts.error(tr!("Copie impossible.")) };
        }
        if let Some((i, r)) = a_enregistrer {
            self.enregistrer_image(i, r);
        }
        self.video_frames += new_frames;
        let title = match self.tabs.get(self.active) {
            Some(t) => format!("{}{} — Viewer", if t.dirty() { "● " } else { "" }, t.name()),
            None => "Viewer".into(),
        };
        self.title = title;
    }

    fn keys(&mut self, ctx: &egui::Context) {
        // Ctrl+K : palette de commandes ; F1 : tous les raccourcis. Ouvertes, elles gardent le clavier.
        self.palette.handle_shortcut(ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F1)) {
            self.help_open = !self.help_open;
        }
        // une fenêtre par-dessus le fichier garde aussi le clavier
        if self.palette.is_open() || self.help_open || self.renommer.is_some() || self.reglages || self.infos.is_some() || self.lot.is_some() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.last_move = Instant::now();
        }
        // raccourcis réglables avec Ctrl ou Alt : valables même pendant une saisie
        let mut act = self.touches_appuyees(ctx, true);
        if act.contains(&"ouvrir") {
            let p = winx::open_dialog();
            self.open_paths(ctx, p);
        }
        if act.contains(&"fermer") {
            self.close(self.active);
        }
        if act.contains(&"rouvrir") {
            self.rouvrir(ctx);
        }
        if !typing && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
            self.copier_image();
        }
        if ctrl && pressed(Key::Tab) && !self.tabs.is_empty() {
            self.active = if shift { (self.active + self.tabs.len() - 1) % self.tabs.len() } else { (self.active + 1) % self.tabs.len() };
        }
        if ctrl && pressed(Key::S) {
            match self.tabs.get(self.active).map(|t| &t.view) {
                Some(View::Text(_)) => self.save_current(!shift),
                // son, vidéo : enregistrer l'extrait (format choisi à côté de « Extraire »)
                Some(View::Media(_)) => self.extraire(),
                _ => self.save_current(shift),
            }
        }
        if act.contains(&"annuler") && !typing {
            self.annuler();
        }
        if act.contains(&"montrer") {
            self.montrer_fichier();
        }
        if act.contains(&"chemin") {
            self.copier_chemin(ctx);
        }
        if pressed(Key::F11) {
            self.want_fullscreen = Some(!self.fullscreen);
        }
        if pressed(Key::Escape) {
            // recherche posée sur la page (Word, PDF sans volet) : Échap la ferme d'abord
            if let Some(View::Docx(d)) = self.tabs.get_mut(self.active).map(|t| &mut t.view)
                && d.cherche.ouverte {
                    d.cherche.ouverte = false;
                    return;
                }
            if (self.fullscreen || !self.panels)
                && let Some(View::Pdf(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view)
                && v.find_open {
                    v.find_open = false;
                    return;
                }
            let cropping = matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Image(v)) if v.crop);
            if self.fullscreen {
                self.want_fullscreen = Some(false);
            } else if self.cmp.take().is_some() {
                // retour à l'image seule
            } else if cropping {
                if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.crop = false;
                    v.crop_rect = None;
                }
            } else if self.table && !typing {
                self.set_table(false);
            } else if (self.preview.is_some() || self.preview_only) && !typing {
                self.close_preview();
                return;
            }
        }
        if typing {
            return;
        }
        // Aperçu : Espace referme aussi (comme l'aperçu de macOS) ; la lecture se fait au clic ou par K.
        // ← → ouvrent le fichier voisin (J / L avancent dans une vidéo).
        if self.preview.is_some() || self.preview_only {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Space)) {
                self.close_preview();
                return;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowRight)) {
                self.neighbour(ctx, 1);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)) {
                self.neighbour(ctx, -1);
            }
        }
        act.extend(self.touches_appuyees(ctx, false));
        let a = |id: &str| act.contains(&id);
        if a("supprimer") {
            self.supprimer_fichier(ctx);
            return;
        }
        if a("comparer") {
            self.comparer();
            return;
        }
        if self.comparaison() {
            // zoom et déplacement communs, image de droite au choix
            if pressed(Key::ArrowRight) {
                self.comparer_voisine(1);
            } else if pressed(Key::ArrowLeft) {
                self.comparer_voisine(-1);
            } else if pressed(Key::Plus) || pressed(Key::Equals) {
                self.comparer_zoom(Some(1.25));
            } else if pressed(Key::Minus) {
                self.comparer_zoom(Some(0.8));
            } else if pressed(Key::Num0) {
                self.comparer_zoom(None);
            }
            if !pressed(Key::PageDown) && !pressed(Key::PageUp) && !a("renommer") && !a("plein") {
                return;
            }
        }
        if a("renommer") {
            self.ouvrir_renommer();
            return;
        }
        if a("plein") {
            self.want_fullscreen = Some(!self.fullscreen);
        }
        if a("epuree") {
            self.panels = !self.panels;
        }
        if a("volet") {
            self.basculer_volet();
        }
        // B « Table » (retoucher, convertir) ou retour à A « Onde »
        if a("table") && !self.tabs.is_empty() {
            self.set_table(!self.table);
        }
        // Entrée : applique le rognage tracé
        if pressed(Key::Enter) && matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Image(v)) if v.crop && v.crop_rect.is_some()) {
            self.edit_image("Rogner");
        }
        // dans un document, les touches de défilement restent dans le document ; Ctrl change de fichier
        let doc = matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Pdf(_) | View::Docx(_) | View::Text(_)));
        if doc && !ctrl {
            let d = if pressed(Key::ArrowDown) {
                Some(Defile::Points(60.0))
            } else if pressed(Key::ArrowUp) {
                Some(Defile::Points(-60.0))
            } else if pressed(Key::PageDown) || pressed(Key::Space) && !shift {
                Some(Defile::Ecrans(1.0))
            } else if pressed(Key::PageUp) || pressed(Key::Space) {
                Some(Defile::Ecrans(-1.0))
            } else if pressed(Key::Home) {
                Some(Defile::Bout(false))
            } else if pressed(Key::End) {
                Some(Defile::Bout(true))
            } else {
                None
            };
            if let Some(d) = d {
                ctx.data_mut(|m| m.insert_temp(egui::Id::unique("defiler"), d));
            }
        } else if pressed(Key::PageDown) {
            self.neighbour(ctx, 1);
        } else if pressed(Key::PageUp) {
            self.neighbour(ctx, -1);
        }
        let (mut no_subs, mut export) = (false, false);
        let mut bascule = a("soustitres");
        let mut chercher = false;
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let kind = t.kind;
        match &mut t.view {
            View::Media(m) => {
                // L1 : Ctrl+F cherche une phrase dans les sous-titres
                if ctrl && pressed(Key::F) && kind == Kind::Video {
                    if m.subs.is_some() {
                        m.sfind_open = true;
                        m.sfind_focus = true;
                        m.sac.reset();
                    } else if m.st_pistes.is_empty() {
                        no_subs = true;
                    } else {
                        (m.sfind_open, m.sfind_focus) = (true, true);
                        bascule = true;
                    }
                }
                let moments: Vec<f64> = m.moments.iter().flatten().map(|x| x.t).collect();
                if m.subs.is_some() {
                    if a("stmoins") {
                        m.sub_offset -= 0.1;
                    }
                    if a("stplus") {
                        m.sub_offset += 0.1;
                    }
                }
                let Some(p) = m.p.as_mut() else { return };
                if a("lecture") || pressed(Key::K) {
                    p.toggle();
                }
                let step = if shift { 1.0 } else { 5.0 };
                if pressed(Key::ArrowRight) {
                    p.seek(p.time() + step);
                }
                if pressed(Key::ArrowLeft) {
                    p.seek(p.time() - step);
                }
                if pressed(Key::ArrowUp) {
                    p.set_volume(p.volume + 0.1);
                    self.s.retenir_volume(p);
                }
                if pressed(Key::ArrowDown) {
                    p.set_volume(p.volume - 0.1);
                    self.s.retenir_volume(p);
                }
                if a("imgsuiv") {
                    p.step(true);
                }
                if a("imgprec") {
                    p.step(false);
                }
                if a("recul10") {
                    p.seek(p.time() - 10.0);
                }
                if a("avance10") {
                    p.seek(p.time() + 10.0);
                }
                if pressed(Key::Home) && !shift {
                    p.seek(0.0);
                }
                let now = p.time();
                let dur = p.duration;
                // L2 : N / Maj+N = point fort suivant / précédent ; E = exporter ce moment (±10 s)
                let to = if a("fortprec") {
                    moments.iter().rev().find(|&&x| x < now - 1.0)
                } else if a("fortsuiv") {
                    moments.iter().find(|&&x| x > now + 0.5)
                } else {
                    None
                };
                if let Some(&x) = to {
                    p.seek(x);
                }
                if a("exporter") && !moments.is_empty() {
                    export = true;
                }
                if pressed(Key::OpenBracket) || a("debut") {
                    t.sel = (Some(now), Some(t.sel.1.filter(|b| *b > now + 0.05).unwrap_or(dur)));
                }
                if pressed(Key::CloseBracket) || a("fin") {
                    t.sel = (Some(t.sel.0.filter(|a| *a < now - 0.05).unwrap_or(0.0)), Some(now));
                }
                if a("toutgarder") {
                    t.sel = (None, None);
                }
                if pressed(Key::Home) && shift {
                    // Revient au début de la sélection
                    if let Some((a, _)) = t.range()
                        && let Some(p) = t.player() {
                            p.seek(a);
                        }
                }
                if kind == Kind::Video && a("capture") {
                    self.capture();
                }
                if bascule {
                    self.basculer_sous_titres();
                }
                if no_subs {
                    self.say(tr!("Pas de sous-titres. Déposez un .srt ou .vtt."), true);
                }
                if export {
                    self.export_moment();
                }
            }
            View::Cbz(v) => {
                let n = if pressed(Key::ArrowRight) {
                    v.page + 1
                } else if pressed(Key::ArrowLeft) {
                    v.page.saturating_sub(1)
                } else if pressed(Key::Home) {
                    0
                } else if pressed(Key::End) {
                    usize::MAX
                } else {
                    v.page
                };
                v.aller(&t.path, n, &self.wake);
                zoom_clavier(&mut v.img, &pressed);
            }
            View::Pdf(v) => {
                if ctrl && pressed(Key::F) {
                    chercher = true;
                }
                if pressed(Key::ArrowRight) || pressed(Key::ArrowDown) && ctrl {
                    v.tourner(true);
                }
                if pressed(Key::ArrowLeft) {
                    v.tourner(false);
                }
                if pressed(Key::Plus) || pressed(Key::Equals) {
                    v.zoom = (v.zoom * 1.2).min(4.0);
                }
                if pressed(Key::Minus) {
                    v.zoom = (v.zoom / 1.2).max(0.3);
                }
            }
            View::Docx(d) if ctrl && pressed(Key::F) => (d.cherche.ouverte, d.cherche.focus) = (true, true),
            View::Image(v) => {
                zoom_clavier(v, &pressed);
                if a("pivoterd") || a("pivoterg") {
                    self.edit_image(if a("pivoterg") { "Pivoter à gauche" } else { "Pivoter à droite" });
                }
                if pressed(Key::ArrowRight) {
                    self.neighbour(ctx, 1);
                }
                if pressed(Key::ArrowLeft) {
                    self.neighbour(ctx, -1);
                }
            }
            _ => {}
        }
        if chercher {
            self.chercher_pdf();
        }
    }

    /// Recherche dans un PDF : ouvre le volet sur son champ. En plein écran et en vue épurée, le
    /// champ se pose sur la page (voir `sobre::recherche_dessus`).
    pub(crate) fn chercher_pdf(&mut self) {
        if !self.fullscreen && self.panels {
            self.ouvrir_volet(sobre::Volet::Pages);
        }
        if let Some(View::Pdf(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
            (v.find_open, v.focus_find) = (true, true);
        }
    }

    /// Zoom du contenu affiché (boutons de la barre) : facteur, ou ajusté.
    pub(crate) fn zoomer(&mut self, k: Option<f32>) {
        let img = |v: &mut ImgV| v.zoom = k.map(|k| (v.zoom.unwrap_or(v.echelle) * k).clamp(0.02, 16.0));
        match self.tabs.get_mut(self.active).map(|t| &mut t.view) {
            Some(View::Image(v)) => img(v),
            Some(View::Cbz(v)) => img(&mut v.img),
            Some(View::Pdf(v)) => v.zoom = k.map_or(1.0, |k| (v.zoom * k).clamp(0.3, 4.0)),
            _ => {}
        }
    }

    /// Raccourcis réglables enfoncés à cette image (ceux avec Ctrl / Alt, ou les autres) ; les
    /// plus précis d'abord (Maj+N avant N), chaque touche n'en déclenche qu'un.
    fn touches_appuyees(&mut self, ctx: &egui::Context, avec_mods: bool) -> Vec<&'static str> {
        let cle = (socle::i18n::current(), self.s.raccourcis.clone());
        if self.touches_cle != cle || self.touches.is_empty() {
            self.touches = raccourcis_lecteur(&self.s);
            self.touches_cle = cle;
        }
        let mut ordre: Vec<&socle::ui::raccourcis::Entree> = self.touches.iter().collect();
        ordre.sort_by_key(|e| std::cmp::Reverse(e.raccourci.map_or(0, |r| r.mods.ctrl as u8 + r.mods.alt as u8 + r.mods.shift as u8)));
        let mut v = Vec::new();
        for e in ordre {
            let Some(r) = e.raccourci else { continue };
            if (r.mods.ctrl || r.mods.alt) == avec_mods && r.appuye(ctx)
                && let Some(id) = ID_TOUCHES.iter().find(|i| **i == e.id) {
                    v.push(*id);
                }
        }
        v
    }

    /// Touches actuelles d'un raccourci réglable (pour la palette et l'aide).
    pub(crate) fn touche(&self, id: &str) -> String {
        match self.s.raccourcis.get(id) {
            Some(t) => t.clone(),
            None => raccourcis_lecteur(&Settings::default()).into_iter().find(|e| e.id == id).and_then(|e| e.defaut).map(|r| r.texte()).unwrap_or_default(),
        }
    }

    fn start_job(&mut self, label: String, f: impl FnOnce(&dyn Fn(f32)) -> Result<Vec<PathBuf>, String> + Send + 'static) {
        self.lancer_travail(label, Apres::Sortie, f);
    }

    fn lancer_travail(&mut self, label: String, apres: Apres, f: impl FnOnce(&dyn Fn(f32)) -> Result<Vec<PathBuf>, String> + Send + 'static) {
        let progress = Arc::new(AtomicU32::new(0));
        let done = Arc::new(Mutex::new(None));
        let arret = Arc::new(AtomicBool::new(false));
        let (p2, d2, a2, wake) = (progress.clone(), done.clone(), arret.clone(), self.wake.clone());
        std::thread::spawn(move || {
            crate::media::init_thread();
            let pr = |x: f32| {
                if a2.load(Ordering::Relaxed) {
                    convert::arreter();
                }
                p2.store(x.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                wake();
            };
            // Un panic (décodeur, encodeur…) devient une erreur affichée, pas un travail bloqué.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&pr))).unwrap_or_else(|e| {
                if e.is::<convert::Annule>() {
                    return Err(tr!("arrêté").into());
                }
                let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                Err(tr!("erreur interne {m}", m = m).trim().to_string())
            });
            if let Ok(mut d) = d2.lock() {
                *d = Some(r);
            }
            wake();
        });
        self.jobs.push(Job { label, progress, done, arret, apres });
    }

    fn travail_fini(&mut self, label: String, apres: Apres, r: Result<Vec<PathBuf>, String>) {
        let (id, rev) = match apres {
            Apres::Sortie => {
                match r {
                    Ok(paths) => {
                        let n = paths.len();
                        self.last_out = paths;
                        self.say(if n > 1 { tr!("{a} : {n} fichier créé|{a} : {n} fichiers créés", a = label, n = n) } else { tr!("{a} : terminé", a = label) }, false);
                    }
                    Err(e) => self.say(tr!("{a} : {b}", a = label, b = e), true),
                }
                return;
            }
            Apres::Copie(id, rev) | Apres::Original(id, rev, _) => (id, rev),
        };
        let paths = match r {
            Ok(p) => p,
            Err(e) => {
                self.say(tr!("Échec de l'enregistrement : {e}", e = e), true);
                return;
            }
        };
        if let Some(View::Image(v)) = self.tabs.iter_mut().find(|t| t.id == id).map(|t| &mut t.view) {
            v.rev_sauve = rev;
            if let Apres::Original(_, _, n) = apres {
                // le fichier contient ces retouches : elles ne s'annulent plus
                v.history.drain(..n.min(v.history.len()));
                let garde = v.undo.len().saturating_sub(v.history.len());
                v.undo.drain(..garde);
                v.orig = v.img.dimensions();
            }
        }
        let f = paths.first().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        if matches!(apres, Apres::Copie(..)) {
            self.last_out = paths;
        }
        self.say(tr!("Enregistré : {f}", f = f), false);
    }

    /// L'image de cet onglet est en cours d'enregistrement.
    fn s_enregistre(&self, id: u64) -> bool {
        self.jobs.iter().any(|j| j.concerne(id))
    }

    fn source_of(&self, i: usize) -> Source {
        let t = &self.tabs[i];
        let (image, text) = match &t.view {
            View::Image(v) if !v.history.is_empty() => (Some(v.img.clone()), None),
            // texte trop gros pour l'éditeur : le fichier entier est relu
            View::Text(v) if !v.truncated => (None, Some(v.text.clone())),
            _ => (None, None),
        };
        let (at, duration) = match &t.view {
            View::Media(m) => m.p.as_ref().map(|p| (p.time(), p.duration)).unwrap_or((0.0, 0.0)),
            _ => (0.0, 0.0),
        };
        Source { path: t.path.clone(), kind: t.kind, image, text, range: t.range(), at, duration, out_dir: None }
    }

    fn start_convert(&mut self, tg: Target, tabs: Vec<usize>) {
        if tabs.iter().any(|i| matches!(&self.tabs[*i].view, View::Image(v) if v.calcul.is_some())) {
            self.toasts.info(tr!("Chargement…")); // une retouche se termine
            return;
        }
        let sources: Vec<Source> = tabs.iter().map(|i| self.source_of(*i)).collect();
        let opts = self.opts.clone();
        let n = sources.len();
        self.last_out.clear();
        // Plusieurs images → un seul PDF (dans l'ordre des onglets)
        if tg == Target::Pdf && n > 1 && opts.pdf_merge && sources.iter().all(|s| s.kind == Kind::Image) {
            self.start_job(tr!("→ PDF ({n} page)|→ PDF ({n} pages)", n = n), move |pr| {
                let mut pages = Vec::new();
                for (i, s) in sources.iter().enumerate() {
                    let img = match &s.image {
                        Some(i) => i.clone(),
                        None => Arc::new(crate::wic::open_any(&s.path)?),
                    };
                    pages.push(crate::pdfgen::page_of(&img, opts.pdf_scan));
                    pr((i + 1) as f32 / (n + 1) as f32);
                }
                let first = &sources[0].path;
                let dir = first.parent().unwrap_or(Path::new(".")).to_path_buf();
                let stem = first.file_stem().unwrap_or_default().to_string_lossy().to_string();
                convert::produire(&dir, &tr!("{s} (+{n} page)|{s} (+{n} pages)", s = stem, n = n - 1), "pdf", |p| crate::pdfgen::images_to_pdf(&pages, p, 85)).map(|p| vec![p])
            });
            return;
        }
        self.start_job(format!("→ {}", tg.label()), move |pr| {
            let mut out = Vec::new();
            let mut errs = Vec::new();
            for (i, s) in sources.iter().enumerate() {
                let sub = |f: f32| pr((i as f32 + f) / n as f32);
                match convert::run(s, tg, &opts, &sub) {
                    Ok(mut v) => out.append(&mut v),
                    Err(e) => errs.push(tr!("{a} : {b}", a = s.path.file_name().unwrap_or_default().to_string_lossy(), b = e)),
                }
            }
            if out.is_empty() && !errs.is_empty() { Err(errs.join(" ; ")) } else { Ok(out) }
        });
    }

    fn capture(&mut self) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let path = t.path.clone();
        let Some(pl) = t.player() else { return };
        let at = pl.time();
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        // Affichage direct : l'image est redécodée depuis le fichier, en pleine définition, dans un
        // travail de fond (environ 100 ms : l'interface ne se fige pas).
        if pl.hw_render {
            self.start_job(tr!("Capture").into(), move |_| {
                let img = crate::media::video_frames(&path.to_string_lossy(), at, at + 0.25, 8.0, 0, &|_| {})
                    .map_err(|e| convert::message(&e))?
                    .into_iter()
                    .next()
                    .ok_or(tr!("aucune image à cet instant"))?;
                let out = convert::produire(&dir, &format!("{stem} {}", hms(at).replace(':', "m")), "png", |p| img.save(p).map_err(|e| e.to_string()))?;
                arboard_copy(img.as_raw(), img.width(), img.height());
                Ok(vec![out])
            });
            return;
        }
        let img = pl.capture();
        let Some(img) = img else {
            self.say(tr!("Capture impossible."), true);
            return;
        };
        let out = kind::free_path(&dir, &format!("{stem} {}", hms(at).replace(':', "m")), "png");
        let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
        let (w, h) = (img.size[0] as u32, img.size[1] as u32);
        // Copie dans le presse-papiers (image) + fichier PNG
        let saved = image::save_buffer(&out, &rgba, w, h, image::ColorType::Rgba8);
        let clip = arboard_copy(&rgba, w, h);
        match saved {
            Ok(_) => {
                self.last_out = vec![out.clone()];
                self.say(if clip { tr!("Capturée et copiée : {f}", f = out.file_name().unwrap_or_default().to_string_lossy()) } else { tr!("Capturée : {f}", f = out.file_name().unwrap_or_default().to_string_lossy()) }, false);
            }
            Err(e) => self.say(e.to_string(), true),
        }
    }

    /// Affiche une piste de sous-titres intégrée ; `None` : celle de la langue de l'interface, sinon
    /// la première. Ses répliques arrivent d'un fil, au fur et à mesure.
    pub(crate) fn choisir_sous_titres(&mut self, flux: Option<u64>) {
        let wake = self.wake.clone();
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let View::Media(m) = &mut t.view else { return };
        let langue = if socle::i18n::current() == "fr" { "Français" } else { "English" };
        let choix = match flux {
            Some(f) => m.st_pistes.iter().find(|x| x.0 == f),
            None => m.st_pistes.iter().find(|x| x.1.starts_with(langue)).or(m.st_pistes.first()),
        };
        let Some((flux, nom)) = choix.cloned() else { return };
        m.subs_on = true;
        if m.st_choix == Some(flux) {
            return;
        }
        if m.st_choix.is_none() {
            m.st_fichier = m.subs.take();
        }
        (m.subs, m.st_choix, m.sub_offset) = (Some((nom, Vec::new())), Some(flux), 0.0);
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = socle::Cancel::new();
        let (p, c) = (t.path.clone(), cancel.clone());
        std::thread::spawn(move || {
            crate::mkv::lire(&p, flux, &c, &mut |x| tx.send(x).is_ok());
            drop(tx);
            wake();
        });
        m.st_lu = Some((rx, crate::moments::CancelOnDrop(cancel)));
    }

    /// V : montre ou cache les sous-titres ; prend une piste intégrée s'il n'y en a pas encore.
    pub(crate) fn basculer_sous_titres(&mut self) {
        if let Some(View::Media(m)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
            if m.subs.is_some() {
                m.subs_on = !m.subs_on;
            } else {
                self.choisir_sous_titres(None);
            }
        }
    }

    /// Choisit la piste audio (numéro dans la liste affichée).
    pub(crate) fn choisir_piste(&mut self, i: usize) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let titres = titres_surs(&t.path);
        let View::Media(m) = &mut t.view else { return };
        let (Some(p), Some(x)) = (m.p.as_mut(), m.pistes.get(i).cloned()) else { return };
        match p.choisir_piste(x.flux) {
            Ok(()) => {
                m.pistes = p.pistes(titres);
                self.say(tr!("Piste audio : {p}", p = x.nom), false);
            }
            Err(e) => self.say(tr!("Piste illisible : {e}", e = convert::message(&e)), true),
        }
    }

    /// Exporte la sélection. Vidéo : `precise` = réencodage à l'image près,
    /// sinon copie sans réencodage (démarre sur l'image clé précédente).
    /// L2 : exporte ±10 s autour du point fort le plus proche (à 15 s près), sinon autour de
    /// l'instant courant. Coupe rapide (sans réencodage), à côté du fichier.
    pub(crate) fn export_moment(&mut self) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let View::Media(m) = &t.view else { return };
        let Some(p) = m.p.as_ref() else { return };
        let (now, dur) = (p.time(), p.duration);
        let c = m.moments.iter().flatten().map(|x| x.t).filter(|x| (x - now).abs() <= 15.0).min_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs())).unwrap_or(now);
        t.sel = (Some((c - 10.0).max(0.0)), Some((c + 10.0).min(dur)));
        self.cut_media(false);
    }

    fn cut_media(&mut self, precise: bool) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some((a, b)) = t.range() else {
            self.say(tr!("Choisissez un début et une fin (I, O)."), true);
            return;
        };
        let src = t.path.clone();
        let size = t.size;
        let kind = t.kind;
        let ext = kind::ext(&src);
        let dir = src.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = src.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let dur = match &t.view {
            View::Media(m) => m.p.as_ref().map(|p| p.duration).unwrap_or(0.0),
            _ => 0.0,
        };
        let label = if kind == Kind::Video { if precise { tr!("Coupe précise") } else { tr!("Coupe rapide") } } else { tr!("Extrait") };
        self.start_job(label.into(), move |pr| {
            let s = src.to_string_lossy().to_string();
            let format = match kind {
                Kind::Video => "mp4",
                _ if ext == "mp3" => "mp3",
                _ => "wav",
            };
            convert::produire(&dir, &format!("{stem} ({})", tr!("extrait")), format, |out| {
                let os = out.to_string_lossy();
                match format {
                    "mp4" => {
                        if precise || crate::montage::remux(&s, &os, a, b, pr).is_err() {
                            // Débit d'origine (borné) pour garder la qualité.
                            let kbps = if dur > 0.0 { ((size as f64 * 8.0 / dur / 1000.0) as u32).clamp(3000, 25000) } else { 8000 };
                            crate::montage::transcode(&s, &os, a, b, 0, kbps, pr).map_err(|e| convert::message(&e))?;
                        }
                        Ok(())
                    }
                    "mp3" => crate::media::cut_mp3(&s, &os, a, b).map(|_| ()),
                    _ => crate::media::write_wav(&crate::media::decode_pcm(&s, Some((a, b)), pr).map_err(|e| convert::message(&e))?, &os),
                }
            })
            .map(|p| vec![p])
        });
    }

    /// Retoucher ou annuler attend la fin de l'enregistrement en cours de cette image.
    fn retouchable(&mut self) -> bool {
        let Some(id) = self.tabs.get(self.active).map(|t| t.id) else { return false };
        let libre = !self.s_enregistre(id);
        if !libre {
            self.toasts.info(tr!("Enregistrement…"));
        }
        libre
    }

    fn undo_image(&mut self) {
        if !self.retouchable() {
            return;
        }
        let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) else { return };
        // une retouche en attente ou en calcul : c'est elle qu'on abandonne
        if v.attente.pop_back().is_some() || v.calcul.take().is_some() {
            return;
        }
        if let Some((img, anim)) = v.undo.pop() {
            let disp = display_copy(&img);
            v.remplacer(img, anim, disp);
            v.history.pop();
        }
    }

    fn edit_image(&mut self, what: &str) {
        if !self.retouchable() {
            return;
        }
        let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) else { return };
        if !v.full {
            self.toasts.info(tr!("Chargement…"));
            return;
        }
        let cadre = v.crop_rect.map(|(a, b)| {
            let r = Rect::from_two_pos(a, b);
            [r.min.x.max(0.0) as u32, r.min.y.max(0.0) as u32, r.width() as u32, r.height() as u32]
        });
        (v.crop, v.crop_rect) = (false, None);
        v.attente.push_back(Retouche { nom: what.to_string(), cadre: cadre.filter(|_| what == "Rogner") });
        v.retoucher(&self.wake);
    }

    /// Enregistre l'image retouchée, dans un fil : à côté, ou à la place de l'original (copié avant
    /// dans les sauvegardes).
    fn enregistrer_image(&mut self, i: usize, replace: bool) {
        let Some(t) = self.tabs.get_mut(i) else { return };
        let View::Image(v) = &mut t.view else { return };
        if v.calcul.is_some() {
            v.enregistrer = Some(replace); // la retouche se termine : enregistré juste après
            return;
        }
        if self.jobs.iter().any(|j| j.concerne(t.id)) {
            self.toasts.info(tr!("Enregistrement…"));
            return;
        }
        if v.history.is_empty() {
            return;
        }
        let (path, ext) = (t.path.clone(), kind::ext(&t.path));
        let ecrit = convert::format_ecrit(&ext);
        if replace && ecrit.is_none() {
            self.toasts.error(tr!("Viewer n'écrit pas de {e} : enregistrez une copie (PNG).", e = ext.to_uppercase()));
            return;
        }
        // format que Viewer lit sans l'écrire (TGA, HEIC, RAW…) : la copie est un PNG
        let (tg, ext) = ecrit.map_or((Target::Png, "png".to_string()), |t| (t, ext));
        let (img, retouches, anime, opts) = (v.img.clone(), v.history.clone(), v.anim.len() > 1, self.opts.clone());
        let apres = if replace { Apres::Original(t.id, v.rev, v.history.len()) } else { Apres::Copie(t.id, v.rev) };
        self.lancer_travail(tr!("Enregistrement").into(), apres, move |pr| {
            let ecrire = |p: &Path| {
                if tg == Target::Gif && anime {
                    return crate::retouche::gif(&path, &retouches, p, pr);
                }
                convert::save_raster(&img, p, tg, &opts)?;
                // date, appareil et couleurs gardés ; une copie part souvent ailleurs, sans la position
                crate::meta::infos(&path, replace).poser(p, img.dimensions())
            };
            if replace {
                backup_original(&path).map_err(|e| tr!("Sauvegarde impossible, l'original n'est pas remplacé : {e}", e = e))?;
                convert::remplacer(&path, ecrire)?;
                return Ok(vec![path]);
            }
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            convert::produire(path.parent().unwrap_or(Path::new(".")), &format!("{stem} ({})", tr!("modifié")), &ext, ecrire).map(|p| vec![p])
        });
    }

    fn save_current(&mut self, replace: bool) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let v = match &mut t.view {
            View::Text(v) => v,
            View::Image(_) => return self.enregistrer_image(self.active, replace),
            _ => return,
        };
        // Rien à enregistrer (texte inchangé ou tronqué) : pas de sauvegarde inutile
        if v.truncated || v.text == v.saved {
            return;
        }
        let path = t.path.clone();
        // Le fichier a changé sur le disque depuis l'ouverture : on n'écrase pas (la copie reste possible)
        if replace && (v.ed.disk_changed || crate::textdoc::stamp(&path) != v.stamp) {
            v.ed.disk_changed = true;
            self.toasts.error(tr!("Fichier modifié ailleurs : rechargez-le ou faites une copie (Ctrl+Maj+S)."));
            return;
        }
        // L'original est copié dans Documents\Viewer\Sauvegardes avant d'être remplacé ; si la copie
        // échoue, on ne remplace rien.
        if replace && let Err(e) = backup_original(&path) {
            self.toasts.error(tr!("Sauvegarde impossible, l'original n'est pas remplacé : {e}", e = e));
            return;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let target = if replace { path.clone() } else { kind::free_path(path.parent().unwrap_or(Path::new(".")), &format!("{stem} ({})", tr!("modifié")), &kind::ext(&path)) };
        // encodage, BOM et fins de ligne d'origine ; écriture atomique (fichier temporaire puis renommage)
        let r = crate::textdoc::encode(&v.text, v.enc, v.eol).and_then(|o| socle::paths::write_atomic(&target, &o));
        if r.is_ok() && replace {
            v.saved = v.text.clone();
            v.stamp = crate::textdoc::stamp(&target);
            v.ed.disk_changed = false;
        }
        t.confirm_close = None;
        match r {
            Ok(_) => {
                if !replace {
                    self.last_out = vec![target.clone()];
                }
                self.say(tr!("Enregistré : {f}", f = target.file_name().unwrap_or_default().to_string_lossy()), false)
            }
            Err(e) => self.say(tr!("Échec de l'enregistrement : {e}", e = e), true),
        }
    }
}

/// Titres des pistes audio fiables ? (voir `Player::pistes`)
fn titres_surs(p: &Path) -> bool {
    !matches!(kind::ext(p).as_str(), "mp4" | "m4v" | "mov" | "m4a")
}

/// Défilement demandé au clavier : points, écrans, ou un bout du document (`true` : la fin).
#[derive(Clone, Copy)]
enum Defile {
    Points(f32),
    Ecrans(f32),
    Bout(bool),
}

impl Default for Defile {
    fn default() -> Self {
        Defile::Points(0.0)
    }
}

/// Applique le défilement demandé au clavier ; à appeler dans la zone qui défile (`ecran` : sa hauteur).
pub fn defiler(ui: &Ui, ecran: f32) {
    use egui::style::ScrollAnimation;
    let Some(d) = ui.data_mut(|m| m.remove_temp::<Defile>(egui::Id::unique("defiler"))) else { return };
    let (dy, anim) = match d {
        Defile::Points(p) => (p, ui.style().scroll_animation),
        Defile::Ecrans(n) => (n * ecran * 0.9, ui.style().scroll_animation),
        Defile::Bout(fin) => (if fin { 1e7 } else { -1e7 }, ScrollAnimation::none()),
    };
    ui.scroll_with_delta_animation(vec2(0.0, -dy), anim);
}

/// + − 0 1 : zoom d'une image (0 ajusté, 1 = 100 %).
fn zoom_clavier(v: &mut ImgV, pressed: &dyn Fn(Key) -> bool) {
    if pressed(Key::Plus) || pressed(Key::Equals) {
        v.zoom = Some(v.zoom.unwrap_or(v.echelle) * 1.25);
    }
    if pressed(Key::Minus) {
        v.zoom = Some(v.zoom.unwrap_or(v.echelle) / 1.25);
    }
    if pressed(Key::Num0) {
        v.zoom = None;
    }
    if pressed(Key::Num1) {
        v.zoom = Some(1.0);
    }
}

/// Fil de préparation : passe après tout le reste.
fn priorite_basse() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Dossier des sauvegardes, visible par l'utilisateur : Documents\Viewer\Sauvegardes (celles
/// d'avant le renommage restent dans Documents\Lecteur universel\Sauvegardes, jamais déplacées).
pub fn backup_dir() -> PathBuf {
    let docs = unsafe {
        use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok().map(|p| {
            let s = p.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
            PathBuf::from(s)
        })
    };
    docs.filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| socle::paths::config_dir(crate::app_name())).join("Viewer").join("Sauvegardes")
}

/// Copie `path` dans le dossier des sauvegardes (horodatée) et purge celles de plus de 30 jours.
pub fn backup_original(path: &Path) -> Result<(), String> {
    sauvegarder_dans(&backup_dir(), path)
}

/// L'âge d'une sauvegarde est celui de son nom (« 1795301576-photo.jpg ») : la date du fichier est
/// celle de l'original, parfois vieux de plusieurs années. Un fichier sans ce préfixe n'est pas une
/// sauvegarde de Viewer, il n'est jamais supprimé.
fn sauvegarder_dans(dir: &Path, path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (maintenant, nom) = (now_secs(), path.file_name().unwrap_or_default().to_string_lossy());
    let copie = (0..).map(|i| dir.join(if i == 0 { format!("{maintenant}-{nom}") } else { format!("{maintenant}-{i}-{nom}") })).find(|p| !p.exists()).unwrap_or_default();
    std::fs::copy(path, &copie).map_err(|e| e.to_string())?;
    // datée d'aujourd'hui : une ancienne version encore ouverte purge d'après cette date
    let _ = std::fs::File::options().write(true).open(&copie).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let pris = n.split_once('-').and_then(|(s, _)| (s.len() >= 10).then(|| s.parse::<u64>().ok())?);
        if pris.is_some_and(|s| maintenant.saturating_sub(s) > 30 * 24 * 3600) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Dessin des vues (fonctions libres pour simplifier les emprunts)

/// Images d'un GIF animé (limité à ~200 Mo décodés pour rester léger).
fn load_gif(p: &Path) -> Anim {
    use image::AnimationDecoder;
    let Some(dec) = std::fs::File::open(p).ok().and_then(|f| image::codecs::gif::GifDecoder::new(std::io::BufReader::new(f)).ok()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut bytes = 0usize;
    for fr in dec.into_frames().flatten() {
        let (n, d) = fr.delay().numer_denom_ms();
        let secs = if d == 0 { 0.1 } else { (n as f32 / d as f32 / 1000.0).max(0.02) };
        let buf = fr.into_buffer();
        bytes += buf.len();
        if bytes > 200 << 20 {
            break;
        }
        out.push((ColorImage::from_rgba_unmultiplied([buf.width() as usize, buf.height() as usize], buf.as_raw()), secs));
    }
    if out.len() < 2 { Vec::new() } else { out }
}

/// Copie une image dans le presse-papiers Windows (format DIB).
fn arboard_copy(rgba: &[u8], w: u32, h: u32) -> bool {
    crate::clip::copy_image(rgba, w, h)
}


// ---------------------------------------------------------------------------
// Auto-test des actions d'édition (lecteur-universel --selftest <dossier>)

#[cfg(feature = "dev")]
impl App {
    fn wait_job(&mut self) -> Result<Vec<PathBuf>, String> {
        for _ in 0..1200 {
            let Some(j) = self.jobs.last() else { return Err("aucun travail".into()) };
            if let Some(r) = j.done.lock().ok().and_then(|mut d| d.take()) {
                self.jobs.pop();
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("délai dépassé".into())
    }

    pub fn selftest(ctx: &egui::Context, dir: &Path) -> Vec<(String, bool, String)> {
        let s = Settings { volume: Some(0.0), ..Default::default() };
        let mut a = App::new(ctx, s);
        let mut res = Vec::new();
        // 1. Image : pivoter + enregistrer une copie
        a.open_paths(ctx, vec![dir.join("i.png")]);
        for _ in 0..200 {
            a.tick(ctx);
            if matches!(a.tabs.get(a.active).map(|t| &t.view), Some(View::Image(v)) if v.full) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        a.edit_image("Pivoter à droite");
        for _ in 0..1000 {
            a.tick(ctx);
            if a.tabs.iter().all(|t| !matches!(&t.view, View::Image(v) if v.calcul.is_some())) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        a.save_current(false);
        let _ = a.wait_job();
        let dims = image::image_dimensions(dir.join("i (modifié).png")).ok();
        res.push(("Image pivotée + copie".to_string(), dims == Some((1136, 640)), format!("{dims:?}")));
        // 2. Texte : modifier + copie
        a.open_paths(ctx, vec![dir.join("k.rs")]);
        if let Some(View::Text(v)) = a.tabs.get_mut(a.active).map(|t| &mut t.view) {
            v.text.push_str("\n// ajout test\n");
        }
        a.save_current(false);
        let txt = std::fs::read_to_string(dir.join("k (modifié).rs")).unwrap_or_default();
        res.push(("Texte modifié + copie".into(), txt.contains("// ajout test"), format!("{} octets", txt.len())));
        // 3. MP3 : extrait 2 s → 5 s sans réencodage
        a.open_paths(ctx, vec![dir.join("a.mp3")]);
        let i = a.active;
        a.tabs[i].sel = (Some(2.0), Some(5.0));
        a.cut_media(false);
        let r = a.wait_job();
        let d = r
            .as_ref()
            .ok()
            .and_then(|v| v.first().cloned())
            .and_then(|p| crate::media::decode_pcm(&p.to_string_lossy(), None, &|_| {}).ok())
            .map(|p| p.samples.len() as f64 / p.channels as f64 / p.rate as f64);
        res.push(("Coupe MP3 (3 s attendues)".into(), d.map(|x| (x - 3.0).abs() < 0.2).unwrap_or(false), format!("durée {d:?}")));
        // 4. Vidéo : capture d'image à 3 s
        a.open_paths(ctx, vec![dir.join("v.mp4")]);
        let mut seeked = false;
        for _ in 0..80 {
            a.tick(ctx);
            let i = a.active;
            if let Some(p) = a.tabs[i].player() {
                if p.ready && !seeked {
                    p.pause();
                    p.seek(3.0);
                    seeked = true;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        a.capture();
        let cap = a.last_out.first().cloned();
        // 4 bis. Coupe vidéo 3 s → 9 s : rapide (sans réencodage) et précise
        let i = a.active;
        a.tabs[i].sel = (Some(3.0), Some(9.0));
        for precise in [false, true] {
            a.cut_media(precise);
            let r = a.wait_job();
            let d = r.as_ref().ok().and_then(|v| v.first()).map(|p| crate::media::Player::probe_duration(&p.to_string_lossy()));
            let ok = d.map(|d| if precise { (d - 6.0).abs() < 0.3 } else { d >= 5.9 && d < 9.5 }).unwrap_or(false);
            res.push((format!("Coupe vidéo {}", if precise { "précise (6 s)" } else { "rapide (≥ 6 s, image clé)" }), ok, format!("durée {d:?}")));
        }
        let cd = cap.as_ref().and_then(|p| image::image_dimensions(p).ok());
        res.push(("Capture vidéo PNG".into(), cd == Some((1080, 1920)), format!("{cd:?}")));
        // 5. Conversion par lot : 2 images → WEBP
        a.open_paths(ctx, vec![dir.join("i.jpg")]);
        for _ in 0..200 {
            a.tick(ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
            if matches!(a.tabs.get(a.active).map(|t| &t.view), Some(View::Image(v)) if v.full) {
                break;
            }
        }
        let imgs: Vec<usize> = a.tabs.iter().enumerate().filter(|(_, t)| t.kind == Kind::Image).map(|(i, _)| i).collect();
        a.start_convert(Target::Webp, imgs.clone());
        let r = a.wait_job();
        res.push(("Lot de 2 images → WEBP".into(), r.as_ref().map(|v| v.len() == imgs.len()).unwrap_or(false), format!("{} fichiers", r.map(|v| v.len()).unwrap_or(0))));
        // 8. L2 : un niveau calme (-40 dB) avec une explosion à 30 s (-8 dB) → un point fort à 30 s
        let mut env = vec![-40.0f32; (60.0 / crate::moments::HOP) as usize];
        for i in 0..6 {
            env[(30.0 / crate::moments::HOP) as usize + i] = -8.0;
        }
        let ms = crate::moments::detect(&env, crate::moments::HOP);
        res.push(("Point fort détecté (L2)".into(), ms.len() == 1 && (ms[0].t - 30.0).abs() < 0.5, format!("{ms:?}")));
        // 9. L2 : niveau sonore lu en flux sur la vidéo de test
        let lv = crate::media::loudness(&dir.join("v.mp4").to_string_lossy(), crate::moments::HOP, &socle::Cancel::new());
        let n = lv.as_ref().map(|v| v.len()).unwrap_or(0);
        res.push(("Niveau sonore en flux (L2)".into(), n > 100, format!("{n} valeurs")));
        // 10. L1 : phrase trouvée dans les sous-titres, sans tenir compte des accents ni de la casse
        let cues = crate::subs::parse("1\n00:00:01,000 --> 00:00:02,000\nBonjour\n\n2\n00:00:05,500 --> 00:00:07,000\nOn a gagné la partie !\n");
        let hits = crate::subs::find(&cues, "GAGNE la");
        res.push(("Phrase dans les sous-titres (L1)".into(), hits == vec![5.5], format!("{hits:?}")));
        // 11. Sous-titres : BOM, virgule ou point, réglages VTT après l'horodatage
        let vtt = crate::subs::parse("\u{feff}WEBVTT\n\n00:00:01.500 --> 00:00:03.000 align:start position:10%\nUn\n\n00:00:04,000 --> 00:00:05,250\nDeux\n");
        let ok = vtt.len() == 2 && (vtt[0].start - 1.5).abs() < 1e-6 && (vtt[1].end - 5.25).abs() < 1e-6 && vtt[0].text == "Un";
        res.push(("Sous-titres BOM / VTT / virgule".into(), ok, format!("{} répliques", vtt.len())));
        // 12. Word piégé : 100 Mo de texte qui se compressent en quelques Ko → refusé
        let bomb = dir.join("bombe.docx");
        let made = (|| -> Result<(), String> {
            use std::io::Write;
            let f = std::fs::File::create(&bomb).map_err(|e| e.to_string())?;
            let mut z = zip::ZipWriter::new(f);
            z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
            let chunk = vec![b' '; 1 << 20];
            for _ in 0..100 {
                z.write_all(&chunk).map_err(|e| e.to_string())?;
            }
            z.finish().map_err(|e| e.to_string())?;
            Ok(())
        })();
        let r = crate::docx::parse(&bomb.to_string_lossy());
        let _ = std::fs::remove_file(&bomb);
        res.push(("Word de 100 Mo refusé".into(), made.is_ok() && r.is_err(), format!("{:?}", r.err())));
        // 13. PDF maison : parenthèses et antislash relus par lopdf
        let pdfp = dir.join("echappement.pdf");
        let w = crate::pdfgen::text_to_pdf("a (b) \\ c", &pdfp);
        let back = crate::pdf::page_texts(&pdfp.to_string_lossy()).ok().and_then(|t| t.into_iter().next()).unwrap_or_default();
        let _ = std::fs::remove_file(&pdfp);
        res.push(("PDF : ( ) \\ relus".into(), w.is_ok() && back.contains("a (b) \\ c"), back.trim().to_string()));
        // 14. Un PDF ne se convertit ni en ICO ni en GIF
        let tg = crate::convert::targets(Kind::Pdf, "pdf");
        res.push(("PDF sans ICO ni GIF".into(), !tg.contains(&Target::Ico) && !tg.contains(&Target::Gif), format!("{} formats", tg.len())));
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attendre(a: &mut App, ctx: &egui::Context, f: impl Fn(&View) -> bool) {
        for _ in 0..500 {
            a.tick(ctx);
            a.charger_images();
            if a.tabs.get(a.active).is_some_and(|t| f(&t.view)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("délai dépassé");
    }

    /// Sans fenêtre : « Enregistrer une copie » de la palette laisse l'original tel quel, et le zoom
    /// choisi reste d'une image à la suivante (pas quand l'image est ajustée).
    #[test]
    fn copie_et_zoom_garde() {
        let d = std::env::temp_dir().join(format!("viewer-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("note.txt"), "avant").unwrap();
        for n in ["a 1.png", "a 2.png", "a 10.png"] {
            image::RgbaImage::new(40, 30).save(d.join(n)).unwrap();
        }
        let ctx = egui::Context::default();
        let mut a = App::new(&ctx, Settings::default());
        a.open_paths(&ctx, vec![d.join("note.txt")]);
        let View::Text(v) = &mut a.tabs[0].view else { panic!("texte attendu") };
        v.text = "après".into();
        a.run_command(&ctx, "savecopy");
        assert_eq!(std::fs::read_to_string(d.join("note.txt")).unwrap(), "avant", "l'original ne bouge pas");
        let copie = std::fs::read_dir(&d).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("note (")).expect("une copie");
        assert_eq!(std::fs::read_to_string(copie.path()).unwrap(), "après");

        let pleine = |v: &View| matches!(v, View::Image(v) if v.full);
        let zoom = |a: &App| if let View::Image(v) = &a.tabs[a.active].view { v.zoom } else { panic!("image attendue") };
        a.open_paths(&ctx, vec![d.join("a 1.png")]);
        attendre(&mut a, &ctx, pleine);
        a.neighbour(&ctx, 1);
        attendre(&mut a, &ctx, pleine);
        assert_eq!((a.tabs[a.active].name().as_str(), zoom(&a)), ("a 2.png", None));
        if let View::Image(v) = &mut a.tabs[a.active].view {
            v.zoom = Some(2.5);
        }
        a.neighbour(&ctx, 1);
        attendre(&mut a, &ctx, pleine);
        assert_eq!((a.tabs[a.active].name().as_str(), zoom(&a)), ("a 10.png", Some(2.5)));
        let _ = std::fs::remove_dir_all(&d);
    }
}
