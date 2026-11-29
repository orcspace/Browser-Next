#![cfg_attr(windows, windows_subsystem = "windows")]

#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod app;
mod config;
mod extensions;
mod keys;
mod mods;
mod search;
mod store;
#[cfg(windows)]
mod win;

/// Everything that reaches the event loop from callbacks and threads.
#[cfg(windows)]
pub enum UserEvent {
    /// JSON message from the browser interface.
    Ui(String),
    Title(u32, String),
    Url(u32, String),
    Favicon(u32, String),
    Loading(u32, bool),
    Nav(u32, bool, bool),
    Fullscreen(u32, bool),
    Action(String),
    OpenTab(String),
    Snapshot(String),
    Suggest(u64, Vec<String>),
    /// Installed extensions: (id, name, folder).
    Extensions(Vec<(String, String, String)>),
    /// Result of installing an extension: (id, name, folder) or an error.
    ExtensionAdded(Result<(String, String, String), String>),
    ExtensionRemoved(String),
    /// A download finished: file path (if known) and success.
    Downloaded(Option<std::path::PathBuf>, bool),
    /// URLs handed over by a second launch (e.g. links from other apps).
    External(Vec<String>),
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--register-default") => {
            let _ = win::register_default_browser();
            return;
        }
        Some("--unregister-default") => {
            win::unregister_default_browser();
            return;
        }
        // Used by the installer: write the chosen data folder into qbrowser.toml.
        Some("--set-data-dir") => {
            let cfg = store::Paths::app_dir().join("qbrowser.toml");
            let _ = config::Config::load(&cfg); // creates the file from the template
            if let (Some(dir), Ok(mut ed)) = (args.get(1), config::ConfigEditor::open(&cfg)) {
                let _ = ed.set("general", "data_dir", &serde_json::Value::String(dir.clone()));
                let _ = ed.save(&cfg);
            }
            return;
        }
        _ => {}
    }
    let restart = args.iter().any(|a| a == "--restart");
    let urls: Vec<String> = args.into_iter().filter(|a| !a.starts_with("--")).collect();

    let app_dir = store::Paths::app_dir();
    let pipe = win::pipe_name(&app_dir);
    if !restart && win::forward_to_running(&pipe, &urls) {
        return;
    }
    app::run(app_dir, pipe, urls);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("QBrowser работает только в Windows.");
    std::process::exit(1);
}
