//! Windows-specific glue: WebView2 COM events, snapshots, tab suspension,
//! child-window z-order/clipping, extensions, single instance, default browser.

use crate::keys::Keymap;
use crate::UserEvent;
use std::cell::RefCell;
use std::io::Read;
use std::rc::Rc;
use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HWND};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::Com::{IStream, STREAM_SEEK_END, STREAM_SEEK_SET};
use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCreateMemStream, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows::Win32::UI::WindowsAndMessaging::*;
use wry::{WebView, WebViewExtWindows};

type Proxy = EventLoopProxy<UserEvent>;

fn pwstr_string(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    match f(&mut p) {
        Ok(()) => take_pwstr(p),
        Err(_) => String::new(),
    }
}

// ── Tab events ───────────────────────────────────────────────────────────

/// Hooks the events wry does not expose. All handlers only post events.
pub fn attach_tab(view: &WebView, id: u32, proxy: &Proxy, keymap: &Rc<RefCell<Keymap>>) {
    let wv = view.webview();
    let mut token = 0i64;
    unsafe {
        let p = proxy.clone();
        let _ = wv.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |wv, _| {
                if let Some(wv) = wv {
                    let url = pwstr_string(|o| wv.Source(o));
                    let _ = p.send_event(UserEvent::Url(id, url));
                }
                Ok(())
            })),
            &mut token,
        );

        let p = proxy.clone();
        let _ = wv.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |wv, _| {
                if let Some(wv) = wv {
                    let (mut b, mut f) = (BOOL(0), BOOL(0));
                    let _ = wv.CanGoBack(&mut b);
                    let _ = wv.CanGoForward(&mut f);
                    let _ = p.send_event(UserEvent::Nav(id, b.as_bool(), f.as_bool()));
                }
                Ok(())
            })),
            &mut token,
        );

        let p = proxy.clone();
        let _ = wv.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |wv, _| {
                if let Some(wv) = wv {
                    let mut fs = BOOL(0);
                    let _ = wv.ContainsFullScreenElement(&mut fs);
                    let _ = p.send_event(UserEvent::Fullscreen(id, fs.as_bool()));
                }
                Ok(())
            })),
            &mut token,
        );

        if let Ok(wv15) = wv.cast::<ICoreWebView2_15>() {
            let p = proxy.clone();
            let _ = wv15.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |wv, _| {
                    if let Some(wv15) = wv.and_then(|w| w.cast::<ICoreWebView2_15>().ok()) {
                        let uri = pwstr_string(|o| wv15.FaviconUri(o));
                        let _ = p.send_event(UserEvent::Favicon(id, uri));
                    }
                    Ok(())
                })),
                &mut token,
            );
        }

        let p = proxy.clone();
        let km = keymap.clone();
        let _ = view.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                args.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let mut vk = 0u32;
                args.VirtualKey(&mut vk)?;
                let down = |k: u16| GetKeyState(k as i32) < 0;
                let action =
                    km.borrow().lookup(down(VK_CONTROL.0), down(VK_SHIFT.0), down(VK_MENU.0), vk);
                if let Some(action) = action {
                    args.SetHandled(true)?;
                    let _ = p.send_event(UserEvent::Action(action));
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

pub fn go_back(view: &WebView) {
    unsafe {
        let _ = view.webview().GoBack();
    }
}

pub fn go_forward(view: &WebView) {
    unsafe {
        let _ = view.webview().GoForward();
    }
}

pub fn is_audible(view: &WebView) -> bool {
    unsafe {
        let mut b = BOOL(0);
        view.webview()
            .cast::<ICoreWebView2_8>()
            .and_then(|w| w.IsDocumentPlayingAudio(&mut b))
            .is_ok()
            && b.as_bool()
    }
}

/// Freezes a hidden tab's renderer (it resumes automatically when shown).
pub fn suspend(view: &WebView) {
    unsafe {
        if let Ok(w3) = view.webview().cast::<ICoreWebView2_3>() {
            let _ = w3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
        }
    }
}

/// JPEG snapshot of a page, posted back as a `data:` URL (empty on failure).
pub fn capture(view: &WebView, proxy: &Proxy) {
    let p = proxy.clone();
    let fail = proxy.clone();
    let ok = unsafe {
        let Some(stream) = SHCreateMemStream(None) else {
            let _ = fail.send_event(UserEvent::Snapshot(String::new()));
            return;
        };
        let s2 = stream.clone();
        view.webview().CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
            &stream,
            &CapturePreviewCompletedHandler::create(Box::new(move |hr| {
                let data = if hr.is_ok() { read_stream(&s2).unwrap_or_default() } else { Vec::new() };
                let url = if data.is_empty() {
                    String::new()
                } else {
                    use base64::Engine;
                    format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(data))
                };
                let _ = p.send_event(UserEvent::Snapshot(url));
                Ok(())
            })),
        )
    };
    if ok.is_err() {
        let _ = fail.send_event(UserEvent::Snapshot(String::new()));
    }
}

