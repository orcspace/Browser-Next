//! The browser: one window, one interface webview (sidebar, search, settings)
//! and one child webview per loaded tab. The interface decides the layout;
//! pages are placed into the rectangle of its `#content` element.

use crate::config::{Config, ConfigEditor, Engine};
use crate::keys::Keymap;
use crate::mods::Mods;
use crate::store::{History, Paths, SavedTab, Session, WindowGeom};
use crate::{search, win, UserEvent};
use serde::Deserialize;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
use tao::window::{Fullscreen, Icon, ResizeDirection, Window, WindowBuilder};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{
    MemoryUsageLevel, NewWindowResponse, PageLoadEvent, Rect, ScrollBarStyle, Theme, WebContext, WebView,
    WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
};

const UI_URL: &str = "http://qb.localhost/index.html";
const INDEX_HTML: &str = include_str!("../ui/index.html");
const APP_CSS: &str = include_str!("../ui/app.css");
const APP_JS: &str = include_str!("../ui/app.js");
const MAINTENANCE: Duration = Duration::from_secs(20);

/// Engine switches that turn off WebView2 services a minimal browser does not need.
const LEAN_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,\
msEdgeShoppingUI,msEdgeCollections,msEdgeTranslate,Translate,OptimizationHints,\
AutofillServerCommunication,MediaRouter,DialMediaRouteProvider,InterestFeedContentSuggestions,\
SpareRendererForSitePerProcess,PrivacySandboxSettings4,Prerender2 \
--disable-background-networking --disable-domain-reliability --disable-breakpad \
--disable-sync --no-pings --no-first-run --no-default-browser-check";

struct Tab {
    id: u32,
    url: String,
    title: String,
    favicon: String,
    pinned: bool,
    loading: bool,
    back: bool,
    fwd: bool,
    view: Option<WebView>,
    hidden_at: Option<Instant>,
    suspended: bool,
}

impl Tab {
    fn saved(&self) -> SavedTab {
        SavedTab { url: self.url.clone(), title: self.title.clone(), favicon: self.favicon.clone(), pinned: self.pinned }
    }
}

/// Assets served to the interface that change when mods are reloaded.
#[derive(Default)]
struct ModAssets {
    js: String,
    css: String,
}

struct App {
    window: Rc<Window>,
    proxy: EventLoopProxy<UserEvent>,
    ctx: WebContext,
    paths: Paths,
    cfg: Config,
    cfg_error: Option<String>,
    ui: WebView,
    tabs: Vec<Tab>,
    active: Option<u32>,
    next_id: u32,
    closed: Vec<SavedTab>,
    history: History,
    mods: Mods,
    mod_assets: Arc<RwLock<ModAssets>>,
    keymap: Rc<RefCell<Keymap>>,
    collapsed: bool,
    overlay: bool,
    fullscreen: bool,
    /// Page rectangle reported by the interface (logical px) and corner radius.
    content: (f64, f64, f64, f64, f64),
    extensions: Vec<(String, String, String)>,
    session_dirty: bool,
    /// Download folder and "ask every time", shared with the download handlers.
    downloads: Rc<RefCell<DownloadPrefs>>,
    /// Applied window effect and whether Windows accepted it.
    backdrop: Option<(String, bool)>,
    args: String,
    http: ureq::Agent,
    quitting: bool,
    shown: bool,
}

