//! leegui's native layer: a Tauri window over the system WebView, with a C ABI for Lee.
//!
//! Threading model
//! ---------------
//! On macOS the window event loop must run on the process's main thread. Lee (1.4.14 and later) calls a
//! library's `lee_platform_main(argc, argv, run_lee)` on the main thread, in native programs and in
//! `lee run` alike: ours runs the Lee program (`run_lee`) on another thread and keeps the main thread for
//! the GUI, which waits until Lee opens a window and then runs the Tauri event loop. When the Lee `main`
//! returns, the event loop is ended and the hook returns, so the process ends normally.
//!
//! Lee never needs to be called back. It talks to the window with blocking calls from its own thread:
//! - `leegui_open(title, html, assets)` asks the main thread to open the window and waits until it exists;
//! - `leegui_next()` waits for the next event: `"M" + message` for a command sent from JavaScript with
//!   `leeCall(cmd, arg)` (the message is `cmd \t arg`), or `"Q"` when the window was closed;
//! - `leegui_poll(ms)` is `leegui_next` with a time limit (`""` when nothing came), for work between events;
//! - `leegui_reply(text)` answers the command `leegui_next` returned last (its `leeCall` promise resolves);
//! - `leegui_eval(js)` runs JavaScript in the page (from any thread);
//! - `leegui_set_title`, `leegui_set_size`, `leegui_close` control the window.
//!
//! - `leegui_view_open`, `leegui_view_place`, `leegui_view_eval`, `leegui_view_go`, `leegui_view_url` and
//!   `leegui_view_close` show a web address in a view of its own over the page (see "The web view" below);
//!   what happens in it comes from `leegui_next` as `"V" + kind \t text`.
//!
//! With `LEEGUI_TEST_JS` set, that script runs in the page once it has loaded (see `tests/examples.sh`).

use std::cell::RefCell;
use std::ffi::{c_char, c_int, CStr, CString};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

/// What the window delivers to Lee.
enum Event {
    /// A command from JavaScript and where its answer goes.
    Call(String, Sender<String>),
    /// Something happened in the web view with this number: the kind and a text.
    View(usize, &'static str, String),
    /// The window was closed.
    Closed,
}

/// A request to open the window, handed from Lee's thread to the main thread.
struct OpenRequest {
    title: String,
    html: String,
    assets: Option<PathBuf>,
}

#[derive(Default)]
struct Gate {
    /// The pending open request (set by Lee, taken by the main thread).
    request: Option<OpenRequest>,
    /// Set by the main thread once the window exists (or failed: `Some(false)`).
    opened: Option<bool>,
    /// Set when the Lee `main` has returned.
    finished: bool,
}

/// Set by `lee_platform_main`: the main thread is waiting to serve the GUI.
static ENTERED: AtomicBool = AtomicBool::new(false);
static GATE: OnceLock<(Mutex<Gate>, Condvar)> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
static PAGE: OnceLock<String> = OnceLock::new();
static ASSETS: OnceLock<Option<PathBuf>> = OnceLock::new();
static EVENTS_TX: OnceLock<Mutex<Sender<Event>>> = OnceLock::new();
static EVENTS_RX: OnceLock<Mutex<Receiver<Event>>> = OnceLock::new();
/// The reply channel of the command `leegui_next` returned last.
static CURRENT: Mutex<Option<Sender<String>>> = Mutex::new(None);
/// The string `leegui_next` returned last: Lee copies it, so it only has to live until the next call.
static LAST: Mutex<Option<CString>> = Mutex::new(None);

fn gate() -> &'static (Mutex<Gate>, Condvar) {
    GATE.get_or_init(|| (Mutex::new(Gate::default()), Condvar::new()))
}

fn events() -> (&'static Mutex<Sender<Event>>, &'static Mutex<Receiver<Event>>) {
    if EVENTS_TX.get().is_none() {
        let (tx, rx) = channel();
        let _ = EVENTS_TX.set(Mutex::new(tx));
        let _ = EVENTS_RX.set(Mutex::new(rx));
    }
    (EVENTS_TX.get().unwrap(), EVENTS_RX.get().unwrap())
}

