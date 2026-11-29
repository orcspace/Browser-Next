//! Portable paths and persisted state (session, history). Nothing is written
//! outside the application folder and the configured data folder.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Paths {
    pub app: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    pub webview: PathBuf,
    pub session: PathBuf,
    pub history: PathBuf,
    pub mods: PathBuf,
    pub extensions: PathBuf,
    pub runtime: PathBuf,
}

impl Paths {
    pub fn app_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn new(app: PathBuf, data_dir: &str) -> Paths {
        let data = resolve(&app, if data_dir.trim().is_empty() { "data" } else { data_dir });
        Paths {
            config: app.join("qbrowser.toml"),
            webview: data.join("webview"),
            session: data.join("session.json"),
            history: data.join("history.json"),
            mods: app.join("mods"),
            extensions: app.join("extensions"),
            runtime: app.join("runtime"),
            data,
            app,
        }
    }

    pub fn ensure(&self) {
        for d in [&self.data, &self.webview, &self.mods, &self.extensions] {
            let _ = std::fs::create_dir_all(d);
        }
    }
}

pub fn resolve(base: &Path, p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    if p.is_absolute() {
        p
    } else {
        base.join(p)
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Write via a temp file + rename so a crash never leaves a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(tmp, path)
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(path: &Path, v: &T) {
    if let Ok(b) = serde_json::to_vec(v) {
        let _ = write_atomic(path, &b);
    }
}

// ── Session ──────────────────────────────────────────────────────────────

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<SavedTab>,
    pub active: Option<usize>,
    pub sidebar_collapsed: bool,
    pub window: Option<WindowGeom>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub favicon: String,
    pub pinned: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct WindowGeom {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub maximized: bool,
}

impl Session {
    pub fn load(path: &Path) -> Session {
        read_json(path)
    }
    pub fn save(&self, path: &Path) {
        write_json(path, self)
    }
}

// ── History ──────────────────────────────────────────────────────────────

#[derive(Clone, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub visits: u32,
    pub last: u64,
}

#[derive(Default)]
pub struct History {
    entries: Vec<Visit>,
    max: usize,
    pub dirty: bool,
}

#[derive(Serialize)]
pub struct HistoryMatch<'a> {
    pub url: &'a str,
    pub title: &'a str,
}

impl History {
    pub fn load(path: &Path, max: usize) -> History {
        let entries: Vec<Visit> = read_json(path);
        History { entries, max: max.max(100), dirty: false }
    }

    pub fn save(&mut self, path: &Path) {
        if self.dirty {
            write_json(path, &self.entries);
            self.dirty = false;
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.dirty = true;
    }

    pub fn visit(&mut self, url: &str) {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return;
        }
        let t = now();
        match self.entries.iter_mut().find(|v| v.url == url) {
            Some(v) => {
                v.visits = v.visits.saturating_add(1);
                v.last = t;
            }
            None => {
                self.entries.push(Visit { url: url.into(), title: String::new(), visits: 1, last: t });
                if self.entries.len() > self.max {
                    // Drop the least valuable tenth in one go instead of on every visit.
                    self.entries.sort_by_key(|v| std::cmp::Reverse(score(v, t)));
                    self.entries.truncate(self.max - self.max / 10);
                }
            }
        }
        self.dirty = true;
    }

    pub fn set_title(&mut self, url: &str, title: &str) {
        if let Some(v) = self.entries.iter_mut().find(|v| v.url == url) {
            if v.title != title {
                v.title = title.into();
                self.dirty = true;
            }
        }
    }

    /// Ranked matches: every whitespace-separated term must occur in url or title.
    pub fn search(&self, q: &str, limit: usize) -> Vec<HistoryMatch<'_>> {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let terms: Vec<&str> = q.split_whitespace().collect();
        let t = now();
        let mut hits: Vec<(u64, &Visit)> = self
            .entries
            .iter()
            .filter_map(|v| {
                let url = v.url.to_lowercase();
                let title = v.title.to_lowercase();
                if !terms.iter().all(|term| url.contains(term) || title.contains(term)) {
                    return None;
                }
                let host = strip_scheme(&url);
                let bonus = if host.starts_with(&q) || host.starts_with(&format!("www.{q}")) { 1000 } else { 0 };
                Some((score(v, t) + bonus, v))
            })
            .collect();
        hits.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
        hits.into_iter()
            .take(limit)
            .map(|(_, v)| HistoryMatch { url: &v.url, title: &v.title })
            .collect()
    }
}

fn strip_scheme(url: &str) -> &str {
    url.split_once("://").map(|(_, r)| r).unwrap_or(url)
}

/// Frecency: visit count decayed by age.
fn score(v: &Visit, now: u64) -> u64 {
    let days = now.saturating_sub(v.last) / 86_400;
    let decay = match days {
        0..=3 => 100,
        4..=14 => 70,
        15..=31 => 50,
        32..=90 => 30,
        _ => 10,
    };
    v.visits as u64 * decay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_ranks_and_filters() {
        let mut h = History { entries: Vec::new(), max: 100, dirty: false };
        h.visit("https://www.youtube.com/");
        h.visit("https://www.youtube.com/");
        h.visit("https://github.com/orcspace");
        h.visit("about:blank");
        h.set_title("https://github.com/orcspace", "orcspace on GitHub");
        assert_eq!(h.entries.len(), 2, "non-web urls are not recorded");
        assert_eq!(h.search("you", 5)[0].url, "https://www.youtube.com/");
        assert_eq!(h.search("orcspace github", 5).len(), 1);
        assert!(h.search("nothing", 5).is_empty());
    }

    #[test]
    fn history_is_capped() {
        let mut h = History { entries: Vec::new(), max: 100, dirty: false };
        for i in 0..250 {
            h.visit(&format!("https://site{i}.example/"));
        }
        assert!(h.entries.len() <= 100);
    }

    #[test]
    fn data_dir_resolution() {
        let app = PathBuf::from(if cfg!(windows) { r"C:\QB" } else { "/qb" });
        assert_eq!(Paths::new(app.clone(), "data").data, app.join("data"));
        assert_eq!(Paths::new(app.clone(), "").data, app.join("data"));
        let abs = if cfg!(windows) { r"D:\Data" } else { "/data" };
        assert_eq!(Paths::new(app, abs).data, PathBuf::from(abs));
    }
}