pub fn run(app_dir: PathBuf, pipe: String, urls: Vec<String>) {
    let boot = Paths::new(app_dir.clone(), "data");
    let (cfg, cfg_error) = Config::load(&boot.config);
    let paths = Paths::new(app_dir, &cfg.general.data_dir);
    paths.ensure();

    // A WebView2 runtime placed next to the exe makes the browser fully self-contained.
    if paths.runtime.join("msedgewebview2.exe").is_file() {
        std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &paths.runtime);
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    win::listen_single_instance(pipe, proxy.clone());

    let session = Session::load(&paths.session);
    let mut wb = WindowBuilder::new()
        .with_title("QBrowser")
        .with_decorations(false)
        .with_transparent(true)
        .with_undecorated_shadow(true)
        .with_min_inner_size(LogicalSize::new(640.0, 420.0))
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_visible(false);
    if let Some(g) = session.window {
        wb = wb
            .with_position(PhysicalPosition::new(g.x, g.y))
            .with_inner_size(PhysicalSize::new(g.w.max(640), g.h.max(420)))
            .with_maximized(g.maximized);
    }
    if let Ok(icon) = Icon::from_resource(1, None) {
        wb = wb.with_window_icon(Some(icon));
    }
    let window = Rc::new(wb.build(&event_loop).expect("window"));
    win::round_window(&window);

    let mut ctx = WebContext::new(Some(paths.webview.clone()));
    let mut args = LEAN_ARGS.to_string();
    if !cfg.performance.extra_browser_args.trim().is_empty() {
        args.push(' ');
        args.push_str(cfg.performance.extra_browser_args.trim());
    }

    let mods = Mods::load(&paths.mods, cfg.mods.enabled, &cfg.mods.disabled, &cfg.mod_prefs);
    let mod_assets = Arc::new(RwLock::new(ModAssets { js: mods.ui_js.clone(), css: mods.ui_css.clone() }));
    let ui = build_ui(&window, &mut ctx, &proxy, &cfg, &args, mod_assets.clone()).expect("interface webview");
    win::prepare_child(&ui);

    let keymap = Rc::new(RefCell::new(Keymap::from_config(&cfg.keys)));
    // Windows' own TLS (SChannel) with the system certificate store.
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let http: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(4)))
        .user_agent("QBrowser")
        .build()
        .into();

    let mut app = App {
        window: window.clone(),
        proxy: proxy.clone(),
        ctx,
        history: History::load(&paths.history, cfg.performance.max_history),
        paths,
        cfg,
        cfg_error,
        ui,
        tabs: Vec::new(),
        active: None,
        next_id: 1,
        closed: Vec::new(),
        mods,
        mod_assets,
        keymap,
        collapsed: session.sidebar_collapsed,
        overlay: false,
        fullscreen: false,
        content: (0.0, 0.0, 0.0, 0.0, 0.0),
        extensions: Vec::new(),
        session_dirty: false,
        downloads: Rc::default(),
        backdrop: None,
        args,
        http,
        quitting: false,
        shown: false,
    };
    app.apply_downloads();
    app.apply_backdrop();
    app.restore(session, urls);
    // The window appears once the interface has painted (see Msg::Ready),
    // with a fallback in case the interface never reports in.

    event_loop.run(move |event, _, flow| {
        if app.quitting {
            *flow = ControlFlow::Exit;
            return;
        }
        match event {
            Event::NewEvents(StartCause::Init) => {
                *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(3));
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                app.show();
                app.maintenance();
                *flow = ControlFlow::WaitUntil(Instant::now() + MAINTENANCE);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                app.shutdown();
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                app.send(json!({"type": "window", "maximized": app.window.is_maximized()}));
            }
            Event::UserEvent(e) => {
                app.on_event(e);
                if app.quitting {
                    *flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}

fn build_ui(
    window: &Window,
    ctx: &mut WebContext,
    proxy: &EventLoopProxy<UserEvent>,
    cfg: &Config,
    args: &str,
    assets: Arc<RwLock<ModAssets>>,
) -> wry::Result<WebView> {
    let p = proxy.clone();
    let builder = WebViewBuilder::new_with_web_context(ctx)
        .with_url(UI_URL)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_devtools(std::env::var_os("QBROWSER_DEBUG").is_some())
        .with_hotkeys_zoom(false)
        .with_custom_protocol("qb".into(), move |_, req| {
            let path = req.uri().path().trim_start_matches('/').to_string();
            let (mime, body): (&str, Cow<'static, [u8]>) = match path.as_str() {
                "" | "index.html" => ("text/html", Cow::Borrowed(INDEX_HTML.as_bytes())),
                "app.css" => ("text/css", Cow::Borrowed(APP_CSS.as_bytes())),
                "app.js" => ("text/javascript", Cow::Borrowed(APP_JS.as_bytes())),
                "mods.css" => ("text/css", Cow::Owned(assets.read().map(|a| a.css.clone()).unwrap_or_default().into_bytes())),
                "mods.js" => ("text/javascript", Cow::Owned(assets.read().map(|a| a.js.clone()).unwrap_or_default().into_bytes())),
                _ => {
                    return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap();
                }
            };
            Response::builder()
                .header(CONTENT_TYPE, mime)
                .header("Cache-Control", "no-store")
                .body(body)
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            let _ = p.send_event(UserEvent::Ui(req.into_body()));
        });
    common(builder, cfg, args).with_browser_accelerator_keys(false).with_default_context_menus(false).build(window)
}

/// Settings every webview must share (they run in one WebView2 environment).
fn common<'a>(b: WebViewBuilder<'a>, cfg: &Config, args: &str) -> WebViewBuilder<'a> {
    let theme = match cfg.appearance.site_theme.as_str() {
        "light" => Theme::Light,
        "auto" => Theme::Auto,
        _ => Theme::Dark,
    };
    b.with_additional_browser_args(args)
        .with_browser_extensions_enabled(cfg.extensions.enabled)
        .with_scroll_bar_style(ScrollBarStyle::FluentOverlay)
        .with_theme(theme)
}

impl App {
    // ── Interface messages ────────────────────────────────────────────────

    fn send(&self, msg: Value) {
        let _ = self.ui.evaluate_script(&format!("window.QB&&QB.recv({msg})"));
    }

    fn toast(&self, text: &str) {
        self.send(json!({"type": "toast", "text": text}));
    }

    fn on_event(&mut self, e: UserEvent) {
        match e {
            UserEvent::Ui(body) => match serde_json::from_str::<Msg>(&body) {
                Ok(m) => self.on_ui(m),
                Err(err) => eprintln!("bad ui message: {err}: {body}"),
            },
            UserEvent::Title(id, title) => {
                if let Some(t) = self.tab_mut(id) {
                    t.title = title.clone();
                    let url = t.url.clone();
                    self.history.set_title(&url, &title);
                    self.session_dirty = true;
                    self.push_tabs();
                }
            }
            UserEvent::Url(id, url) => {
                if let Some(t) = self.tab_mut(id) {
                    if t.url != url {
                        t.url = url.clone();
                        self.history.visit(&url);
                        self.session_dirty = true;
                        self.push_tabs();
                    }
                }
            }
            UserEvent::Favicon(id, uri) => {
                if let Some(t) = self.tab_mut(id) {
                    t.favicon = uri;
                    self.session_dirty = true;
                    self.push_tabs();
                }
            }
            UserEvent::Loading(id, l) => {
                if let Some(t) = self.tab_mut(id) {
                    t.loading = l;
                    self.push_tabs();
                }
            }
            UserEvent::Nav(id, b, f) => {
                if let Some(t) = self.tab_mut(id) {
                    t.back = b;
                    t.fwd = f;
                    self.push_tabs();
                }
            }
            UserEvent::Fullscreen(id, on) => {
                if self.active == Some(id) {
                    self.set_fullscreen(on);
                }
            }
            UserEvent::Action(a) => self.action(&a),
            UserEvent::OpenTab(url) => self.new_tab(&url, true),
            UserEvent::Snapshot(data) => {
                if self.overlay {
                    self.send(json!({"type": "snapshot", "data": data}));
                }
            }
            UserEvent::Suggest(seq, list) => self.send(json!({"type": "suggest", "seq": seq, "items": list})),
            UserEvent::Extensions(list) => {
                self.extensions = list;
                self.push_meta();
            }
            UserEvent::ExtensionAdded(res) => match res {
                Ok((id, name, folder)) => {
                    self.toast(&format!("Расширение «{name}» установлено"));
                    self.extensions.retain(|(i, _, _)| *i != id);
                    self.extensions.push((id, name, folder));
                    self.push_meta();
                }
                Err(e) => self.toast(&e),
            },
            UserEvent::ExtensionRemoved(id) => {
                self.extensions.retain(|(i, _, _)| *i != id);
                self.toast("Расширение удалено");
                self.push_meta();
            }
            UserEvent::Downloaded(path, ok) => {
                let name = path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                match (ok, name) {
                    (true, Some(n)) => self.toast(&format!("Загружено: {n}")),
                    (true, None) => self.toast("Загрузка завершена"),
                    (false, _) => self.toast("Загрузка не удалась или отменена"),
                }
            }
            UserEvent::External(urls) => {
                self.window.set_minimized(false);
                self.window.set_focus();
                for u in urls {
                    self.new_tab(&normalize_arg(&u), true);
                }
            }
        }
    }

    fn on_ui(&mut self, m: Msg) {
        match m {
            Msg::Ready => {
                self.show();
                self.push_config();
                self.push_meta();
                self.push_tabs();
                self.send(json!({"type": "layout", "collapsed": self.collapsed, "fullscreen": self.fullscreen}));
                self.send(json!({"type": "window", "maximized": self.window.is_maximized()}));
                self.apply_backdrop();
                if let Some(err) = self.cfg_error.clone() {
                    self.toast(&err);
                }
                if self.tabs.is_empty() {
                    self.send(json!({"type": "palette", "mode": "new"}));
                }
            }
            Msg::Bounds { x, y, w, h, radius } => {
                self.content = (x, y, w, h, radius);
                self.place_active();
            }
            Msg::Drag => {
                let _ = self.window.drag_window();
            }
            Msg::Resize { dir } => {
                if let Some(d) = resize_dir(&dir) {
                    let _ = self.window.drag_resize_window(d);
                }
            }
            Msg::Minimize => self.window.set_minimized(true),
            Msg::Maximize => self.window.set_maximized(!self.window.is_maximized()),
            Msg::Close => self.shutdown(),
            Msg::Action { name } => self.action(&name),
            Msg::Open { url, new_tab } => {
                self.close_overlay();
                if new_tab || self.active.is_none() {
                    self.new_tab(&url, true);
                } else if let Some(t) = self.active.and_then(|id| self.tab_mut(id)) {
                    t.url = url.clone();
                    match &t.view {
                        Some(v) => {
                            let _ = v.load_url(&url);
                        }
                        None => {
                            let id = t.id;
                            self.activate(id);
                        }
                    }
                }
            }
            Msg::Activate { id } => self.activate(id),
            Msg::CloseTab { id } => self.close_tab(id),
            Msg::Pin { id, pinned } => self.pin(id, pinned),
            Msg::Move { id, to } => self.move_tab(id, to),
            Msg::Duplicate { id } => {
                if let Some(url) = self.tab(id).map(|t| t.url.clone()) {
                    self.new_tab(&url, true);
                }
            }
            Msg::Unload { id } => {
                if self.active != Some(id) {
                    if let Some(t) = self.tab_mut(id) {
                        t.view = None;
                    }
                    self.push_tabs();
                }
            }
            Msg::Back => self.with_active(win::go_back),
            Msg::Forward => self.with_active(win::go_forward),
            Msg::Reload => self.with_active(|v| {
                let _ = v.reload();
            }),
            Msg::Overlay { open } => {
                if open {
                    self.open_overlay();
                } else {
                    self.close_overlay();
                }
            }
            Msg::OverlayReady => {
                if self.overlay {
                    if let Some(v) = self.active_view() {
                        let _ = v.set_visible(false);
                    }
                }
            }
            Msg::Query { q, engine, seq } => self.query(&q, &engine, seq),
            Msg::Set { section, key, value } => self.edit_config(|e| e.set(&section, &key, &value)),
            Msg::Engines { engines } => self.edit_config(|e| e.set_engines(&engines)),
            Msg::PickDataDir => {
                let picked = rfd::FileDialog::new()
                    .set_title("Папка для данных QBrowser")
                    .set_directory(&self.paths.data)
                    .pick_folder();
                if let Some(dir) = picked {
                    let v = Value::String(dir.to_string_lossy().into_owned());
                    self.edit_config(|e| e.set("general", "data_dir", &v));
                    self.toast("Папка данных изменится после перезапуска");
                }
            }
            Msg::PickDownloadsDir => {
                let mut d = rfd::FileDialog::new().set_title("Папка для загрузок");
                if let Some(dir) = &self.downloads.borrow().dir {
                    d = d.set_directory(dir);
                }
                if let Some(dir) = d.pick_folder() {
                    let v = Value::String(dir.to_string_lossy().into_owned());
                    self.edit_config(|e| e.set("general", "downloads_dir", &v));
                }
            }
            Msg::InstallExtension { from } => {
                if !self.cfg.extensions.enabled {
                    self.toast("Сначала включите расширения и перезапустите браузер");
                    return;
                }
                let d = rfd::FileDialog::new();
                let picked = if from == "folder" {
                    d.set_title("Папка распакованного расширения (с manifest.json)").pick_folder()
                } else {
                    d.set_title("Файл расширения").add_filter("Расширение Chrome", &["crx", "zip"]).pick_file()
                };
                let Some(src) = picked else { return };
                match crate::extensions::import(&src, &self.paths.extensions) {
                    Ok(dir) => win::add_extension(&self.ui, &dir, &self.proxy),
                    Err(e) => self.toast(&e),
                }
            }
            Msg::RemoveExtension { id, folder } => {
                win::remove_extension(&self.ui, id, &self.proxy);
                if let Err(e) = crate::extensions::delete(&self.paths.extensions, &folder) {
                    self.toast(&format!("Папку не удалось удалить: {e}"));
                }
            }
            Msg::OpenPath { what } => {
                let p = match what.as_str() {
                    "config" => self.paths.config.clone(),
                    "data" => self.paths.data.clone(),
                    "mods" => self.paths.mods.clone(),
                    "extensions" => self.paths.extensions.clone(),
                    "downloads" => match self.downloads.borrow().dir.clone() {
                        Some(d) => d,
                        None => return win::open_uri("shell:Downloads"),
                    },
                    _ => return,
                };
                win::open_path(&p);
            }
            Msg::ReloadConfig => self.reload_config(),
            Msg::ClearHistory => {
                self.history.clear();
                self.history.save(&self.paths.history);
                self.toast("История очищена");
            }
            Msg::DefaultBrowser { on } => {
                if on {
                    match win::register_default_browser() {
                        Ok(()) => self.toast("Выберите QBrowser в открывшемся окне Windows"),
                        Err(e) => self.toast(&format!("Не удалось: {e}")),
                    }
                } else {
                    win::unregister_default_browser();
                    self.toast("Регистрация в Windows удалена");
                }
                self.push_meta();
            }
            Msg::Restart => {
                self.shutdown();
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--restart").spawn();
                }
            }
            Msg::Devtools => self.with_active(|v| v.open_devtools()),
            Msg::OpenExtension { id, page } => {
                self.close_overlay();
                self.new_tab(&format!("chrome-extension://{id}/{page}"), true);
            }
        }
    }

    // ── Actions (keyboard shortcuts and commands) ─────────────────────────

    fn action(&mut self, a: &str) {
        match a {
            "new_tab" => self.send(json!({"type": "palette", "mode": "new"})),
            "open_location" => {
                let url = self.active.and_then(|id| self.tab(id)).map(|t| t.url.clone()).unwrap_or_default();
                self.send(json!({"type": "palette", "mode": "current", "text": url}));
            }
            "command_palette" => self.send(json!({"type": "palette", "mode": "command"})),
            "settings" => self.send(json!({"type": "settings"})),
            "close_tab" => {
                if let Some(id) = self.active {
                    self.close_tab(id);
                }
            }
            "reopen_tab" => {
                if let Some(t) = self.closed.pop() {
                    self.new_tab(&t.url, true);
                }
            }
            "next_tab" => self.cycle(1),
            "prev_tab" => self.cycle(-1),
            "tab_last" => {
                if let Some(id) = self.order().last().copied() {
                    self.activate(id);
                }
            }
            "pin_tab" => {
                if let Some(id) = self.active {
                    let pinned = self.tab(id).map(|t| !t.pinned).unwrap_or(false);
                    self.pin(id, pinned);
                }
            }
            "toggle_sidebar" => {
                self.collapsed = !self.collapsed;
                self.session_dirty = true;
                self.send(json!({"type": "layout", "collapsed": self.collapsed, "fullscreen": self.fullscreen}));
            }
            "devtools" => {
                if self.cfg.performance.devtools {
                    self.with_active(|v| v.open_devtools());
                }
            }
            "fullscreen" => self.set_fullscreen(!self.fullscreen),
            "reload" => self.with_active(|v| {
                let _ = v.reload();
            }),
            "back" => self.with_active(win::go_back),
            "forward" => self.with_active(win::go_forward),
            other => {
                if let Some(n) = other.strip_prefix("tab_").and_then(|n| n.parse::<usize>().ok()) {
                    if let Some(id) = self.order().get(n.saturating_sub(1)).copied() {
                        self.activate(id);
                    }
                } else {
                    // Unknown to the core: mods may handle it in the interface.
                    self.send(json!({"type": "action", "name": other}));
                }
            }
        }
    }

    // ── Tabs ──────────────────────────────────────────────────────────────

    fn tab(&self, id: u32) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn tab_mut(&mut self, id: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn active_view(&self) -> Option<&WebView> {
        self.active.and_then(|id| self.tab(id)).and_then(|t| t.view.as_ref())
    }

    fn with_active(&self, f: impl FnOnce(&WebView)) {
        if let Some(v) = self.active_view() {
            f(v);
        }
    }

    /// Display order: pinned tiles first, then the list.
    fn order(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.tabs.iter().filter(|t| t.pinned).map(|t| t.id).collect();
        v.extend(self.tabs.iter().filter(|t| !t.pinned).map(|t| t.id));
        v
    }

    fn cycle(&mut self, dir: i32) {
        let order = self.order();
        if order.is_empty() {
            return;
        }
        let i = self.active.and_then(|a| order.iter().position(|&x| x == a)).unwrap_or(0) as i32;
        let n = order.len() as i32;
        self.activate(order[((i + dir) % n + n) as usize % n as usize]);
    }

    fn restore(&mut self, s: Session, urls: Vec<String>) {
        let keep_all = self.cfg.general.restore_session;
        let mut active = None;
        for (i, t) in s.tabs.into_iter().enumerate() {
            if !keep_all && !t.pinned {
                continue;
            }
            let id = self.add_tab(t.url, t.title, t.favicon, t.pinned);
            if keep_all && s.active == Some(i) {
                active = Some(id);
            }
        }
        for u in urls {
            let id = self.add_tab(normalize_arg(&u), String::new(), String::new(), false);
            active = Some(id);
        }
        if let Some(id) = active.or_else(|| if keep_all { self.order().first().copied() } else { None }) {
            self.activate(id);
        }
    }

    fn add_tab(&mut self, url: String, title: String, favicon: String, pinned: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            url,
            title,
            favicon,
            pinned,
            loading: false,
            back: false,
            fwd: false,
            view: None,
            hidden_at: None,
            suspended: false,
        });
        self.session_dirty = true;
        id
    }

    fn new_tab(&mut self, url: &str, activate: bool) {
        let id = self.add_tab(url.to_string(), String::new(), String::new(), false);
        if activate {
            self.activate(id);
        } else {
            self.push_tabs();
        }
    }

    fn build_view(&mut self, id: u32, url: &str) -> Option<WebView> {
        let (p1, p2, p3, p4) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let dl = self.downloads.clone();
        let mut b = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_url(if url.is_empty() { "about:blank" } else { url })
            .with_bounds(rect(self.content))
            .with_visible(false)
            .with_background_color(hex_rgb(&self.cfg.appearance.background))
            .with_devtools(self.cfg.performance.devtools)
            .with_hotkeys_zoom(true)
            .with_clipboard(true)
            .with_document_title_changed_handler(move |t| {
                let _ = p1.send_event(UserEvent::Title(id, t));
            })
            .with_on_page_load_handler(move |ev, _| {
                let _ = p2.send_event(UserEvent::Loading(id, matches!(ev, PageLoadEvent::Started)));
            })
            .with_download_started_handler(move |_, path| {
                let prefs = dl.borrow().clone();
                choose_download_path(prefs, path)
            })
            .with_download_completed_handler(move |_, path, ok| {
                let _ = p4.send_event(UserEvent::Downloaded(path, ok));
            })
            .with_new_window_req_handler(move |url, features| {
                // Sized popups (sign-in windows) keep their opener; links become tabs.
                if features.size.is_some() {
                    NewWindowResponse::Allow
                } else {
                    let _ = p3.send_event(UserEvent::OpenTab(url));
                    NewWindowResponse::Deny
                }
            });
        if !self.mods.content_script.is_empty() {
            b = b.with_initialization_script_for_main_only(self.mods.content_script.clone(), true);
        }
        if !self.cfg.general.user_agent.is_empty() {
            b = b.with_user_agent(self.cfg.general.user_agent.clone());
        }
        let view = match common(b, &self.cfg, &self.args).build_as_child(&*self.window) {
            Ok(v) => v,
            Err(e) => {
                self.toast(&format!("Не удалось открыть вкладку: {e}"));
                return None;
            }
        };
        win::prepare_child(&view);
        win::attach_tab(&view, id, &self.proxy, &self.keymap);
        Some(view)
    }

    fn activate(&mut self, id: u32) {
        if self.tab(id).is_none() {
            return;
        }
        if let Some(prev) = self.active.filter(|&p| p != id) {
            if let Some(t) = self.tab_mut(prev) {
                if let Some(v) = &t.view {
                    let _ = v.set_visible(false);
                    let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
                }
                t.hidden_at = Some(Instant::now());
            }
            if self.fullscreen {
                self.set_fullscreen(false);
            }
        }
        self.active = Some(id);
        if self.tab(id).is_some_and(|t| t.view.is_none()) {
            let url = self.tab(id).map(|t| t.url.clone()).unwrap_or_default();
            let view = self.build_view(id, &url);
            if let Some(t) = self.tab_mut(id) {
                t.view = view;
            }
        }
        if let Some(t) = self.tab_mut(id) {
            t.hidden_at = None;
            t.suspended = false;
        }
        self.place_active();
        self.session_dirty = true;
        self.push_tabs();
    }

    /// Puts the active page into the interface's `#content` rectangle.
    fn place_active(&self) {
        let Some(v) = self.active_view() else { return };
        let (_, _, w, h, r) = self.content;
        if w < 1.0 || h < 1.0 {
            return;
        }
        let _ = v.set_bounds(rect(self.content));
        let scale = self.window.scale_factor();
        let r = if self.fullscreen { 0.0 } else { r };
        win::round_corners(v, (w * scale).round() as i32, (h * scale).round() as i32, (r * scale).round() as i32);
        if !self.overlay {
            let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
            let _ = v.set_visible(true);
            win::raise(v);
            let _ = v.focus();
        }
    }

    fn close_tab(&mut self, id: u32) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else { return };
        let order = self.order();
        let pos = order.iter().position(|&x| x == id).unwrap_or(0);
        if self.tabs[idx].pinned {
            // Pinned tiles stay; closing just unloads them.
            self.tabs[idx].view = None;
        } else {
            let t = self.tabs.remove(idx);
            self.closed.push(t.saved());
            if self.closed.len() > 30 {
                self.closed.remove(0);
            }
        }
        if self.active == Some(id) {
            self.active = None;
            if self.fullscreen {
                self.set_fullscreen(false);
            }
            let order: Vec<u32> = order.into_iter().filter(|&x| x != id).collect();
            let next = order.get(pos).or_else(|| order.last()).copied();
            // Prefer a loaded neighbour over waking an unloaded pinned tile.
            let next = next.filter(|n| self.tab(*n).is_some_and(|t| !t.pinned || t.view.is_some()));
            match next {
                Some(n) => self.activate(n),
                None => self.push_tabs(),
            }
        } else {
            self.push_tabs();
        }
        self.session_dirty = true;
    }

    fn pin(&mut self, id: u32, pinned: bool) {
        if let Some(t) = self.tab_mut(id) {
            t.pinned = pinned;
        }
        // Keep pinned tabs grouped at the front, preserving relative order.
        self.tabs.sort_by_key(|t| !t.pinned);
        self.session_dirty = true;
        self.push_tabs();
    }

    fn move_tab(&mut self, id: u32, to: usize) {
        let Some(from) = self.tabs.iter().position(|t| t.id == id) else { return };
        let t = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, t);
        self.tabs.sort_by_key(|t| !t.pinned);
        self.session_dirty = true;
        self.push_tabs();
    }

    fn push_tabs(&self) {
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id, "url": t.url, "title": t.title, "favicon": t.favicon,
                    "pinned": t.pinned, "loading": t.loading, "loaded": t.view.is_some(),
                    "back": t.back, "fwd": t.fwd,
                })
            })
            .collect();
        self.send(json!({"type": "tabs", "tabs": tabs, "active": self.active}));
    }

    // ── Overlay (search / settings drawn over the page) ───────────────────

    /// The page is a separate native window, so the interface cannot draw
    /// above it. A snapshot of the page is shown in its place instead.
    fn open_overlay(&mut self) {
        self.overlay = true;
        // Keyboard focus must move from the page to the interface.
        let _ = self.ui.focus();
        match self.active_view() {
            Some(v) => win::capture(v, &self.proxy),
            None => self.send(json!({"type": "snapshot", "data": ""})),
        }
    }

    fn close_overlay(&mut self) {
        if !self.overlay {
            return;
        }
        self.overlay = false;
        self.send(json!({"type": "overlay_closed"}));
        self.place_active();
    }

    fn set_fullscreen(&mut self, on: bool) {
        self.fullscreen = on;
        self.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        self.send(json!({"type": "layout", "collapsed": self.collapsed, "fullscreen": on}));
    }

    // ── Search ────────────────────────────────────────────────────────────

    fn query(&self, q: &str, engine: &str, seq: u64) {
        let hist = self.history.search(q, 6);
        self.send(json!({"type": "history", "seq": seq, "items": hist}));
        if !self.cfg.search.suggestions || q.trim().is_empty() {
            return;
        }
        let Some(e) = self.cfg.engine(engine).or(self.cfg.default_engine()) else { return };
        if e.suggest.is_empty() {
            return;
        }
        let url = e.suggest.replace("%s", &search::encode(q.trim()));
        let (agent, proxy) = (self.http.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            // A failure here must never take the browser down: no suggestions instead.
            let items = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                agent
                    .get(&url)
                    .call()
                    .ok()
                    .and_then(|mut r| r.body_mut().read_to_string().ok())
                    .map(|s| search::parse_suggestions(&s))
                    .unwrap_or_default()
            }))
            .unwrap_or_default();
            let _ = proxy.send_event(UserEvent::Suggest(seq, items));
        });
    }

    // ── Config ────────────────────────────────────────────────────────────

    fn edit_config(&mut self, f: impl FnOnce(&mut ConfigEditor) -> Result<(), String>) {
        let res = ConfigEditor::open(&self.paths.config).and_then(|mut e| {
            f(&mut e)?;
            e.save(&self.paths.config)
        });
        match res {
            Ok(()) => self.reload_config(),
            Err(e) => self.toast(&format!("Не удалось сохранить конфиг: {e}")),
        }
    }

    fn reload_config(&mut self) {
        let (cfg, err) = Config::load(&self.paths.config);
        self.cfg = cfg;
        if let Some(e) = err {
            self.toast(&e);
        }
        *self.keymap.borrow_mut() = Keymap::from_config(&self.cfg.keys);
        self.mods = Mods::load(&self.paths.mods, self.cfg.mods.enabled, &self.cfg.mods.disabled, &self.cfg.mod_prefs);
        let (js_changed, css_changed) = match self.mod_assets.write() {
            Ok(mut a) => {
                let changed = (a.js != self.mods.ui_js, a.css != self.mods.ui_css);
                a.js = self.mods.ui_js.clone();
                a.css = self.mods.ui_css.clone();
                changed
            }
            Err(_) => (false, false),
        };
        self.apply_downloads();
        self.apply_backdrop();
        self.push_config();
        self.push_meta();
        if js_changed || css_changed {
            // Interface scripts can only be swapped by reloading the interface.
            self.send(json!({"type": "reload_mods", "js": js_changed}));
        }
    }

    fn apply_downloads(&self) {
        let g = &self.cfg.general;
        let dir = (!g.downloads_dir.trim().is_empty()).then(|| crate::store::resolve(&self.paths.app, &g.downloads_dir));
        *self.downloads.borrow_mut() = DownloadPrefs { dir, ask: g.ask_download };
    }

    /// Applies the window effect only when the theme actually changed (avoids flicker).
    fn apply_backdrop(&mut self) {
        use window_vibrancy::*;
        let a = &self.cfg.appearance;
        let key = if a.style == "transparent" { a.backdrop.clone() } else { String::new() };
        if self.backdrop.as_ref().map(|(k, _)| k) != Some(&key) {
            let w = &*self.window;
            let _ = clear_acrylic(w);
            let _ = clear_mica(w);
            let _ = clear_tabbed(w);
            let ok = match key.as_str() {
                "" => false,
                "mica" => apply_mica(w, Some(true)).is_ok(),
                "tabbed" => apply_tabbed(w, Some(true)).is_ok(),
                _ => apply_acrylic(w, Some((18, 18, 18, 0))).is_ok(),
            };
            self.backdrop = Some((key, ok));
        }
        let ok = self.backdrop.as_ref().is_some_and(|(_, ok)| *ok);
        self.send(json!({"type": "backdrop", "ok": ok}));
    }

    fn push_config(&self) {
        self.send(json!({"type": "config", "config": self.cfg}));
    }

    fn push_meta(&self) {
        let ext: Vec<Value> =
            self.extensions.iter().map(|(id, name, folder)| json!({"id": id, "name": name, "folder": folder})).collect();
        let ext_dirs = extension_pages(&self.paths.extensions);
        self.send(json!({
            "type": "meta",
            "version": env!("CARGO_PKG_VERSION"),
            "paths": {
                "app": self.paths.app, "config": self.paths.config, "data": self.paths.data,
                "mods": self.paths.mods, "extensions": self.paths.extensions,
            },
            "mods": self.mods.list,
            "extensions": ext,
            "extensionPages": ext_dirs,
            "defaultBrowser": win::is_registered(),
        }));
    }

    // ── Lifetime ──────────────────────────────────────────────────────────

    /// First paint: show the window, then do deferred start-up work.
    fn show(&mut self) {
        if self.shown {
            return;
        }
        self.shown = true;
        self.window.set_visible(true);
        self.window.set_focus();
        if self.cfg.extensions.enabled {
            win::sync_extensions(&self.ui, &self.paths.extensions, &self.proxy);
        }
    }

    /// Freezes, then unloads, pages that stayed in the background.
    fn maintenance(&mut self) {
        let (suspend, unload) = (self.cfg.performance.suspend_after_secs, self.cfg.performance.unload_after_secs);
        let mut changed = false;
        for t in self.tabs.iter_mut() {
            let (Some(since), Some(v)) = (t.hidden_at, &t.view) else { continue };
            if Some(t.id) == self.active || win::is_audible(v) {
                continue;
            }
            let idle = since.elapsed().as_secs();
            if unload > 0 && idle >= unload {
                t.view = None;
                t.suspended = false;
                changed = true;
            } else if suspend > 0 && idle >= suspend && !t.suspended {
                win::suspend(v);
                t.suspended = true;
            }
        }
        if changed {
            self.push_tabs();
        }
        self.save(false);
    }

    fn save(&mut self, force: bool) {
        self.history.save(&self.paths.history);
        if !(self.session_dirty || force) {
            return;
        }
        self.session_dirty = false;
        let keep_all = self.cfg.general.restore_session;
        let order = self.order();
        let tabs: Vec<&Tab> = order.iter().filter_map(|id| self.tab(*id)).filter(|t| keep_all || t.pinned).collect();
        let active = self.active.and_then(|a| tabs.iter().position(|t| t.id == a));
        let geom = {
            let pos = self.window.outer_position().unwrap_or_default();
            let size = self.window.inner_size();
            WindowGeom { x: pos.x, y: pos.y, w: size.width, h: size.height, maximized: self.window.is_maximized() }
        };
        Session {
            tabs: tabs.iter().map(|t| t.saved()).collect(),
            active,
            sidebar_collapsed: self.collapsed,
            window: (!self.window.is_minimized() && !self.fullscreen).then_some(geom),
        }
        .save(&self.paths.session);
    }

    fn shutdown(&mut self) {
        if self.quitting {
            return;
        }
        self.save(true);
        self.window.set_visible(false);
        for t in self.tabs.iter_mut() {
            t.view = None;
        }
        self.quitting = true;
    }
}