fn send_event(e: Event) {
    let _ = events().0.lock().unwrap().send(e);
}

unsafe fn c_str(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// JS → Lee: queue the message for `leegui_next` and wait for `leegui_reply`.
#[tauri::command]
async fn lee_call(msg: String) -> Result<String, String> {
    let (tx, rx) = channel::<String>();
    send_event(Event::Call(msg, tx));
    tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| "leegui: no reply".to_string())
}

/// Test hook: with `LEEGUI_TEST_JS` set, that script runs once the page has loaded and ends by calling
/// `leeguiTestDone(text)`, which prints `test: text` and closes the window (`tests/examples.sh`).
#[tauri::command]
fn leegui_test_done(app: AppHandle, text: String) {
    println!("test: {text}");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.close();
    }
}

const TEST_PRELUDE: &str = "window.leeguiTestDone = (text) => window.__TAURI__.core.invoke('leegui_test_done', { text: String(text) });\n\
window.leeguiSleep = (ms) => new Promise(r => setTimeout(r, ms));\n";

/// Lee's main-thread hook (Lee 1.4.14): the Lee program runs on another thread, the main thread serves
/// the GUI. Returns (the process's exit code) after the Lee `main` has returned.
#[no_mangle]
pub extern "C" fn lee_platform_main(
    _argc: c_int,
    _argv: *mut *mut c_char,
    run_lee: extern "C" fn(),
) -> c_int {
    ENTERED.store(true, Ordering::SeqCst);
    std::thread::Builder::new()
        .name("lee-main".into())
        .spawn(move || {
            run_lee();
            finished();
        })
        .expect("leegui: cannot start the program thread");
    gui_thread()
}

/// The Lee `main` returned: end the event loop, or wake the main thread if no window was opened.
fn finished() {
    let (lock, cv) = gate();
    lock.lock().unwrap().finished = true;
    cv.notify_all();
    if let Some(app) = APP.get() {
        app.exit(0);
    }
}

/// The main thread: wait for `leegui_open` (or the end of the program), then run the event loop until
/// the program ends.
fn gui_thread() -> c_int {
    let (lock, cv) = gate();
    let req = {
        let mut g = lock.lock().unwrap();
        loop {
            if let Some(r) = g.request.take() {
                break r;
            }
            if g.finished {
                return 0;
            }
            g = cv.wait(g).unwrap();
        }
    };
    let _ = PAGE.set(req.html);
    let _ = ASSETS.set(req.assets);
    let title = req.title;
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![lee_call, leegui_test_done])
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                if let Ok(js) = std::env::var("LEEGUI_TEST_JS") {
                    let _ = webview.eval(format!("{TEST_PRELUDE}(async () => {{ try {{ {js}\n}} catch (e) {{ leeguiTestDone('error: ' + e); }} }})();"));
                }
            }
        })
        .register_uri_scheme_protocol("leegui", |_ctx, req| serve(req.uri().path()))
        .setup(move |app| {
            let _ = APP.set(app.handle().clone());
            let url: tauri::Url = "leegui://localhost/".parse().expect("valid url");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::CustomProtocol(url))
                .title(title.clone())
                .inner_size(960.0, 640.0)
                // Keep the page's timers running when the window is in the background or covered: Lee pushes
                // progress and timers to it.
                .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
                .build()?;
            let (lock, cv) = gate();
            lock.lock().unwrap().opened = Some(true);
            cv.notify_all();
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match app {
        Ok(a) => a,
        Err(e) => {
            eprintln!("leegui: {e}");
            let mut g = lock.lock().unwrap();
            g.opened = Some(false);
            cv.notify_all();
            // Lee reports the failure; wait for its `main` to end.
            while !g.finished {
                g = cv.wait(g).unwrap();
            }
            return 0;
        }
    };
    app.run_return(|_app, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            // The last window closed: tell Lee and keep the event loop until its `main` returns (then
            // `finished` asks for the exit with a code, which goes through).
            if code.is_none() {
                api.prevent_exit();
                send_event(Event::Closed);
            }
        }
    });
    0
}

