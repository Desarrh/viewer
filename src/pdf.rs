//! PDF via Windows.Data.Pdf (WinRT, intégré à Windows : 0 Mo embarqué).
//! Un thread dédié garde le document ouvert et rend les pages à la demande.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::Streams::{DataReader, IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Win32::System::WinRT::CreateRandomAccessStreamOnFile;
use windows::core::{HSTRING, Interface};

pub enum Msg {
    Opened { pages: u32, sizes: Vec<(f32, f32)> },
    /// `teinte` : celle appliquée à l'image (une page rendue avant un changement est jetée)
    Page { index: u32, width: u32, img: image::RgbaImage, teinte: u8 },
    Error(String),
    /// Demande abandonnée (trop ancienne) : l'app pourra la refaire
    Dropped { index: u32, width: u32 },
}

pub struct PdfWorker {
    /// Pages voulues (page, largeur en pixels), la première d'abord
    pub req: Sender<Vec<(u32, u32)>>,
    pub rx: Receiver<Msg>,
    /// Teinte de lecture des prochaines pages (`TEINTES`)
    pub teinte: Arc<AtomicU8>,
}

/// Teintes de lecture : couleur de l'encre noire et du papier blanc. 0 = telle quelle.
pub const TEINTES: [([u8; 3], [u8; 3]); 3] = [([0, 0, 0], [255, 255, 255]), ([62, 46, 32], [245, 235, 214]), ([226, 226, 222], [27, 29, 33])];

/// Applique une teinte. En sombre, la clarté est inversée mais les couleurs restent : un titre
/// bleu foncé devient bleu clair, pas orange.
pub fn teinter(img: &mut image::RgbaImage, teinte: u8) {
    let Some((encre, papier)) = TEINTES.get(teinte as usize).filter(|_| teinte > 0) else { return };
    let sombre = encre[0] > papier[0];
    // en sombre, la valeur est déjà inversée : 0 = papier
    let (bas, haut) = if sombre { (papier, encre) } else { (encre, papier) };
    let lut: [[u8; 256]; 3] = std::array::from_fn(|c| std::array::from_fn(|v| (bas[c] as f32 + v as f32 * (haut[c] as f32 - bas[c] as f32) / 255.0).round() as u8));
    for p in img.pixels_mut() {
        let d = if sombre { 255 - p[0].max(p[1]).max(p[2]) as i32 - p[0].min(p[1]).min(p[2]) as i32 } else { 0 };
        for c in 0..3 {
            p[c] = lut[c][(p[c] as i32 + d) as usize];
        }
    }
}

/// Sommaire du document : (niveau à partir de 0, titre, page à partir de 0). Vide s'il n'en a pas.
pub fn sommaire(path: &str) -> Vec<(usize, String, u32)> {
    let Ok(t) = lopdf::Document::load(path).and_then(|d| d.get_toc()) else { return Vec::new() };
    t.toc.into_iter().map(|e| (e.level.saturating_sub(1), e.title.trim().to_string(), (e.page as u32).saturating_sub(1))).filter(|e| !e.1.is_empty()).collect()
}

pub fn open(path: &str, wake: Arc<dyn Fn() + Send + Sync>, teinte: u8) -> PdfWorker {
    let teinte = Arc::new(AtomicU8::new(teinte));
    let t2 = teinte.clone();
    let (req_tx, req_rx) = channel::<Vec<(u32, u32)>>();
    let (tx, rx) = channel();
    let path = path.to_string();
    std::thread::spawn(move || {
        crate::media::init_thread();
        let doc = match load(&path) {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(Msg::Error(socle::tr!("PDF illisible : {e}", e = e)));
                wake();
                return;
            }
        };
        let pages = doc.PageCount().unwrap_or(0);
        let sizes = (0..pages)
            .map(|i| doc.GetPage(i).and_then(|p| p.Size()).map(|s| (s.Width, s.Height)).unwrap_or((612.0, 792.0)))
            .collect();
        let _ = tx.send(Msg::Opened { pages, sizes });
        wake();
        // Au plus 8 demandes : le dernier lot d'abord, du haut vers le bas (défilement rapide : les
        // pages déjà quittées ne sont pas rendues). Les autres sont rendues à l'app.
        let mut queue: Vec<(u32, u32)> = Vec::new();
        loop {
            if queue.is_empty() {
                match req_rx.recv() {
                    Ok(r) => queue.extend(r.into_iter().rev()),
                    Err(_) => break,
                }
            }
            while let Ok(r) = req_rx.try_recv() {
                queue.extend(r.into_iter().rev());
            }
            if queue.len() > 8 {
                for (index, width) in queue.drain(..queue.len() - 8) {
                    let _ = tx.send(Msg::Dropped { index, width });
                }
            }
            let Some((index, width)) = queue.pop() else { continue };
            match render(&doc, index, width) {
                Ok(mut img) => {
                    let teinte = t2.load(Ordering::Relaxed);
                    teinter(&mut img, teinte);
                    let _ = tx.send(Msg::Page { index, width, img, teinte });
                }
                Err(e) => {
                    let _ = tx.send(Msg::Error(socle::tr!("page {p} : {e}", p = index + 1, e = e)));
                }
            }
            wake();
        }
    });
    PdfWorker { req: req_tx, rx, teinte }
}