unsafe fn read_stream(s: &IStream) -> windows::core::Result<Vec<u8>> {
    let mut len = 0u64;
    s.Seek(0, STREAM_SEEK_END, Some(&mut len))?;
    s.Seek(0, STREAM_SEEK_SET, None)?;
    let mut buf = vec![0u8; len as usize];
    let mut read = 0u32;
    s.Read(buf.as_mut_ptr().cast(), len as u32, Some(&mut read)).ok()?;
    buf.truncate(read as usize);
    Ok(buf)
}

// ── Child window plumbing ────────────────────────────────────────────────

/// Rounded corners for the frameless main window (Windows 11).
pub fn round_window(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    let hwnd = HWND(window.hwnd() as _);
    let pref = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of_val(&pref) as u32,
        );
    }
}

pub fn prepare_child(view: &WebView) {
    unsafe {
        let h = view.hwnd();
        let style = GetWindowLongPtrW(h, GWL_STYLE);
        SetWindowLongPtrW(h, GWL_STYLE, style | WS_CLIPSIBLINGS.0 as isize);
    }
}

pub fn raise(view: &WebView) {
    unsafe {
        let _ = SetWindowPos(
            view.hwnd(),
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Rounded page corners (physical pixels).
pub fn round_corners(view: &WebView, w: i32, h: i32, r: i32) {
    unsafe {
        let hwnd: HWND = view.hwnd();
        if r <= 0 {
            SetWindowRgn(hwnd, None, true);
        } else {
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, r * 2, r * 2);
            SetWindowRgn(hwnd, Some(rgn), true);
        }
    }
}

// ── Extensions ───────────────────────────────────────────────────────────

/// Installs every unpacked extension folder from `dir` (skipping names that
/// start with `_`) and removes previously installed ones that are gone.
pub fn sync_extensions(view: &WebView, dir: &std::path::Path, proxy: &Proxy) {
    let folders: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.join("manifest.json").is_file())
                .filter(|p| !p.file_name().unwrap_or_default().to_string_lossy().starts_with('_'))
                .collect()
        })
        .unwrap_or_default();

    let profile = unsafe {
        match view.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) {
            Ok(p) => p,
            Err(_) => return,
        }
    };

    let installed: Rc<RefCell<Vec<(String, String, String)>>> = Rc::default();
    let pending = Rc::new(RefCell::new(folders.len()));
    let finish = {
        let profile = profile.clone();
        let installed = installed.clone();
        let proxy = proxy.clone();
        Rc::new(move || unsafe {
            let keep: Vec<String> = installed.borrow().iter().map(|(id, _, _)| id.clone()).collect();
            let list = installed.borrow().clone();
            let _ = proxy.send_event(UserEvent::Extensions(list));
            let _ = profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(
                Box::new(move |_, list| {
                    let Some(list) = list else { return Ok(()) };
                    let mut n = 0u32;
                    list.Count(&mut n)?;
                    for i in 0..n {
                        let ext = list.GetValueAtIndex(i)?;
                        let id = pwstr_string(|o| ext.Id(o));
                        if !keep.contains(&id) {
                            let _ = ext.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(()))));
                        }
                    }
                    Ok(())
                }),
            ));
        })
    };

    if folders.is_empty() {
        finish();
        return;
    }
    for path in folders {
        let installed = installed.clone();
        let pending_cb = pending.clone();
        let finish = finish.clone();
        let folder = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        unsafe {
            let r = profile.AddBrowserExtension(
                &HSTRING::from(path.as_path()),
                &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |_, ext| {
                    if let Some(ext) = ext {
                        let id = pwstr_string(|o| ext.Id(o));
                        let name = pwstr_string(|o| ext.Name(o));
                        installed.borrow_mut().push((id, name, folder.clone()));
                    }
                    let left = {
                        let mut p = pending_cb.borrow_mut();
                        *p -= 1;
                        *p
                    };
                    if left == 0 {
                        finish();
                    }
                    Ok(())
                })),
            );
            if r.is_err() {
                *pending.borrow_mut() -= 1;
            }
        }
    }
}