fn response(status: u16, mime: &str, body: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("content-type", mime)
        .body(body)
        .expect("valid response")
}

/// `leegui://localhost/` is the page; other paths are files of the assets directory.
fn serve(uri_path: &str) -> tauri::http::Response<Vec<u8>> {
    let not_found = || response(404, "text/plain; charset=utf-8", b"not found".to_vec());
    if uri_path.is_empty() || uri_path == "/" {
        let page = PAGE.get().cloned().unwrap_or_default();
        return response(200, "text/html; charset=utf-8", page.into_bytes());
    }
    let Some(dir) = ASSETS.get().and_then(|d| d.as_ref()) else {
        return not_found();
    };
    let rel = Path::new(uri_path.trim_start_matches('/'));
    // Only plain relative paths inside the directory (no `..`, no absolute paths).
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return not_found();
    }
    let file = dir.join(rel);
    match std::fs::read(&file) {
        Ok(bytes) => response(200, mime_for(&file), bytes),
        Err(_) => not_found(),
    }
}

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Open the window (once per process) and wait until it exists. `assets` may be empty (no assets
/// directory). Returns 0 on success, 1 if a window was already opened, 2 if the window failed, 3 if Lee
/// did not call `lee_platform_main` (Lee older than 1.4.14, or the hook was not linked in).
#[no_mangle]
pub unsafe extern "C" fn leegui_open(
    title: *const c_char,
    html: *const c_char,
    assets: *const c_char,
) -> u64 {
    if !ENTERED.load(Ordering::SeqCst) {
        return 3;
    }
    events();
    let assets = c_str(assets);
    let req = OpenRequest {
        title: c_str(title),
        html: c_str(html),
        assets: if assets.is_empty() { None } else { Some(PathBuf::from(assets)) },
    };
    let (lock, cv) = gate();
    let mut g = lock.lock().unwrap();
    if g.opened.is_some() || g.request.is_some() {
        return 1;
    }
    g.request = Some(req);
    cv.notify_all();
    while g.opened.is_none() {
        g = cv.wait(g).unwrap();
    }
    if g.opened == Some(true) {
        0
    } else {
        2
    }
}

fn set_last(s: String) -> *const c_char {
    let c = CString::new(s.replace('\0', " ")).unwrap_or_default();
    let mut last = LAST.lock().unwrap();
    *last = Some(c);
    last.as_ref().unwrap().as_ptr()
}

/// Wait for the next event: `"M" + message` (a command; answer it with `leegui_reply`), `"V" + kind \t text`
/// (from the web view) or `"Q"` (the window was closed, or never opened). An unanswered earlier command gets an empty reply.
#[no_mangle]
pub extern "C" fn leegui_next() -> *const c_char {
    wait_event(None)
}

/// As `leegui_next`, but waits at most `timeout_ms` milliseconds (0: just looks) and returns `""` when
/// nothing came.
#[no_mangle]
pub extern "C" fn leegui_poll(timeout_ms: u64) -> *const c_char {
    wait_event(Some(std::time::Duration::from_millis(timeout_ms)))
}

fn wait_event(timeout: Option<std::time::Duration>) -> *const c_char {
    use std::sync::mpsc::RecvTimeoutError;
    if let Some(prev) = CURRENT.lock().unwrap().take() {
        let _ = prev.send(String::new());
    }
    if APP.get().is_none() {
        return set_last("Q".into());
    }
    let rx = events().1.lock().unwrap();
    let ev = loop {
        let ev = match timeout {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(t) => rx.recv_timeout(t),
        };
        if let Ok(Event::View(n, kind, _)) = &ev {
            if limited(kind) {
                VIEW_WAITING.fetch_sub(1, Ordering::SeqCst);
            }
            if *n != VIEW_NUMBER.load(Ordering::SeqCst) {
                continue; // from a view that is gone
            }
        }
        break ev;
    };
    match ev {
        Ok(Event::View(_, kind, text)) => set_last(format!("V{kind}\t{text}")),
        Ok(Event::Call(msg, reply)) => {
            *CURRENT.lock().unwrap() = Some(reply);
            set_last(format!("M{msg}"))
        }
        Err(RecvTimeoutError::Timeout) => set_last(String::new()),
        Ok(Event::Closed) | Err(RecvTimeoutError::Disconnected) => set_last("Q".into()),
    }
}

/// Answer the command `leegui_next` returned last.
#[no_mangle]
pub unsafe extern "C" fn leegui_reply(text: *const c_char) {
    let s = c_str(text);
    if let Some(tx) = CURRENT.lock().unwrap().take() {
        let _ = tx.send(s);
    }
}

/// Run JavaScript in the page. Returns 0 on success, 1 if there is no window, 2 if it failed.
#[no_mangle]
pub unsafe extern "C" fn leegui_eval(js: *const c_char) -> u64 {
    let js = c_str(js);
    match APP.get().and_then(|app| app.get_webview_window("main")) {
        Some(w) => match w.eval(js) {
            Ok(()) => 0,
            Err(_) => 2,
        },
        None => 1,
    }
}

/// Close the window (as if the user closed it: `leegui_next` then returns `"Q"`).
#[no_mangle]
pub extern "C" fn leegui_close() -> u64 {
    match APP.get().and_then(|app| app.get_webview_window("main")) {
        Some(w) => match w.close() {
            Ok(()) => 0,
            Err(_) => 2,
        },
        None => 1,
    }
}

fn with_window(f: impl FnOnce(&tauri::WebviewWindow) -> tauri::Result<()>) -> u64 {
    match APP.get().and_then(|app| app.get_webview_window("main")) {
        Some(w) => match f(&w) {
            Ok(()) => 0,
            Err(_) => 2,
        },
        None => 1,
    }
}

/// Set the window's title. Returns 0 on success, 1 if there is no window, 2 if it failed.
#[no_mangle]
pub unsafe extern "C" fn leegui_set_title(title: *const c_char) -> u64 {
    let t = c_str(title);
    with_window(|w| w.set_title(&t))
}

/// Set the window's inner size in logical pixels. Returns 0 on success, 1 if there is no window, 2 if it
/// failed.
#[no_mangle]
pub extern "C" fn leegui_set_size(width: u64, height: u64) -> u64 {
    with_window(|w| w.set_size(tauri::LogicalSize::new(width as f64, height as f64)))
}

// ---- The web view ----
//
// One view for a web address, over a part of the window's page. It is a plain `wry` WebView, not one of Tauri's:
// Tauri puts its IPC into every page of its own views, here there is none, nor the `leegui:` scheme. What such a
// page can do is `window.ipc.postMessage(text)`, which reaches Lee as a `message` event that names nobody: any
// frame of any page can send one, so Lee must not trust it. wry does not pass on those of pages from a file (it
// cannot parse the address), so they load `leegui-message:TEXT` in a frame instead, which is caught before it loads.

thread_local! {
    /// Only on the main thread.
    static VIEW: RefCell<Option<wry::WebView>> = const { RefCell::new(None) };
}
/// Counts the views: events of an earlier one are dropped.
static VIEW_NUMBER: AtomicUsize = AtomicUsize::new(0);
/// Events in the queue that a page can make as many of as it likes. Above `VIEW_MOST`, more are dropped.
static VIEW_WAITING: AtomicUsize = AtomicUsize::new(0);
const VIEW_MOST: usize = 256;
const MESSAGE_MOST: usize = 4_000_000;
/// Where the view is in the window: x, y, width, height in logical pixels.
static VIEW_PLACE: Mutex<[f64; 4]> = Mutex::new([0.0, 0.0, 960.0, 640.0]);

fn limited(kind: &str) -> bool {
    !matches!(kind, "started" | "finished")
}

fn send_view(n: usize, kind: &'static str, text: String) {
    if limited(kind) {
        if text.len() > MESSAGE_MOST || VIEW_WAITING.load(Ordering::SeqCst) >= VIEW_MOST {
            return;
        }
        VIEW_WAITING.fetch_add(1, Ordering::SeqCst);
    }
    send_event(Event::View(n, kind, text));
}

/// Runs `f` on the main thread and waits for its result; `None` without a window.
fn on_main<T: Send + 'static>(f: impl FnOnce(&AppHandle) -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = channel();
    let app = APP.get()?.clone();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(f(&handle));
    })
    .ok()?;
    rx.recv().ok()
}

