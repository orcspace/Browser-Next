//! `qbrowser.toml`: loading with defaults, and comment-preserving edits.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use toml_edit::{value, ArrayOfTables, DocumentMut, Item, Table};

pub const DEFAULT_CONFIG: &str = include_str!("default_config.toml");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub appearance: Appearance,
    pub search: Search,
    pub performance: Performance,
    pub extensions: Extensions,
    pub mods: Mods,
    pub mod_prefs: BTreeMap<String, serde_json::Value>,
    pub keys: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub data_dir: String,
    pub restore_session: bool,
    pub downloads_dir: String,
    pub ask_download: bool,
    pub user_agent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub style: String,
    pub backdrop: String,
    pub background: String,
    pub opacity: f64,
    pub accent: String,
    pub window_controls: String,
    pub site_theme: String,
    pub sidebar_width: u32,
    pub content_margin: u32,
    pub corner_radius: u32,
    pub font: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Search {
    pub default: String,
    pub suggestions: bool,
    pub engines: Vec<Engine>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Engine {
    pub name: String,
    pub keyword: String,
    pub url: String,
    pub suggest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Performance {
    pub suspend_after_secs: u64,
    pub unload_after_secs: u64,
    pub max_history: usize,
    pub extra_browser_args: String,
    pub devtools: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Extensions {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Mods {
    pub enabled: bool,
    pub disabled: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: General::default(),
            appearance: Appearance::default(),
            search: Search::default(),
            performance: Performance::default(),
            extensions: Extensions::default(),
            mods: Mods::default(),
            mod_prefs: BTreeMap::new(),
            keys: template().keys,
        }
    }
}

/// Lists (engines, keys) come from the shipped template so they are defined once.
#[derive(Deserialize)]
struct Template {
    search: TemplateSearch,
    keys: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct TemplateSearch {
    engines: Vec<Engine>,
}
fn template() -> Template {
    toml::from_str(DEFAULT_CONFIG).expect("default_config.toml is valid")
}

impl Default for General {
    fn default() -> Self {
        Self {
            data_dir: "data".into(),
            restore_session: true,
            downloads_dir: String::new(),
            ask_download: false,
            user_agent: String::new(),
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            style: "transparent".into(),
            backdrop: "acrylic".into(),
            background: "#121212".into(),
            opacity: 0.45,
            accent: "#5e8f4e".into(),
            window_controls: "mac".into(),
            site_theme: "dark".into(),
            sidebar_width: 240,
            content_margin: 8,
            corner_radius: 10,
            font: String::new(),
        }
    }
}

impl Default for Search {
    fn default() -> Self {
        Self { default: "g".into(), suggestions: true, engines: template().search.engines }
    }
}

impl Default for Performance {
    fn default() -> Self {
        Self {
            suspend_after_secs: 300,
            unload_after_secs: 1800,
            max_history: 5000,
            extra_browser_args: String::new(),
            devtools: true,
        }
    }
}

impl Default for Extensions {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Default for Mods {
    fn default() -> Self {
        Self { enabled: true, disabled: Vec::new() }
    }
}

impl Config {
    /// Reads the config, creating it from the template when missing.
    /// A broken file never prevents start-up: defaults are used and the error returned.
    pub fn load(path: &Path) -> (Config, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(_) => {
                let _ = std::fs::write(path, DEFAULT_CONFIG);
                DEFAULT_CONFIG.to_string()
            }
        };
        match toml::from_str::<Config>(&text) {
            Ok(mut cfg) => {
                cfg.fill_missing_keys();
                (cfg, None)
            }
            Err(e) => (Config::default(), Some(format!("Ошибка в qbrowser.toml: {e}"))),
        }
    }

    /// A user `[keys]` table replaces the default one entirely; keep unset defaults.
    fn fill_missing_keys(&mut self) {
        let t = template();
        for (k, v) in t.keys {
            self.keys.entry(k).or_insert(v);
        }
        if self.search.engines.is_empty() {
            self.search.engines = t.search.engines;
        }
    }

    pub fn engine(&self, keyword: &str) -> Option<&Engine> {
        self.search.engines.iter().find(|e| e.keyword == keyword)
    }

    pub fn default_engine(&self) -> Option<&Engine> {
        self.engine(&self.search.default).or(self.search.engines.first())
    }
}

/// Comment-preserving editor for the config file.
pub struct ConfigEditor {
    doc: DocumentMut,
}

impl ConfigEditor {
    pub fn open(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).unwrap_or_else(|_| DEFAULT_CONFIG.to_string());
        let doc = text.parse::<DocumentMut>().map_err(|e| e.to_string())?;
        Ok(Self { doc })
    }

    /// Sets `section.key` from a JSON value (string, bool, number or string array).
    pub fn set(&mut self, section: &str, key: &str, v: &serde_json::Value) -> Result<(), String> {
        let table = self.table(section)?;
        let item = match v {
            serde_json::Value::Bool(b) => value(*b),
            serde_json::Value::String(s) => value(s.as_str()),
            serde_json::Value::Number(n) if n.is_i64() => value(n.as_i64().unwrap_or(0)),
            serde_json::Value::Number(n) => value(n.as_f64().unwrap_or(0.0)),
            serde_json::Value::Array(a) => {
                let mut arr = toml_edit::Array::new();
                for s in a.iter().filter_map(|x| x.as_str()) {
                    arr.push(s);
                }
                value(arr)
            }
            _ => return Err("неподдерживаемое значение".into()),
        };
        // Keep the decor (comments) of an existing value.
        match table.get_mut(key).and_then(Item::as_value_mut) {
            Some(old) => {
                let decor = old.decor().clone();
                *old = item.into_value().map_err(|_| "bad value")?;
                *old.decor_mut() = decor;
            }
            None => {
                table.insert(key, item);
            }
        }
        Ok(())
    }

    pub fn set_engines(&mut self, engines: &[Engine]) -> Result<(), String> {
        let search = self.table("search")?;
        let mut aot = ArrayOfTables::new();
        for e in engines {
            let mut t = Table::new();
            t.insert("name", value(e.name.as_str()));
            t.insert("keyword", value(e.keyword.as_str()));
            t.insert("url", value(e.url.as_str()));
            t.insert("suggest", value(e.suggest.as_str()));
            aot.push(t);
        }
        search.insert("engines", Item::ArrayOfTables(aot));
        Ok(())
    }

    fn table(&mut self, section: &str) -> Result<&mut Table, String> {
        if !self.doc.contains_table(section) {
            self.doc.insert(section, Item::Table(Table::new()));
        }
        self.doc[section].as_table_mut().ok_or_else(|| format!("[{section}] не таблица"))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        crate::store::write_atomic(path, self.doc.to_string().as_bytes()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_matches_defaults() {
        let parsed: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        let a = serde_json::to_value(&parsed).unwrap();
        let b = serde_json::to_value(Config::default()).unwrap();
        assert_eq!(a, b, "default_config.toml and Default impls drifted apart");
    }

    #[test]
    fn partial_config_keeps_defaults() {
        let dir = std::env::temp_dir().join(format!("qb-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("qbrowser.toml");
        std::fs::write(&path, "[appearance]\nstyle = \"dark\"\n[keys]\nnew_tab = \"Ctrl+N\"\n").unwrap();
        let (cfg, err) = Config::load(&path);
        assert!(err.is_none());
        assert_eq!(cfg.appearance.style, "dark");
        assert_eq!(cfg.appearance.sidebar_width, 240);
        assert_eq!(cfg.keys["new_tab"], "Ctrl+N");
        assert_eq!(cfg.keys["close_tab"], "Ctrl+W");
        assert_eq!(cfg.default_engine().unwrap().name, "Google");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn editor_preserves_comments() {
        let dir = std::env::temp_dir().join(format!("qb-ed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("qbrowser.toml");
        std::fs::write(&path, DEFAULT_CONFIG).unwrap();
        let mut ed = ConfigEditor::open(&path).unwrap();
        ed.set("appearance", "opacity", &serde_json::json!(0.8)).unwrap();
        ed.set("mod_prefs", "clock.seconds", &serde_json::json!(true)).unwrap();
        ed.set_engines(&[Engine { name: "X".into(), keyword: "x".into(), url: "https://x/?q=%s".into(), suggest: String::new() }]).unwrap();
        ed.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Тема:"), "comments kept");
        let (cfg, err) = Config::load(&path);
        assert!(err.is_none(), "{err:?}");
        assert_eq!(cfg.appearance.opacity, 0.8);
        assert_eq!(cfg.mod_prefs["clock.seconds"], serde_json::json!(true));
        assert_eq!(cfg.search.engines.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