fn profile7(view: &WebView) -> Option<ICoreWebView2Profile7> {
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_13>()
            .and_then(|w| w.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile7>())
            .ok()
    }
}

/// Installs one unpacked extension right away (no restart needed).
pub fn add_extension(view: &WebView, path: &std::path::Path, proxy: &Proxy) {
    let folder = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let Some(profile) = profile7(view) else {
        let _ = proxy.send_event(UserEvent::ExtensionAdded(Err("Расширения не поддерживаются этой версией WebView2".into())));
        return;
    };
    let p = proxy.clone();
    let r = unsafe {
        profile.AddBrowserExtension(
            &HSTRING::from(path),
            &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext| {
                let res = match (hr, ext) {
                    (Ok(()), Some(ext)) => Ok((pwstr_string(|o| ext.Id(o)), pwstr_string(|o| ext.Name(o)), folder)),
                    (Err(e), _) => Err(format!("WebView2 не принял расширение: {}", e.message())),
                    (Ok(()), None) => Err("WebView2 не принял расширение".into()),
                };
                let _ = p.send_event(UserEvent::ExtensionAdded(res));
                Ok(())
            })),
        )
    };
    if let Err(e) = r {
        let _ = proxy.send_event(UserEvent::ExtensionAdded(Err(e.message())));
    }
}

/// Uninstalls an extension from the profile by id.
pub fn remove_extension(view: &WebView, id: String, proxy: &Proxy) {
    let Some(profile) = profile7(view) else { return };
    let p = proxy.clone();
    unsafe {
        let _ = profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
            move |_, list| {
                let Some(list) = list else { return Ok(()) };
                let mut n = 0u32;
                list.Count(&mut n)?;
                for i in 0..n {
                    let ext = list.GetValueAtIndex(i)?;
                    if pwstr_string(|o| ext.Id(o)) == id {
                        let (p, id) = (p.clone(), id.clone());
                        ext.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| {
                            let _ = p.send_event(UserEvent::ExtensionRemoved(id));
                            Ok(())
                        })))?;
                    }
                }
                Ok(())
            },
        )));
    }
}

// ── Shell ────────────────────────────────────────────────────────────────