/// Runs `f` with the view: 0 on success, 1 if there is none, 2 if it failed.
fn with_view(f: impl FnOnce(&wry::WebView) -> wry::Result<()> + Send + 'static) -> u64 {
    on_main(|_| {
        VIEW.with_borrow(|v| match v {
            Some(v) => match f(v) {
                Ok(()) => 0,
                Err(_) => 2,
            },
            None => 1,
        })
    })
    .unwrap_or(1)
}

fn view_place() -> wry::Rect {
    let [x, y, w, h] = *VIEW_PLACE.lock().unwrap();
    wry::Rect {
        position: tauri::LogicalPosition::new(x, y).into(),
        size: tauri::LogicalSize::new(w.max(1.0), h.max(1.0)).into(),
    }
}

/// The address as the system's own parser takes it, which is stricter than the web's: `None` if it is not one
/// of `http`, `https` or `file`.
fn view_address(s: &str) -> Option<String> {
    let url: tauri::Url = s.parse().ok()?;
    if !matches!(url.scheme(), "http" | "https" | "file") {
        return None;
    }
    let host = url.as_str().find("://")? + 3;
    let (before, path) = url.as_str().split_at(host + url.as_str()[host..].find('/')?);
    let mut out = before.to_string();
    for c in path.chars() {
        if c.is_ascii_alphanumeric() || "-._~:/?#@!$&'()*+,;=%".contains(c) {
            out.push(c);
        } else {
            c.to_string().bytes().for_each(|b| out += &format!("%{b:02X}"));
        }
    }
    Some(out)
}