// ── Interface → core protocol ────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Msg {
    Ready,
    Bounds { x: f64, y: f64, w: f64, h: f64, #[serde(default)] radius: f64 },
    Drag,
    Resize { dir: String },
    Minimize,
    Maximize,
    Close,
    Action { name: String },
    Open { url: String, #[serde(default)] new_tab: bool },
    Activate { id: u32 },
    CloseTab { id: u32 },
    Pin { id: u32, pinned: bool },
    Move { id: u32, to: usize },
    Duplicate { id: u32 },
    Unload { id: u32 },
    Back,
    Forward,
    Reload,
    Overlay { open: bool },
    OverlayReady,
    Query { q: String, #[serde(default)] engine: String, seq: u64 },
    Set { section: String, key: String, value: Value },
    Engines { engines: Vec<Engine> },
    PickDataDir,
    PickDownloadsDir,
    InstallExtension { from: String },
    RemoveExtension { id: String, folder: String },
    OpenPath { what: String },
    ReloadConfig,
    ClearHistory,
    DefaultBrowser { on: bool },
    Restart,
    Devtools,
    OpenExtension { id: String, page: String },
}

// ── Helpers ──────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
struct DownloadPrefs {
    dir: Option<PathBuf>,
    ask: bool,
}

/// Decides where a download goes: ask with a save dialog, the configured folder,
/// or the engine's default. Returning false cancels the download.
fn choose_download_path(prefs: DownloadPrefs, path: &mut PathBuf) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    if prefs.ask {
        let mut d = rfd::FileDialog::new().set_title("Сохранить файл");
        if let Some(dir) = prefs.dir.as_deref().or(path.parent()) {
            d = d.set_directory(dir);
        }
        if let Some(n) = &name {
            d = d.set_file_name(n);
        }
        return match d.save_file() {
            Some(p) => {
                *path = p;
                true
            }
            None => false,
        };
    }
    if let (Some(dir), Some(n)) = (prefs.dir, name) {
        let _ = std::fs::create_dir_all(&dir);
        *path = unique_path(dir.join(n));
    }
    true
}

/// `file.zip` → `file (1).zip` when the name is taken.
fn unique_path(p: PathBuf) -> PathBuf {
    if !p.exists() {
        return p;
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..1000)
        .map(|i| p.with_file_name(format!("{stem} ({i}){ext}")))
        .find(|c| !c.exists())
        .unwrap_or(p)
}

fn rect((x, y, w, h, _): (f64, f64, f64, f64, f64)) -> Rect {
    Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w.max(1.0), h.max(1.0)).into() }
}

