//! Mods: folders in `mods/` that restyle and extend the whole browser.
//!
//! ```text
//! mods/<id>/mod.toml     name, description, version, matches, [[preferences]]
//! mods/<id>/ui.css       styles for the browser interface (layout, colours, hiding things)
//! mods/<id>/ui.js        scripts for the interface (QB API)
//! mods/<id>/content.css  styles injected into sites matching `matches`
//! mods/<id>/content.js   scripts injected into sites matching `matches`
//! ```
//! See docs/MODS.md.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Manifest {
    name: String,
    description: String,
    version: String,
    author: String,
    matches: Vec<String>,
    preferences: Vec<Preference>,
}

/// A user-tweakable mod option, shown in Settings → Mods.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preference {
    pub key: String,
    pub label: String,
    /// "checkbox" | "text" | "number" | "color" | "select"
    #[serde(rename = "type")]
    pub kind: String,
    pub default: serde_json::Value,
    pub options: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub author: String,
    pub enabled: bool,
    pub preferences: Vec<Preference>,
    /// Current values: config `[mod_prefs]` over the mod's defaults.
    pub values: BTreeMap<String, serde_json::Value>,
}

#[derive(Default)]
pub struct Mods {
    pub list: Vec<ModInfo>,
    /// Initialization script for sites (empty if no mod has content parts).
    pub content_script: String,
    pub ui_js: String,
    pub ui_css: String,
}

const MATCHER: &str = r#"const __qbMatch=(ps,u)=>ps.length===0||ps.some(p=>{if(p==="<all_urls>")return true;return new RegExp("^"+p.replace(/[.+?^${}()|[\]\\]/g,"\\$&").replace(/\*/g,".*")+"$").test(u)});"#;

impl Mods {
    pub fn load(
        dir: &Path,
        enabled: bool,
        disabled: &[String],
        prefs: &BTreeMap<String, serde_json::Value>,
    ) -> Mods {
        let mut out = Mods::default();
        let Ok(rd) = std::fs::read_dir(dir) else { return out };
        let mut dirs: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();

        let mut content = String::new();
        for path in dirs {
            let id = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let Ok(text) = std::fs::read_to_string(path.join("mod.toml")) else { continue };
            let m: Manifest = toml::from_str(&text).unwrap_or_default();
            let on = enabled && !disabled.contains(&id);

            let values = m
                .preferences
                .iter()
                .map(|p| {
                    let v = prefs
                        .get(&format!("{id}.{}", p.key))
                        .cloned()
                        .unwrap_or_else(|| p.default.clone());
                    (p.key.clone(), v)
                })
                .collect();

            out.list.push(ModInfo {
                name: if m.name.is_empty() { id.clone() } else { m.name.clone() },
                description: m.description.clone(),
                version: m.version.clone(),
                author: m.author.clone(),
                enabled: on,
                preferences: m.preferences.clone(),
                values,
                id: id.clone(),
            });
            if !on {
                continue;
            }

            let read = |f: &str| std::fs::read_to_string(path.join(f)).ok();
            let idj = serde_json::to_string(&id).unwrap_or_default();
            let (js, css) = (read("content.js"), read("content.css"));
            if js.is_some() || css.is_some() {
                let patterns = serde_json::to_string(&m.matches).unwrap_or_else(|_| "[]".into());
                content.push_str(&format!("(()=>{{if(!__qbMatch({patterns},location.href))return;"));
                if let Some(css) = css {
                    let css = serde_json::to_string(&css).unwrap_or_default();
                    content.push_str(&format!(
                        "const s=document.createElement('style');s.dataset.qbMod={idj};s.textContent={css};\
                         (document.head||document.documentElement).appendChild(s);"
                    ));
                }
                if let Some(js) = js {
                    content.push_str(&format!("try{{{js}\n}}catch(e){{console.error('[QBrowser mod '+{idj}+']',e)}}"));
                }
                content.push_str("})();\n");
            }
            if let Some(js) = read("ui.js") {
                out.ui_js.push_str(&format!(
                    "(()=>{{const MOD={idj};const pref=k=>QB.modPref(MOD,k);try{{{js}\n}}catch(e){{console.error('[mod '+MOD+']',e)}}}})();\n"
                ));
            }
            if let Some(css) = read("ui.css") {
                out.ui_css.push_str(&format!("/* mod: {id} */\n{css}\n"));
            }
        }
        if !content.is_empty() {
            out.content_script = format!("(()=>{{{MATCHER}\n{content}}})();");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_mods_with_prefs() {
        let dir = std::env::temp_dir().join(format!("qb-mods-{}", std::process::id()));
        let m = dir.join("demo");
        std::fs::create_dir_all(&m).unwrap();
        std::fs::write(
            m.join("mod.toml"),
            "name = \"Demo\"\nmatches = [\"https://x.com/*\"]\n[[preferences]]\nkey = \"size\"\ntype = \"number\"\ndefault = 3\n",
        )
        .unwrap();
        std::fs::write(m.join("ui.css"), "#urlbar{display:none}").unwrap();
        std::fs::write(m.join("content.css"), "body{color:red}").unwrap();
        std::fs::create_dir_all(dir.join("off")).unwrap();
        std::fs::write(dir.join("off/mod.toml"), "name = \"Off\"").unwrap();
        std::fs::write(dir.join("off/ui.css"), "#off{}").unwrap();

        let mut prefs = BTreeMap::new();
        prefs.insert("demo.size".to_string(), serde_json::json!(7));
        let mods = Mods::load(&dir, true, &["off".to_string()], &prefs);
        assert_eq!(mods.list.len(), 2);
        assert_eq!(mods.list[0].values["size"], serde_json::json!(7));
        assert!(mods.ui_css.contains("#urlbar") && !mods.ui_css.contains("#off"));
        assert!(mods.content_script.contains("https://x.com/*"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