fn percent_decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = s.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn new_view(app: &AppHandle, url: &str) -> Option<wry::WebView> {
    let n = VIEW_NUMBER.fetch_add(1, Ordering::SeqCst) + 1;
    let files = url.starts_with("file:");
    let window = app.get_webview_window("main")?;
    let mut view = wry::WebViewBuilder::new()
        .with_bounds(view_place())
        .with_url(url)
        .with_autoplay(false)
        .with_back_forward_navigation_gestures(true)
        .with_hotkeys_zoom(true)
        .with_ipc_handler(move |r| send_view(n, "message", r.into_body()))
        .with_document_title_changed_handler(move |t| send_view(n, "title", t))
        .with_on_page_load_handler(move |e, url| {
            let kind = match e {
                wry::PageLoadEvent::Started => "started",
                wry::PageLoadEvent::Finished => "finished",
            };
            send_view(n, kind, url);
            test_view(kind);
        })
        // Of every frame. A page from the web cannot name a file (WebKit), and in a view that was not opened
        // for one nothing can.
        .with_navigation_handler(move |url| {
            if let Some(text) = url.strip_prefix("leegui-message:") {
                send_view(n, "message", percent_decode(text));
                return false;
            }
            let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
            matches!(scheme.as_str(), "http" | "https" | "about" | "blob" | "data") || (files && scheme == "file")
        })
        .with_new_window_req_handler(move |url, _| {
            send_view(n, "window", url);
            wry::NewWindowResponse::Deny
        })
        .with_download_started_handler(move |url, _| {
            send_view(n, "download", url);
            false
        })
        .with_permission_handler(|_| wry::PermissionResponse::Deny);
    if cfg!(target_os = "macos") {
        // Without a `Version` and `Safari` many sites take WebKit for something ancient.
        view = view.with_user_agent(concat!(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) ",
            "Version/18.5 Safari/605.1.15 leegui/",
            env!("CARGO_PKG_VERSION")
        ));
    }
    view.build_as_child(&window).map_err(|e| eprintln!("leegui: {e}")).ok()
}

