//! Sous-titres externes .srt / .vtt (chargés à côté de la vidéo ou glissés dessus).

use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

fn ts(s: &str) -> Option<f64> {
    // 00:01:02,345 · 01:02.345 · 00:01:02.345
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.as_slice() {
        [h, m, s] => (h.parse::<f64>().ok()?, m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        [m, s] => (0.0, m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        _ => return None,
    };
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Retire les balises connues (<i>, </b>, <font …>, <c.jaune>, <v Nom>, <00:01.500>, {\an8}) ; un
/// « < » ou une accolade du texte (« <3 », « a < b ») reste. ASS : tout ce qui est entre accolades.
fn clean(t: &str, ass: bool) -> String {
    let balise = |c: &str| {
        let nom = c[1..c.len() - 1].trim_start_matches('/').trim_end_matches('/');
        if c.starts_with('{') {
            return ass || nom.starts_with('\\');
        }
        let mot = nom.split([' ', '.', '\t', '\n']).next().unwrap_or_default().to_ascii_lowercase();
        matches!(mot.as_str(), "i" | "b" | "u" | "s" | "c" | "v" | "font" | "span" | "lang" | "ruby" | "rt") || ts(nom).is_some()
    };
    let (mut out, mut reste) = (String::new(), t);
    while let Some(i) = reste.find(['<', '{']) {
        out.push_str(&reste[..i]);
        reste = &reste[i..];
        let n = reste.find(if reste.starts_with('<') { '>' } else { '}' }).filter(|n| balise(&reste[..=*n]));
        if n.is_none() {
            out.push_str(&reste[..1]);
        }
        reste = &reste[n.unwrap_or(0) + 1..];
    }
    out.push_str(reste);
    out.trim().to_string()
}

pub fn parse(text: &str) -> Vec<Cue> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut cues = Vec::new();
    for block in text.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let Some(i) = lines.iter().position(|l| l.contains("-->")) else { continue };
        let mut it = lines[i].split("-->");
        let (Some(a), Some(b)) = (it.next(), it.next()) else { continue };
        // la fin peut être suivie de réglages VTT (« align:start »)
        let b = b.split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (ts(a), ts(b)) else { continue };
        let body = clean(&lines[i + 1..].join("\n"), false);
        if !body.is_empty() {
            cues.push(Cue { start, end, text: body });
        }
    }
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    cues
}

/// Réplique d'une piste intégrée : texte SRT tel quel, ou ligne ASS de Matroska
/// (« 12,0,Style,Nom,0,0,0,,Le texte\Nsuite »), dont seul le texte est gardé.
pub fn replique(brut: &str, ass: bool, start: f64, end: f64) -> Option<Cue> {
    let brut = brut.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let t = if ass { brut.splitn(9, ',').last()?.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " ") } else { brut.to_string() };
    let text = clean(&t, ass);
    (!text.is_empty() && end > start).then_some(Cue { start, end, text })
}

pub fn load(path: &Path) -> Option<Vec<Cue>> {
    if std::fs::metadata(path).ok()?.len() > 20 << 20 {
        return None; // un fichier de sous-titres de plus de 20 Mo n'en est pas un
    }
    let bytes = std::fs::read(path).ok()?;
    // comme un fichier texte : UTF-8, UTF-16 ou Windows-1252
    let text = crate::textdoc::decode(&bytes, false)?.text;
    let c = parse(&text);
    if c.is_empty() { None } else { Some(c) }
}

/// Sous-titres à côté de la vidéo : « film.srt », « film.fr.srt », « film.vtt »…
pub fn find_sidecar(video: &Path) -> Option<PathBuf> {
    let dir = video.parent()?;
    let stem = video.file_stem()?.to_string_lossy().to_lowercase();
    let mut best: Option<PathBuf> = None;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext != "srt" && ext != "vtt" {
            continue;
        }
        let s = p.file_stem().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if s == stem {
            return Some(p);
        }
        if s.starts_with(&format!("{stem}.")) {
            // préfère le français
            if s.ends_with(".fr") || best.is_none() {
                best = Some(p);
            }
        }
    }
    best
}

/// Répliques qui contiennent `q` (sans tenir compte de la casse ni des accents) : leurs débuts (s).
pub fn find(cues: &[Cue], q: &str) -> Vec<f64> {
    let q = socle::fuzzy::fold(q.trim());
    if q.is_empty() {
        return Vec::new();
    }
    cues.iter().filter(|c| socle::fuzzy::fold(&c.text).contains(&q)).map(|c| c.start).collect()
}

/// Texte de toutes les répliques (mots proposés par l'autocomplétion).
pub fn all_text(cues: &[Cue]) -> String {
    cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\n")
}

pub fn at(cues: &[Cue], t: f64) -> Option<&str> {
    let i = cues.partition_point(|c| c.start <= t);
    cues[..i].iter().rev().take(4).find(|c| t < c.end).map(|c| c.text.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repliques_integrees() {
        let t = |s: &str, ass: bool| replique(s, ass, 1.0, 2.0).map(|c| c.text);
        assert_eq!(t("<i>Bonjour</i>, ça va ?\n", false).as_deref(), Some("Bonjour, ça va ?"));
        assert_eq!(t("12,0,Default,,0,0,0,,{\\an8}Oui,\\Nenfin, presque", true).as_deref(), Some("Oui,\nenfin, presque"));
        assert_eq!(t("1, 2, 3, 4, 5, 6, 7, 8, partez !", false).as_deref(), Some("1, 2, 3, 4, 5, 6, 7, 8, partez !"));
        assert_eq!(t("  \0", false), None);
        assert!(replique("x", false, 2.0, 2.0).is_none());
    }
}
