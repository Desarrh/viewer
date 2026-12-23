//! Essais sans fenêtre des défauts corrigés (un par défaut, dans des dossiers temporaires).

use super::*;
use crate::convert::Source;
use egui::{Event, Modifiers};

/// Dossier vide pour un essai, effacé à la fin.
struct Dossier(PathBuf);
impl Dossier {
    fn new(nom: &str) -> Dossier {
        let d = std::env::temp_dir().join(format!("viewer-essai-{}-{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dossier(d)
    }
    fn f(&self, n: &str) -> PathBuf {
        self.0.join(n)
    }
    fn noms(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}
impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// L'appli et son contexte, dessinés en mémoire.
struct Banc {
    ctx: egui::Context,
    a: App,
    taille: Vec2,
    t0: Instant,
}
impl Banc {
    fn new(fichiers: Vec<PathBuf>) -> Banc {
        socle::i18n::init(&[("en", include_str!("../lang/en.txt"))], "fr");
        let ctx = egui::Context::default();
        let mut a = App::new(&ctx, Settings::default());
        a.open_paths(&ctx, fichiers);
        Banc { ctx, a, taille: vec2(1280.0, 800.0), t0: Instant::now() }
    }
    fn image(&mut self, events: Vec<Event>) -> Vec<(String, Rect)> {
        let modifiers = events.iter().find_map(|e| if let Event::Key { modifiers, .. } = e { Some(*modifiers) } else { None }).unwrap_or_default();
        let mut ev = vec![Event::ModifiersChanged(modifiers)];
        ev.extend(events);
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.taille)), time: Some(self.t0.elapsed().as_secs_f64()), focused: true, max_texture_side: Some(8192), events: ev, ..Default::default() };
        let mut out = self.ctx.run_ui(raw, |ui| self.a.draw(ui));
        out.textures_delta.clear();
        if let Some(f) = self.a.want_fullscreen.take() {
            self.a.fullscreen = f;
        }
        let mut v = Vec::new();
        fn textes(s: &egui::Shape, clip: Rect, v: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Text(t) => {
                    let r = t.visual_bounding_rect();
                    if clip.intersects(r) {
                        v.push((t.galley.text().to_string(), r));
                    }
                }
                egui::Shape::Vec(l) => l.iter().for_each(|s| textes(s, clip, v)),
                _ => {}
            }
        }
        out.shapes.iter().for_each(|c| textes(&c.shape, c.clip_rect, &mut v));
        v
    }
    fn touche(&mut self, key: Key, modifiers: Modifiers) -> Vec<(String, Rect)> {
        self.image(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
        self.image(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }]);
        self.image(vec![])
    }
    fn clic(&mut self, p: Pos2) -> Vec<(String, Rect)> {
        self.image(vec![Event::PointerMoved(p)]);
        for pressed in [true, false] {
            self.image(vec![Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.image(vec![])
    }
    /// Dessine jusqu'à ce que `f` soit vrai (30 s au plus : la machine est parfois chargée).
    fn jusqu_a(&mut self, f: impl Fn(&App) -> bool) -> bool {
        for _ in 0..3000 {
            self.image(vec![]);
            if f(&self.a) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }
    fn pleine(&mut self) {
        assert!(self.jusqu_a(|a| matches!(&a.tabs[a.active].view, View::Image(v) if v.full)), "image pas chargée");
    }
    fn nom(&self) -> String {
        self.a.tabs[self.a.active].name()
    }
}

fn png(p: &Path, w: u32, h: u32) {
    image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([x as u8, y as u8, 90, 255])).save_with_format(p, image::ImageFormat::Png).unwrap();
}

fn source(p: &Path) -> Source {
    Source { path: p.to_path_buf(), kind: kind::of(p), image: None, text: None, range: None, at: 0.0, duration: 0.0, out_dir: None }
}

fn convertir(p: &Path, t: Target) -> Result<Vec<PathBuf>, String> {
    crate::media::init_thread();
    convert::run(&source(p), t, &Opts::default(), &|_| {})
}

#[test]
fn d01_sauvegarde_d_un_vieux_fichier() {
    let d = Dossier::new("d01");
    let (f, s) = (d.f("vieux.txt"), d.f("s"));
    std::fs::write(&f, "original").unwrap();
    let vieux = std::time::SystemTime::now() - std::time::Duration::from_secs(45 * 86400);
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(vieux).unwrap();
    std::fs::create_dir_all(&s).unwrap();
    // une sauvegarde d'il y a 31 jours s'en va, un fichier qui n'est pas de Viewer reste
    std::fs::write(s.join(format!("{}-perime.txt", now_secs() - 31 * 86400)), "x").unwrap();
    std::fs::write(s.join("a moi.txt"), "x").unwrap();
    std::fs::File::options().write(true).open(s.join("a moi.txt")).unwrap().set_modified(vieux).unwrap();
    sauvegarder_dans(&s, &f).unwrap();
    std::fs::write(&f, "autre").unwrap();
    sauvegarder_dans(&s, &f).unwrap(); // même nom, même seconde : la première n'est pas écrasée
    let noms: Vec<String> = std::fs::read_dir(&s).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let mut textes: Vec<String> = noms.iter().filter(|n| n.contains("vieux")).map(|n| std::fs::read_to_string(s.join(n)).unwrap()).collect();
    textes.sort();
    assert_eq!(textes, ["autre", "original"], "{noms:?}");
    assert!(noms.iter().any(|n| n == "a moi.txt") && !noms.iter().any(|n| n.contains("perime")), "{noms:?}");
}

/// JPEG de 60 × 40 (ou plus grand), rouge en haut à gauche, avec cette orientation EXIF.
fn photo_tournee(p: &Path, o: u16, (w, h): (u32, u32)) {
    let i = image::RgbImage::from_fn(w, h, |x, y| if x < w / 2 && y < h / 2 { image::Rgb([230, 20, 20]) } else { image::Rgb([20, 20, 230]) });
    let mut j = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut j, 95).encode_image(&i).unwrap();
    let exif = [&b"Exif\0\0"[..], &crate::meta::tests::exif_complet(o)].concat();
    j.splice(2..2, [&[0xFF, 0xE1][..], &(exif.len() as u16 + 2).to_be_bytes(), &exif].concat());
    std::fs::write(p, j).unwrap();
}

#[test]
fn d02_photo_prise_en_hauteur() {
    let d = Dossier::new("d02");
    let rouge = |p: &image::Rgba<u8>| p[0] > 150 && p[2] < 90;
    // 6 : l'appareil tenu tourné d'un quart de tour ; le coin rouge passe en haut à droite
    photo_tournee(&d.f("a.jpg"), 6, (60, 40));
    let mut b = Banc::new(vec![d.f("a.jpg")]);
    b.pleine();
    let View::Image(v) = &b.a.tabs[0].view else { panic!() };
    assert_eq!(v.dims(), (40, 60));
    assert!(rouge(v.img.get_pixel(35, 5)) && !rouge(v.img.get_pixel(5, 5)));
    // convertie ou retouchée : droite, et plus tournée une seconde fois
    let o = convertir(&d.f("a.jpg"), Target::Jpg).unwrap().remove(0);
    b.a.edit_image("Miroir vertical");
    b.a.save_current(false);
    assert!(b.jusqu_a(|a| a.jobs_finis()));
    for f in [o, d.f("a (modifié).jpg")] {
        assert_eq!(crate::wic::open_any(&f).unwrap().dimensions(), (40, 60), "{f:?}");
        assert_eq!(crate::meta::analyse(&std::fs::read(&f).unwrap()).unwrap().orientation, 1);
    }
    // aperçu rapide d'une grande photo : même sens que l'image entière
    photo_tournee(&d.f("grande.jpg"), 8, (3000, 2000));
    let (ap, taille) = crate::wic::decode_scaled(&d.f("grande.jpg").to_string_lossy(), 2560).unwrap();
    assert_eq!((taille, ap.width() < ap.height()), ((2000, 3000), true));
    assert!(rouge(ap.get_pixel(100, ap.height() - 100)) && !rouge(ap.get_pixel(100, 100)));
}

#[test]
fn d03_raccourcis_coupes_derriere_une_fenetre() {
    let d = Dossier::new("d03");
    png(&d.f("a.png"), 40, 30);
    png(&d.f("b.png"), 40, 30);
    let mut b = Banc::new(vec![d.f("a.png")]);
    b.pleine();
    let retouches = |b: &Banc| if let View::Image(v) = &b.a.tabs[0].view { v.history.len() } else { 0 };
    for fenetre in ["reglages", "infos", "lot"] {
        match fenetre {
            "reglages" => b.a.reglages = true,
            "infos" => b.a.ouvrir_infos(),
            _ => b.a.ouvrir_lot(d.0.clone()),
        }
        b.image(vec![]);
        b.touche(Key::R, Modifiers::NONE);
        assert_eq!(retouches(&b), 0, "R derrière {fenetre}");
        b.touche(Key::Delete, Modifiers::NONE);
        assert!(d.f("a.png").exists() && b.nom() == "a.png", "Suppr derrière {fenetre}");
        (b.a.reglages, b.a.infos, b.a.lot) = (false, None, None);
        b.image(vec![]);
    }
    b.touche(Key::R, Modifiers::NONE);
    assert_eq!(retouches(&b), 1, "R marche encore sans fenêtre");
}

#[test]
fn d05_copie_enregistree_n_est_plus_a_enregistrer() {
    let d = Dossier::new("d05");
    png(&d.f("a.png"), 40, 30);
    png(&d.f("b.png"), 40, 30);
    let mut b = Banc::new(vec![d.f("a.png")]);
    b.pleine();
    b.a.edit_image("Pivoter à droite");
    assert!(b.a.tabs[0].dirty());
    b.a.save_current(false);
    assert!(b.jusqu_a(|a| !a.tabs[0].dirty()), "copie faite : rien à enregistrer");
    // annuler puis retoucher : de nouveau à enregistrer
    b.a.undo_image();
    b.a.edit_image("Miroir vertical");
    assert!(b.jusqu_a(|a| a.tabs[0].dirty()));
    b.a.save_current(false);
    assert!(b.jusqu_a(|a| !a.tabs[0].dirty()));
    b.a.neighbour(&b.ctx.clone(), 1);
    assert_ne!(b.nom(), "a.png", "→ n'est plus bloqué");
}

#[test]
fn d08_fermer_un_onglet_a_gauche() {
    let d = Dossier::new("d08");
    let f: Vec<PathBuf> = ["a.txt", "b.txt", "c.txt", "d.txt"].iter().map(|n| d.f(n)).collect();
    f.iter().for_each(|p| std::fs::write(p, "x").unwrap());
    let mut b = Banc::new(f);
    b.a.active = 1;
    b.a.close(0);
    assert_eq!(b.nom(), "b.txt");
    b.a.close(2);
    assert_eq!(b.nom(), "b.txt");
    b.a.close(0);
    assert_eq!(b.nom(), "c.txt");
}

#[test]
fn d09_convertir_un_texte_ancien() {
    let d = Dossier::new("d09");
    std::fs::write(d.f("cp.txt"), b"D\xe9j\xe0 vu \x80\r\n").unwrap();
    std::fs::write(d.f("u16.txt"), [&[0xFF, 0xFE][..], &"Déjà vu".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat()).unwrap();
    for (n, attendu) in [("cp.txt", "Déjà vu €"), ("u16.txt", "Déjà vu")] {
        let h = std::fs::read_to_string(&convertir(&d.f(n), Target::Html).unwrap()[0]).unwrap();
        assert!(h.contains(attendu), "{n} : {h}");
    }
}

#[test]
fn d10_travail_en_cours() {
    let d = Dossier::new("d10");
    std::fs::write(d.f("a.txt"), "x").unwrap();
    let mut b = Banc::new(vec![d.f("a.txt")]);
    b.a.start_job("lent".into(), |_| {
        std::thread::sleep(std::time::Duration::from_millis(400));
        Ok(vec!["lent.mp4".into()])
    });
    assert!(!b.a.quit_ok(), "quitter prévient");
    b.a.start_job("court".into(), |_| Ok(vec!["court.png".into()]));
    let mut vus = Vec::new();
    for _ in 0..100 {
        b.image(vec![]);
        if let Some(p) = b.a.last_out.first().filter(|p| !vus.contains(*p)) {
            vus.push(p.clone());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(vus.len(), 2, "chaque résultat arrive : {vus:?}");
}

#[test]
fn d10_nom_final_seulement_a_la_fin() {
    let d = Dossier::new("d10b");
    let s: Vec<i16> = (0..44100 * 4).map(|i| ((i as f32 * 0.06).sin() * 9000.0) as i16).collect();
    // stéréo : l'encodeur de Windows refuse 192 kbit/s sur un seul canal
    crate::media::write_wav(&crate::media::Pcm { samples: s, channels: 2, rate: 44100 }, &d.f("son.wav").to_string_lossy()).unwrap();
    crate::media::init_thread();
    let pendant = std::cell::Cell::new(0);
    let r = convert::run(&source(&d.f("son.wav")), Target::Mp3, &Opts::default(), &|f| {
        if f < 1.0 {
            pendant.set(pendant.get() + 1);
            assert!(!d.f("son.mp3").exists(), "nom final déjà pris à {f}");
        }
    })
    .unwrap();
    assert!(pendant.get() > 0);
    assert_eq!((r, d.noms()), (vec![d.f("son.mp3")], vec!["son.mp3".to_string(), "son.wav".into()]));
}

#[test]
fn d12_resultat_visible_avec_plusieurs_onglets() {
    let d = Dossier::new("d12");
    let f: Vec<PathBuf> = ["a.png", "b.png", "c.png"].iter().map(|n| d.f(n)).collect();
    f.iter().for_each(|p| png(p, 40, 30));
    png(&d.f("resultat.webp"), 4, 4);
    let mut b = Banc::new(f);
    b.pleine();
    b.a.ouvrir_volet(sobre::Volet::Convertir);
    b.a.last_out = vec![d.f("resultat.webp")];
    let t = b.image(vec![]);
    assert!(t.iter().any(|t| t.0.contains("resultat")), "{:?}", t.iter().map(|t| &t.0).collect::<Vec<_>>());
}

fn docx(p: &Path, corps: &str, image: Option<&[u8]>) {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("word/document.xml", o).unwrap();
    write!(z, "<w:document xmlns:w=\"w\" xmlns:a=\"a\" xmlns:r=\"r\"><w:body>{corps}</w:body></w:document>").unwrap();
    if let Some(i) = image {
        z.start_file("word/_rels/document.xml.rels", o).unwrap();
        z.write_all(b"<Relationships><Relationship Id=\"rId1\" Target=\"media/i.png\"/></Relationships>").unwrap();
        z.start_file("word/media/i.png", o).unwrap();
        z.write_all(i).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn d13_image_de_word_lue_une_fois() {
    let d = Dossier::new("d13");
    docx(&d.f("a.docx"), &"<w:p><w:r><a:blip r:embed=\"rId1\"/></w:r></w:p>".repeat(60), Some(&vec![7u8; 1 << 20]));
    let b = docx::parse(&d.f("a.docx").to_string_lossy()).unwrap();
    let mut adr: Vec<usize> = b.iter().filter_map(|x| if let Block::Image(i) = x { Some(i.as_ptr() as usize) } else { None }).collect();
    assert_eq!(adr.len(), 60);
    adr.sort();
    adr.dedup();
    assert_eq!(adr.len(), 1, "une seule copie en mémoire");
}

#[test]
fn d14_retouche_d_un_format_non_ecrit() {
    let d = Dossier::new("d14");
    // un TGA non compressé, 32 bits
    let mut t = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 30, 0, 20, 0, 32, 8];
    t.extend([3u8, 2, 1, 255].repeat(600));
    std::fs::write(d.f("photo.tga"), &t).unwrap();
    let mut b = Banc::new(vec![d.f("photo.tga")]);
    b.pleine();
    b.a.edit_image("Pivoter à droite");
    b.a.save_current(false);
    b.a.save_current(true); // remplacer : refusé, l'original reste un TGA
    b.jusqu_a(|a| a.jobs_finis());
    assert_eq!(std::fs::read(d.f("photo.tga")).unwrap(), t);
    let copies: Vec<String> = d.noms().into_iter().filter(|n| n != "photo.tga").collect();
    assert_eq!(copies, ["photo (modifié).png"]);
}

#[test]
fn d15_gif_anime_et_infos_gardes() {
    let d = Dossier::new("d15");
    let images: Vec<image::RgbaImage> = (0..6).map(|i| image::RgbaImage::from_fn(20, 10, |x, _| image::Rgba([if x < 3 * i { 250 } else { 0 }, 40, 90, 255]))).collect();
    convert::write_gif(&d.f("a.gif"), &images, 10.0, &|_| {}).unwrap();
    let mut b = Banc::new(vec![d.f("a.gif")]);
    b.pleine();
    b.a.edit_image("Pivoter à droite");
    b.a.save_current(false);
    assert!(b.jusqu_a(|a| a.jobs_finis()));
    let n = load_gif(&d.f("a (modifié).gif"));
    assert_eq!((n.len(), n[0].0.size), (6, [10, 20]), "toutes les images, tournées");
}

#[test]
fn d16_transparence_sur_blanc() {
    let d = Dossier::new("d16");
    let mut i = image::RgbaImage::from_pixel(32, 32, image::Rgba([255, 0, 0, 0]));
    (0..32).for_each(|x| i.put_pixel(x, 0, image::Rgba([0, 0, 0, 255])));
    i.save(d.f("logo.png")).unwrap();
    for t in [Target::Bmp, Target::Jpg] {
        let r = image::open(&convertir(&d.f("logo.png"), t).unwrap()[0]).unwrap().to_rgb8();
        let p = r.get_pixel(16, 24);
        assert!(p.0.iter().all(|c| *c > 248), "{:?} : {p:?}", t.label());
    }
}

#[test]
fn d17_ctrl_f_toujours_visible() {
    let d = Dossier::new("d17");
    crate::pdfgen::text_to_pdf("un deux trois\n", &d.f("a.pdf")).unwrap();
    std::fs::write(d.f("b.md"), "# Titre\n\nun deux trois\n\nquatre deux\n").unwrap();
    for (f, plein, epure) in [("a.pdf", true, false), ("a.pdf", false, true), ("b.md", false, false), ("b.md", true, false)] {
        let mut b = Banc::new(vec![d.f(f)]);
        b.a.fullscreen = plein;
        b.a.panels = !epure;
        b.jusqu_a(|a| !matches!(&a.tabs[0].view, View::Pdf(v) if v.pages == 0));
        b.a.last_move = Instant::now() - std::time::Duration::from_secs(10);
        b.touche(Key::F, Modifiers::CTRL | Modifiers::COMMAND);
        b.image(vec![]);
        assert!(b.ctx.egui_wants_keyboard_input(), "{f} plein={plein} épuré={epure} : pas de champ");
        b.image(vec![Event::Text("t".into())]);
        assert!(!b.a.table, "la lettre va au champ");
    }
}

#[test]
fn d18_avertissement_a_chaque_fois() {
    let d = Dossier::new("d18");
    png(&d.f("a.png"), 40, 30);
    let mut b = Banc::new(vec![d.f("a.png")]);
    b.pleine();
    b.a.edit_image("Pivoter à droite");
    assert!(!b.a.quit_ok());
    b.a.undo_image();
    b.image(vec![]);
    b.a.edit_image("Pivoter à droite");
    b.image(vec![]);
    assert!(!b.a.quit_ok(), "nouvelle retouche, nouvel avertissement");
    assert!(b.a.quit_ok(), "le second essai ferme");
    // même chose pour un onglet
    b.a.close(0);
    b.a.undo_image();
    b.image(vec![]);
    b.a.edit_image("Pivoter à droite");
    b.image(vec![]);
    b.a.close(0);
    assert!(b.a.has_tabs());
}

#[test]
fn d19_sous_titres() {
    let d = Dossier::new("d19");
    let srt = "1\n00:00:01,000 --> 00:00:02,000\nJe t'aime <3 pour <i>toujours</i> {\\an8}a < b > c <font color=\"red\">x</font>\n";
    let t = crate::subs::parse(srt);
    assert_eq!(t[0].text, "Je t'aime <3 pour toujours a < b > c x");
    let base = "1\n00:00:01,000 --> 00:00:02,000\nL’œuf à 3 €\n";
    std::fs::write(d.f("cp.srt"), crate::textdoc::encode(base, crate::textdoc::Enc::Cp1252, crate::textdoc::Eol::Crlf).unwrap()).unwrap();
    std::fs::write(d.f("u.srt"), crate::textdoc::encode(base, crate::textdoc::Enc::Utf16Le, crate::textdoc::Eol::Crlf).unwrap()).unwrap();
    for f in ["cp.srt", "u.srt"] {
        assert_eq!(crate::subs::load(&d.f(f)).map(|c| c[0].text.clone()).as_deref(), Some("L’œuf à 3 €"), "{f}");
    }
}

#[test]
fn d20_pdf_hors_europe_de_l_ouest() {
    let d = Dossier::new("d20");
    crate::pdfgen::text_to_pdf("Привет Łódź → ✓ ™ déjà", &d.f("a.pdf")).unwrap();
    let t = crate::pdf::page_texts(&d.f("a.pdf").to_string_lossy()).unwrap().join(" ");
    for m in ["Привет", "Łódź", "→", "✓", "™", "déjà"] {
        assert!(t.contains(m), "« {m} » absent de {t:?}");
    }
}

#[test]
fn d22_gros_textes_entiers() {
    let d = Dossier::new("d22");
    let n = 400_000;
    let s: String = (0..n).map(|i| format!("ligne numero {i:08}\n")).collect();
    std::fs::write(d.f("gros.txt"), &s).unwrap();
    let b = Banc::new(vec![d.f("gros.txt")]);
    let src = b.a.source_of(0);
    let r = convert::run(&src, Target::Html, &Opts::default(), &|_| {}).unwrap();
    assert!(std::fs::read_to_string(&r[0]).unwrap().contains("ligne numero 00399999"), "la fin manque");
    let mut t = "ab ".repeat(60_000);
    crate::editor::tout_remplacer(&mut t, "ab", "x", true);
    assert_eq!(t, "x ".repeat(60_000));
}

#[test]
fn d23_references_de_caracteres() {
    let d = Dossier::new("d23");
    docx(&d.f("a.docx"), "<w:p><w:r><w:t>caf&#233; &#xE9;t&#xe9; &amp; &lt;</w:t></w:r></w:p>", None);
    assert_eq!(docx::to_txt(&docx::parse(&d.f("a.docx").to_string_lossy()).unwrap()).trim(), "café été & <");
}

#[test]
fn d24_recharger_un_texte() {
    let d = Dossier::new("d24");
    std::fs::write(d.f("a.txt"), "un").unwrap();
    let mut b = Banc::new(vec![d.f("a.txt")]);
    b.image(vec![]);
    std::fs::write(d.f("a.txt"), "deux !").unwrap();
    b.a.last_disk_check = Instant::now() - std::time::Duration::from_secs(5);
    b.image(vec![]);
    let t = b.image(vec![]);
    let r = t.iter().find(|t| t.0 == "Recharger").expect("bouton Recharger").1;
    b.clic(r.center());
    assert!(matches!(&b.a.tabs[0].view, View::Text(v) if v.text == "deux !"));
}

#[test]
fn d27_sortie_pour_un_fichier_seul() {
    let d = Dossier::new("d27");
    png(&d.f("a.png"), 20, 10);
    let a = |s: &str| s.to_string();
    assert_eq!(crate::cli_convert(&[a("jpg"), a("--sortie"), d.f("ici").to_string_lossy().into_owned(), d.f("a.png").to_string_lossy().into_owned()]), 0);
    assert!(d.f("ici").join("a.jpg").is_file() && !d.f("a.jpg").exists(), "{:?}", d.noms());
}

/// Vidéo d'essai (`tests/`, hors du dépôt) ; sans elle, l'essai ne fait rien.
fn video() -> Option<PathBuf> {
    Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/video/court-720p-30ips.mp4")).filter(|p| p.is_file())
}

#[test]
fn d04_nette_a_cent_pour_cent() {
    let d = Dossier::new("d04");
    // un pixel blanc, un noir : à 100 %, la copie réduite à 2560 px donnerait du gris
    image::RgbImage::from_fn(5120, 1440, |x, _| if x % 2 == 0 { image::Rgb([255; 3]) } else { image::Rgb([0; 3]) }).save(d.f("large.png")).unwrap();
    let mut b = Banc::new(vec![d.f("large.png")]);
    b.pleine();
    let net = |a: &App| if let View::Image(v) = &a.tabs[0].view { v.net.is_some() } else { false };
    assert!(!net(&b.a), "ajustée : la copie suffit");
    b.touche(Key::Num1, Modifiers::NONE);
    assert!(b.jusqu_a(net), "partie visible en pleine définition");
    // et après une retouche
    b.a.edit_image("Miroir horizontal");
    b.touche(Key::Num1, Modifiers::NONE);
    assert!(b.jusqu_a(net));
}

#[test]
fn d07_double_clic_plein_ecran() {
    let Some(v) = video() else { return };
    let mut b = Banc::new(vec![v]);
    assert!(b.jusqu_a(|a| matches!(&a.tabs[0].view, View::Media(m) if m.vrect.is_some() && m.p.as_ref().is_some_and(|p| p.ready))));
    let lit = |b: &mut Banc| b.a.tabs[0].player().unwrap().playing();
    let avant = lit(&mut b);
    let c = if let View::Media(m) = &b.a.tabs[0].view { m.vrect.unwrap().center() } else { unreachable!() };
    b.clic(c);
    b.clic(c);
    assert!(b.a.fullscreen, "plein écran");
    assert_eq!(lit(&mut b), avant, "la lecture continue");
}

#[test]
fn d11_avancement_d_une_video() {
    let Some(v) = video() else { return };
    let d = Dossier::new("d11");
    crate::media::init_thread();
    let vus = std::cell::RefCell::new(Vec::new());
    let src = Source { out_dir: Some(d.0.clone()), duration: 1e9, ..source(&v) };
    convert::run(&src, Target::Mp4, &Opts { mp4_height: 360, ..Opts::default() }, &|f| vus.borrow_mut().push(f)).unwrap();
    let vus = vus.into_inner();
    assert!(vus.iter().any(|f| (0.3..0.7).contains(f)) && vus.iter().any(|f| *f > 0.9), "max {:?}", vus.iter().cloned().fold(0.0, f32::max));
    // arrêtée en route : rien ne reste
    std::fs::read_dir(&d.0).unwrap().flatten().for_each(|e| std::fs::remove_file(e.path()).unwrap());
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| convert::run(&src, Target::Mp4, &Opts { mp4_height: 360, ..Opts::default() }, &|f| if f > 0.3 { convert::arreter() })));
    assert!(r.is_err_and(|e| e.is::<convert::Annule>()));
    assert_eq!(d.noms(), Vec::<String>::new());
}

#[test]
fn d15_exif_et_couleurs_gardes() {
    let d = Dossier::new("d15b");
    // un JPEG avec date, appareil, position, orientation et profil de couleur
    let mut icc = vec![7u8; 90_000];
    icc[16..20].copy_from_slice(b"RGB ");
    let mut j = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut j).encode_image(&image::RgbImage::from_pixel(40, 30, image::Rgb([200, 90, 40]))).unwrap();
    let mut b = j[..2].to_vec();
    let mut seg = |m: u8, d: &[u8]| {
        b.extend([0xFF, m]);
        b.extend(((d.len() + 2) as u16).to_be_bytes());
        b.extend(d);
    };
    // plus une miniature : un second IFD, à la fin, qui dit où elle est
    let mut exif = crate::meta::tests::exif_complet(1);
    let (ici, suite) = (exif.len() as u32, 8 + 2 + 7 * 12);
    exif[suite..suite + 4].copy_from_slice(&ici.to_be_bytes());
    exif.extend(2u16.to_be_bytes());
    for (tag, v) in [(0x0201u16, ici + 30), (0x0202, 9)] {
        exif.extend([&tag.to_be_bytes()[..], &4u16.to_be_bytes(), &1u32.to_be_bytes(), &v.to_be_bytes()].concat());
    }
    exif.extend(*b"\0\0\0\0MINIATURE");
    seg(0xE1, &[b"Exif\0\0", &exif[..]].concat());
    for (i, c) in icc.chunks(60_000).enumerate() {
        seg(0xE2, &[b"ICC_PROFILE\0", &[i as u8 + 1, 2][..], c].concat());
    }
    b.extend(&j[2..]);
    std::fs::write(d.f("a.jpg"), &b).unwrap();
    let lire = |p: &Path| crate::meta::analyse(&std::fs::read(p).unwrap()).unwrap();
    let depart = lire(&d.f("a.jpg"));
    assert!(depart.gps.is_some() && depart.other.contains(&"miniature"));
    for t in [Target::Webp, Target::Png] {
        let o = convertir(&d.f("a.jpg"), t).unwrap().remove(0);
        let f = lire(&o);
        assert_eq!((f.camera.clone(), f.date.clone(), f.gps.clone()), (depart.camera.clone(), depart.date.clone(), None), "{}", t.label());
        let brut = std::fs::read(&o).unwrap();
        assert!(!f.other.contains(&"miniature") && !brut.windows(9).any(|w| w == b"MINIATURE"), "{f:?}");
        assert_eq!(crate::meta::infos(&o, true).icc_lu(), Some(&icc[..]), "profil {}", t.label());
        assert_eq!(image::open(&o).unwrap().to_rgb8().dimensions(), (40, 30));
    }
    // copie retouchée : pareil ; original remplacé : la position aussi
    let mut banc = Banc::new(vec![d.f("a.jpg")]);
    banc.pleine();
    banc.a.edit_image("Pivoter à droite");
    banc.a.save_current(false);
    assert!(banc.jusqu_a(|a| a.jobs_finis()));
    let f = lire(&d.f("a (modifié).jpg"));
    assert_eq!((f.date, f.gps), (depart.date.clone(), None));
    let garde = crate::meta::infos(&d.f("a.jpg"), true);
    let p = d.f("b.jpg");
    std::fs::write(&p, &j).unwrap();
    garde.poser(&p, (40, 30)).unwrap();
    let f = lire(&p);
    assert_eq!((f.gps, f.date, f.camera), (depart.gps, depart.date, depart.camera));
    assert_eq!(image::open(&p).unwrap().to_rgb8().dimensions(), (40, 30));
}

#[test]
fn d21_boucle() {
    let r = super::ui::reprise;
    let plage = (Some(2.0), Some(8.0));
    assert_eq!((r(5.0, false, plage), r(8.1, false, plage), r(20.0, false, plage)), (None, Some(2.0), None));
    assert_eq!(r(7.98, true, plage), Some(2.0), "plage jusqu'à la fin du fichier");
    assert_eq!((r(3.0, false, (None, None)), r(9.0, true, (None, None))), (None, Some(0.0)), "sans plage : tout le fichier");
}

#[test]
fn d25_volume_a_la_souris() {
    let d = Dossier::new("d25");
    crate::media::write_wav(&crate::media::Pcm { samples: vec![0; 44100 * 4], channels: 2, rate: 44100 }, &d.f("a.wav").to_string_lossy()).unwrap();
    let mut b = Banc::new(vec![d.f("a.wav")]);
    assert!(b.jusqu_a(|a| matches!(&a.tabs[0].view, View::Media(m) if m.p.as_ref().is_some_and(|p| p.ready))));
    let zone = |b: &Banc, id: &str| b.ctx.read_response(egui::Id::unique(id.to_string())).or(b.ctx.read_response(egui::Id::unique(id))).unwrap().rect;
    let v = zone(&b, "volume");
    b.clic(pos2(v.left() + 4.0 + 40.0, v.center().y));
    let demi = b.a.s.volume.expect("mémorisé");
    assert!((demi - 0.5).abs() < 0.05, "{demi}");
    let m = zone(&b, "muet").center();
    b.clic(m);
    assert_eq!(b.a.s.volume, Some(0.0));
    b.clic(m);
    assert_eq!(b.a.s.volume, Some(demi), "le niveau d'avant");
}

#[test]
fn d26_messages() {
    let d = Dossier::new("d26");
    std::fs::write(d.f("faux.jpg"), [&[0xFF, 0xD8, 0xFF, 0xE0][..], &[0; 40]].concat()).unwrap();
    assert_eq!(crate::wic::open_any(&d.f("faux.jpg")).err().as_deref(), Some("fichier abîmé ou incomplet"));
    std::fs::write(d.f("a.pdf"), "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Count 1 /Kids [2 0 R] >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF").unwrap();
    let e = convertir(&d.f("a.pdf"), Target::Png).unwrap_err();
    assert!(!e.trim().is_empty());
}

/// Copper ou Windows ferme Viewer sans rien demander : le texte tapé n'est pas perdu.
#[test]
fn fermeture_imposee_garde_le_texte() {
    let d = Dossier::new("ferme");
    std::fs::write(d.f("a.txt"), "avant").unwrap();
    std::fs::write(d.f("b.txt"), "intact").unwrap();
    let mut b = Banc::new(vec![d.f("a.txt"), d.f("b.txt")]);
    b.image(vec![]);
    let View::Text(v) = &mut b.a.tabs[0].view else { panic!() };
    v.text = "avant, et après".into();
    assert_eq!(b.a.fermeture_imposee(), [d.f("a (modifié).txt")]);
    assert!(b.a.want_exit);
    assert_eq!(std::fs::read_to_string(d.f("a (modifié).txt")).unwrap(), "avant, et après");
    assert_eq!(std::fs::read_to_string(d.f("a.txt")).unwrap(), "avant");
}