/// Test hook: with `LEEGUI_TEST_VIEW_JS` set, that script runs in every page of the view once it has loaded,
/// and its value is printed as `view: json`.
fn test_view(kind: &str) {
    if kind != "finished" {
        return;
    }
    if let Ok(js) = std::env::var("LEEGUI_TEST_VIEW_JS") {
        VIEW.with(|v| {
            if let Ok(Some(v)) = v.try_borrow().as_deref() {
                let _ = v.evaluate_script_with_callback(&js, |r| println!("view: {r}"));
            }
        });
    }
}

/// Show a web address in the view, which is made if there is none. Returns 0 on success, 1 if there is no window,
/// 2 if it failed, 3 if this is not an address for it.
#[no_mangle]
pub unsafe extern "C" fn leegui_view_open(url: *const c_char) -> u64 {
    let Some(url) = view_address(&c_str(url)) else {
        return 3;
    };
    on_main(move |app| {
        let old = VIEW.with_borrow(|v| v.as_ref().map(|v| v.load_url(&url).is_ok()));
        // A view that may not open files is not turned into one that may.
        if let (Some(ok), false) = (old, url.starts_with("file:")) {
            return if ok { 0 } else { 2 };
        }
        VIEW.take();
        let new = new_view(app, &url);
        let ok = new.is_some();
        VIEW.set(new);
        if ok { 0 } else { 2 }
    })
    .unwrap_or(1)
}

/// Where the view is in the window, in logical pixels; also for one that is opened later.
#[no_mangle]
pub extern "C" fn leegui_view_place(x: u64, y: u64, width: u64, height: u64) -> u64 {
    *VIEW_PLACE.lock().unwrap() = [x, y, width, height].map(|n| n as f64);
    with_view(|v| v.set_bounds(view_place()))
}

/// Run JavaScript in the page of the view (its main frame).
#[no_mangle]
pub unsafe extern "C" fn leegui_view_eval(js: *const c_char) -> u64 {
    let js = c_str(js);
    with_view(move |v| v.evaluate_script(&js))
}

/// 0: back, 1: forward, 2: load again. Returns 0 on success, 1 if there is nothing to go to.
#[no_mangle]
pub extern "C" fn leegui_view_go(where_to: u64) -> u64 {
    on_main(move |_| {
        VIEW.with_borrow(|v| {
            let v = v.as_ref()?;
            match where_to {
                0 if v.can_go_back().ok()? => v.go_back().ok(),
                1 if v.can_go_forward().ok()? => v.go_forward().ok(),
                2 => v.reload().ok(),
                _ => None,
            }
        })
    })
    .flatten()
    .map_or(1, |()| 0)
}

/// The address of the page that is shown, also after it changed it without loading. It is what the page's
/// document says, which its scripts cannot forge (`location` cannot be redefined); the view's own `url` would
/// already be the next page's while that one loads. `""` when there is none, or the page is too busy to answer.
#[no_mangle]
pub extern "C" fn leegui_view_url() -> *const c_char {
    let (tx, rx) = channel::<String>();
    with_view(move |v| {
        v.evaluate_script_with_callback("location.href", move |r| {
            let _ = tx.send(r);
        })
    });
    let json = rx.recv_timeout(std::time::Duration::from_millis(300)).unwrap_or_default();
    // A JSON string; an address has no quotes or backslashes in it.
    set_last(json.trim_matches('"').replace("\\/", "/"))
}

/// Take the view away. What it kept (cookies and so on) stays for the next one.
#[no_mangle]
pub extern "C" fn leegui_view_close() -> u64 {
    VIEW_NUMBER.fetch_add(1, Ordering::SeqCst);
    on_main(|_| VIEW.take().map_or(1, |_| 0)).unwrap_or(1)
}