fn load(path: &str) -> windows::core::Result<PdfDocument> {
    // WinRT exige un chemin absolu avec des « \ ».
    let abs = std::path::absolute(path).map(|p| p.to_string_lossy().replace('/', "\\")).unwrap_or_else(|_| path.replace('/', "\\"));
    // Pas de `StorageFile` : il demande à Windows ses dossiers, et si le pilote graphique se charge
    // au même moment (une vidéo ouverte avec le PDF), les deux s'attendent pour toujours.
    let flux: IRandomAccessStream = unsafe { CreateRandomAccessStreamOnFile(&HSTRING::from(abs), 0)? }; // 0 : lecture
    PdfDocument::LoadFromStreamAsync(&flux)?.join()
}

/// Encodeur BMP de Windows (`BitmapEncoder::BmpEncoderId`).
const BMP: windows::core::GUID = windows::core::GUID::from_u128(0x69be8bb4_d66d_47c8_865a_ed1589433782);

pub fn render(doc: &PdfDocument, index: u32, width: u32) -> Result<image::RgbaImage, String> {
    let r = || -> windows::core::Result<Vec<u8>> {
        let page = doc.GetPage(index)?;
        let stream = InMemoryRandomAccessStream::new()?;
        let opts = PdfPageRenderOptions::new()?;
        opts.SetDestinationWidth(width)?;
        opts.SetBitmapEncoderId(BMP)?; // sans compression : le PNG coûtait 10 ms de décodage par page
        page.RenderWithOptionsToStreamAsync(&stream, &opts)?.join()?;
        let size = stream.Size()? as u32;
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        let op = reader.LoadAsync(size)?;
        op.cast::<windows_future::IAsyncOperation<u32>>()?.join()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf)?;
        Ok(buf)
    };
    let bytes = r().map_err(|e| crate::convert::message(&e))?;
    image::load_from_memory(&bytes).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

/// Texte de chaque page (lopdf : Windows.Data.Pdf ne donne que des images).
/// Les PDF scannés (images seules) renvoient des pages vides.
pub fn page_texts(path: &str) -> Result<Vec<String>, String> {
    let doc = lopdf::Document::load(path).map_err(|e| socle::tr!("texte illisible : {e}", e = e))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    Ok(pages
        .iter()
        .map(|n| {
            let t = doc.extract_text(&[*n]).unwrap_or_default();
            // lopdf met souvent un retour à la ligne par fragment : on recolle les lignes.
            t.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
        })
        .collect())
}

/// Exporte toutes les pages dans `out_dir` (« page-001.png ») avec `ecrire`.
pub fn exporter(path: &str, out_dir: &std::path::Path, width: u32, ext: &str, ecrire: &dyn Fn(&image::RgbaImage, &std::path::Path) -> Result<(), String>, progress: &dyn Fn(f32)) -> Result<(), String> {
    let doc = load(path).map_err(|e| crate::convert::message(&e))?;
    let n = doc.PageCount().map_err(|e| crate::convert::message(&e))?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    for i in 0..n {
        let img = render(&doc, i, width)?;
        ecrire(&img, &out_dir.join(format!("page-{:03}.{ext}", i + 1)))?;
        progress((i + 1) as f32 / n as f32);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teintes() {
        let px = |c: [u8; 3], t: u8| {
            let mut i = image::RgbaImage::from_pixel(1, 1, image::Rgba([c[0], c[1], c[2], 255]));
            teinter(&mut i, t);
            [i[(0, 0)][0], i[(0, 0)][1], i[(0, 0)][2]]
        };
        for t in 1..3u8 {
            assert_eq!(px([0, 0, 0], t), TEINTES[t as usize].0, "encre");
            assert_eq!(px([255, 255, 255], t), TEINTES[t as usize].1, "papier");
        }
        let bleu = px([20, 40, 140], 2);
        assert!(bleu[2] > bleu[0] && bleu[2] > 150, "un bleu foncé devient un bleu clair : {bleu:?}");
        assert_eq!(px([9, 8, 7], 0), [9, 8, 7]);
    }
}