pub fn open_path(path: &std::path::Path) {
    unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

pub fn open_uri(uri: &str) {
    unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(uri), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

// ── Single instance ──────────────────────────────────────────────────────

/// Pipe name unique per installation folder, so separate portable copies coexist.
pub fn pipe_name(app_dir: &std::path::Path) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in app_dir.to_string_lossy().to_lowercase().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    format!(r"\\.\pipe\QBrowser-{h:016x}")
}

/// Hands the arguments to an already running instance. Returns true if one took them.
pub fn forward_to_running(pipe: &str, urls: &[String]) -> bool {
    use std::io::Write;
    match std::fs::OpenOptions::new().write(true).open(pipe) {
        Ok(mut f) => {
            let _ = f.write_all(urls.join("\n").as_bytes());
            true
        }
        Err(_) => false,
    }
}

pub fn listen_single_instance(pipe: String, proxy: Proxy) {
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
    use windows::Win32::System::Pipes::*;
    std::thread::spawn(move || loop {
        unsafe {
            let h = CreateNamedPipeW(
                &HSTRING::from(pipe.as_str()),
                PIPE_ACCESS_INBOUND,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                0,
                64 * 1024,
                0,
                None,
            );
            if h.is_invalid() {
                return;
            }
            let connected = ConnectNamedPipe(h, None).is_ok() || GetLastError() == ERROR_PIPE_CONNECTED;
            if !connected {
                let _ = CloseHandle(h);
                continue;
            }
            let mut f = std::fs::File::from_raw_handle(h.0 as _);
            let mut s = String::new();
            let _ = f.read_to_string(&mut s);
            drop(f);
            let urls = s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            let _ = proxy.send_event(UserEvent::External(urls));
        }
    });
}

// ── Default browser (HKCU only, on request) ──────────────────────────────

const PROG_ID: &str = "QBrowserHTML";
const CLIENT_KEY: &str = r"Software\Clients\StartMenuInternet\QBrowser";

fn reg_set(key: &str, name: Option<&str>, val: &str) -> std::result::Result<(), String> {
    let data: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
    let name_h = name.map(HSTRING::from);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            name_h.as_ref().map(|h| PCWSTR(h.as_ptr())).unwrap_or(PCWSTR::null()),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
        .ok()
        .map_err(|e| e.to_string())
    }
}

/// Registers QBrowser as a browser for the current user and opens the
/// Windows "Default apps" page (Windows requires the user to confirm there).
pub fn register_default_browser() -> std::result::Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy();
    let open = format!("\"{exe}\" \"%1\"");
    let icon = format!("{exe},0");

    let cls = format!(r"Software\Classes\{PROG_ID}");
    reg_set(&cls, None, "QBrowser HTML Document")?;
    reg_set(&format!(r"{cls}\Application"), Some("ApplicationName"), "QBrowser")?;
    reg_set(&format!(r"{cls}\Application"), Some("ApplicationIcon"), &icon)?;
    reg_set(&format!(r"{cls}\DefaultIcon"), None, &icon)?;
    reg_set(&format!(r"{cls}\shell\open\command"), None, &open)?;

    let caps = format!(r"{CLIENT_KEY}\Capabilities");
    reg_set(CLIENT_KEY, None, "QBrowser")?;
    reg_set(&format!(r"{CLIENT_KEY}\DefaultIcon"), None, &icon)?;
    reg_set(&format!(r"{CLIENT_KEY}\shell\open\command"), None, &format!("\"{exe}\""))?;
    reg_set(&caps, Some("ApplicationName"), "QBrowser")?;
    reg_set(&caps, Some("ApplicationDescription"), "QBrowser — минималистичный браузер")?;
    reg_set(&caps, Some("ApplicationIcon"), &icon)?;
    for scheme in ["http", "https"] {
        reg_set(&format!(r"{caps}\URLAssociations"), Some(scheme), PROG_ID)?;
    }
    for ext in [".htm", ".html", ".xhtml", ".svg", ".pdf"] {
        reg_set(&format!(r"{caps}\FileAssociations"), Some(ext), PROG_ID)?;
    }
    reg_set(r"Software\RegisteredApplications", Some("QBrowser"), &caps)?;

    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    open_uri("ms-settings:defaultapps?registeredAppUser=QBrowser");
    Ok(())
}

pub fn unregister_default_browser() {
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"Software\Classes\{PROG_ID}")));
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(CLIENT_KEY));
        if let Ok(k) = open_key(r"Software\RegisteredApplications") {
            let _ = windows::Win32::System::Registry::RegDeleteValueW(k, &HSTRING::from("QBrowser"));
            let _ = windows::Win32::System::Registry::RegCloseKey(k);
        }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

unsafe fn open_key(path: &str) -> windows::core::Result<windows::Win32::System::Registry::HKEY> {
    use windows::Win32::System::Registry::*;
    let mut k = HKEY::default();
    RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), Some(0), KEY_SET_VALUE, &mut k).ok()?;
    Ok(k)
}

pub fn is_registered() -> bool {
    unsafe { open_key(CLIENT_KEY).map(|k| { let _ = windows::Win32::System::Registry::RegCloseKey(k); }).is_ok() }
}
