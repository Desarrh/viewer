//! Gérer le fichier ouvert : Corbeille (annulable), renommer, montrer dans Files.
//! Tout s'appelle sur un fil : un lecteur vidéo ou PDF met un instant à lâcher son fichier.

use socle::tr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Recommence pendant 3 s au plus : le fichier vient d'être fermé, Windows le tient encore un peu.
fn insister<T>(mut f: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let fin = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        match f() {
            Err(_) if std::time::Instant::now() < fin => std::thread::sleep(Duration::from_millis(150)),
            r => return r,
        }
    }
}

/// Met le fichier à la Corbeille. Renvoie sa place dans la Corbeille (pour l'en sortir). Jamais
/// d'effacement définitif : sans Corbeille (disque réseau, clé USB), c'est une erreur.
pub fn recycler(p: &Path) -> Result<PathBuf, String> {
    if crate::discret() {
        // essais : une fausse Corbeille dans le dossier temporaire, jamais celle de l'utilisateur
        let d = std::env::temp_dir().join("ViewerTest").join("Corbeille");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let cible = d.join(format!("{t}-{}", p.file_name().unwrap_or_default().to_string_lossy()));
        return insister(|| std::fs::rename(p, &cible).map_err(|e| e.to_string())).map(|_| cible);
    }
    insister(|| corbeille::envoyer(p))
}

/// Sort un fichier de la Corbeille et le remet à sa place, si elle est toujours libre.
pub fn restaurer(dans: &Path, origine: &Path) -> Result<(), String> {
    deplacer(dans, origine)?;
    // « $R1234.jpg » est le fichier, « $I1234.jpg » sa fiche : sans elle, plus d'entrée fantôme
    if let Some(n) = dans.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R")) {
        let _ = std::fs::remove_file(dans.with_file_name(format!("$I{n}")));
    }
    Ok(())
}

/// Renomme sans jamais écraser (changer seulement la casse est permis).
pub fn deplacer(de: &Path, vers: &Path) -> Result<(), String> {
    let meme = de.to_string_lossy().to_lowercase() == vers.to_string_lossy().to_lowercase();
    if !meme && vers.exists() {
        return Err(deja_pris(vers));
    }
    insister(|| std::fs::rename(de, vers).map_err(|e| e.to_string()))
}

fn deja_pris(p: &Path) -> String {
    tr!("« {f} » existe déjà dans ce dossier.", f = p.file_name().unwrap_or_default().to_string_lossy())
}

/// Nouveau chemin pour le nom tapé, ou ce qui ne va pas.
pub fn nouveau_nom(de: &Path, nom: &str) -> Result<PathBuf, String> {
    let nom = nom.trim().trim_end_matches('.');
    if nom.is_empty() {
        return Err(tr!("Donnez un nom au fichier.").into());
    }
    if nom.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c)) {
        return Err(tr!("Interdits dans un nom : {c}", c = r#"\ / : * ? " < > |"#));
    }
    let vers = de.with_file_name(nom);
    if de.to_string_lossy().to_lowercase() != vers.to_string_lossy().to_lowercase() && vers.exists() {
        return Err(deja_pris(&vers));
    }
    Ok(vers)
}

/// Files, s'il est installé (cherché une seule fois).
pub fn files() -> Option<&'static Path> {
    static F: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    F.get_or_init(|| socle::voisines::trouver(&["explorateur"], &["Files.exe", "explorateur.exe"])).as_deref()
}

/// Montre le fichier, sélectionné, dans Files, sinon dans l'Explorateur Windows.
pub fn montrer(p: &Path) {
    use std::os::windows::process::CommandExt;
    if crate::discret() {
        return;
    }
    let mut c = std::process::Command::new(files().unwrap_or(Path::new("explorer.exe")));
    let _ = if files().is_some() { c.arg("/select").arg(p).spawn() } else { c.raw_arg(format!("/select,\"{}\"", p.display())).spawn() };
}

mod corbeille {
    use super::*;
    use std::sync::{Arc, Mutex};
    use windows::Win32::Foundation::E_ABORT;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    use windows::core::*;

    /// Refuse tout effacement définitif et note la place du fichier dans la Corbeille.
    #[implement(IFileOperationProgressSink)]
    struct Suivi(Arc<Mutex<Option<PathBuf>>>);

    impl IFileOperationProgressSink_Impl for Suivi_Impl {
        fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
            // Windows dit ici s'il va recycler ; sinon il effacerait pour de bon
            if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 { Err(E_ABORT.into()) } else { Ok(()) }
        }
        fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, _: HRESULT, cree: Ref<IShellItem>) -> Result<()> {
            if let Some(i) = cree.as_ref() {
                unsafe {
                    let n = i.GetDisplayName(SIGDN_FILESYSPATH)?;
                    *self.0.lock().unwrap() = n.to_string().ok().map(PathBuf::from);
                    CoTaskMemFree(Some(n.0 as _));
                }
            }
            Ok(())
        }
        fn StartOperations(&self) -> Result<()> { Ok(()) }
        fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
        fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
        fn ResetTimer(&self) -> Result<()> { Ok(()) }
        fn PauseTimer(&self) -> Result<()> { Ok(()) }
        fn ResumeTimer(&self) -> Result<()> { Ok(()) }
    }

    pub fn envoyer(p: &Path) -> std::result::Result<PathBuf, String> {
        let place = Arc::new(Mutex::new(None));
        let r = (|| -> Result<()> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
                op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOFX_EARLYFAILURE | FOFX_RECYCLEONDELETE)?;
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p), None)?;
                let suivi: IFileOperationProgressSink = Suivi(place.clone()).into();
                op.DeleteItem(&item, &suivi)?;
                op.PerformOperations()
            }
        })();
        let place = place.lock().unwrap().take();
        match place {
            Some(q) => Ok(q),
            None if p.exists() => Err(match r {
                Err(e) if e.code() != E_ABORT => e.message(),
                _ => tr!("pas de Corbeille sur ce disque, rien n'a été supprimé").into(),
            }),
            None => Ok(PathBuf::new()), // à la Corbeille, mais sa place n'est pas connue : pas d'annulation
        }
    }

    /// Vraie Corbeille, avec un fichier du test seulement, remis à sa place aussitôt.
    /// À lancer à la main : `cargo test vraie_corbeille -- --ignored`
    #[test]
    #[ignore]
    fn vraie_corbeille() {
        let f = std::env::temp_dir().join(format!("viewer-corbeille-{}.txt", std::process::id()));
        std::fs::write(&f, "essai").unwrap();
        let q = envoyer(&f).unwrap();
        assert!(!f.exists() && q.exists(), "{}", q.display());
        restaurer(&q, &f).unwrap();
        assert!(f.exists() && !q.exists());
        std::fs::remove_file(f).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renommer_sans_ecraser() {
        let d = std::env::temp_dir().join(format!("viewer-renommer-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.txt"), d.join("b.txt"));
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        assert!(nouveau_nom(&a, " ").is_err() && nouveau_nom(&a, "x/y").is_err() && nouveau_nom(&a, "x:y").is_err());
        assert!(nouveau_nom(&a, "B.TXT").is_err(), "déjà pris, casse ignorée");
        assert!(deplacer(&a, &b).is_err());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b");
        let c = nouveau_nom(&a, "A.txt").unwrap();
        deplacer(&a, &c).unwrap();
        assert!(std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name() == "A.txt"));
        restaurer(&c, &a).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