fn resize_dir(d: &str) -> Option<ResizeDirection> {
    Some(match d {
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "ne" => ResizeDirection::NorthEast,
        "nw" => ResizeDirection::NorthWest,
        "se" => ResizeDirection::SouthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

fn hex_rgb(s: &str) -> (u8, u8, u8, u8) {
    let h = s.trim_start_matches('#');
    let c = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(18);
    (c(0), c(2), c(4), 255)
}

/// Command-line arguments are URLs or file paths (from "Open with").
fn normalize_arg(a: &str) -> String {
    let p = std::path::Path::new(a);
    if p.is_absolute() && p.exists() {
        return format!("file:///{}", a.replace('\\', "/"));
    }
    a.to_string()
}

/// For each unpacked extension: its name and the popup/options pages that can be opened in a tab.
fn extension_pages(dir: &std::path::Path) -> Vec<Value> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| {
            let m: Value = serde_json::from_slice(&std::fs::read(e.path().join("manifest.json")).ok()?).ok()?;
            let popup = m.pointer("/action/default_popup").or(m.pointer("/browser_action/default_popup"));
            let options = m.pointer("/options_ui/page").or(m.get("options_page"));
            Some(json!({
                "folder": e.file_name().to_string_lossy(),
                "name": m.get("name").and_then(Value::as_str).unwrap_or_default(),
                "popup": popup.and_then(Value::as_str),
                "options": options.and_then(Value::as_str),
            }))
        })
        .collect()
}
