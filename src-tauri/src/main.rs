#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod storage;
use std::sync::Mutex;
use tauri::{webview::{DownloadEvent, PageLoadEvent, WebviewBuilder}, AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl};

struct Db(Mutex<rusqlite::Connection>);
const TOP: f64 = 90.0;
// одинаковые аргументы с tauri.conf.json, иначе WebView2 не создаст вкладку
const ARGS: &str = r#"--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --host-resolver-rules="MAP doubleclick.net ~NOTFOUND, MAP *.doubleclick.net ~NOTFOUND, MAP googlesyndication.com ~NOTFOUND, MAP *.googlesyndication.com ~NOTFOUND, MAP googleadservices.com ~NOTFOUND, MAP *.googleadservices.com ~NOTFOUND, MAP google-analytics.com ~NOTFOUND, MAP *.google-analytics.com ~NOTFOUND, MAP adservice.google.com ~NOTFOUND, MAP *.adservice.google.com ~NOTFOUND, MAP adnxs.com ~NOTFOUND, MAP *.adnxs.com ~NOTFOUND, MAP taboola.com ~NOTFOUND, MAP *.taboola.com ~NOTFOUND, MAP outbrain.com ~NOTFOUND, MAP *.outbrain.com ~NOTFOUND, MAP criteo.com ~NOTFOUND, MAP *.criteo.com ~NOTFOUND, MAP criteo.net ~NOTFOUND, MAP *.criteo.net ~NOTFOUND, MAP amazon-adsystem.com ~NOTFOUND, MAP *.amazon-adsystem.com ~NOTFOUND, MAP adsafeprotected.com ~NOTFOUND, MAP *.adsafeprotected.com ~NOTFOUND, MAP moatads.com ~NOTFOUND, MAP *.moatads.com ~NOTFOUND, MAP pubmatic.com ~NOTFOUND, MAP *.pubmatic.com ~NOTFOUND, MAP rubiconproject.com ~NOTFOUND, MAP *.rubiconproject.com ~NOTFOUND, MAP openx.net ~NOTFOUND, MAP *.openx.net ~NOTFOUND, MAP adform.net ~NOTFOUND, MAP *.adform.net ~NOTFOUND, MAP scorecardresearch.com ~NOTFOUND, MAP *.scorecardresearch.com ~NOTFOUND, MAP an.yandex.ru ~NOTFOUND, MAP *.an.yandex.ru ~NOTFOUND, MAP mc.yandex.ru ~NOTFOUND, MAP *.mc.yandex.ru ~NOTFOUND, MAP adfox.ru ~NOTFOUND, MAP *.adfox.ru ~NOTFOUND, MAP ad.mail.ru ~NOTFOUND, MAP *.ad.mail.ru ~NOTFOUND, MAP mgid.com ~NOTFOUND, MAP *.mgid.com ~NOTFOUND, MAP popads.net ~NOTFOUND, MAP *.popads.net ~NOTFOUND, MAP propellerads.com ~NOTFOUND, MAP *.propellerads.com ~NOTFOUND""#;
fn s<E: ToString>(e: E) -> String { e.to_string() }

// async: создание WebView2 в синхронной команде зависает на Windows
#[tauri::command]
async fn show(app: AppHandle, id: String, url: Option<String>, w: f64, h: f64) -> Result<(), String> {
    for (label, view) in app.webviews() {
        if label.starts_with("tab") && label != id { view.hide().map_err(s)?; }
    }
    if id.is_empty() { return Ok(()); }
    let url = match url {
        Some(u) => {
            let u: url::Url = u.parse().map_err(s)?;
            if !matches!(u.scheme(), "http" | "https") { return Err("Только http и https".into()); }
            Some(u)
        }
        None => None,
    };
    let pos = LogicalPosition::new(8.0, TOP);
    let size = LogicalSize::new((w - 16.0).max(1.0), (h - TOP - 8.0).max(1.0));
    if let Some(mut view) = app.get_webview(&id) {
        if let Some(u) = url { view.navigate(u).map_err(s)?; }
        view.set_position(pos).map_err(s)?;
        view.set_size(size).map_err(s)?;
        view.show().map_err(s)?;
    } else if let Some(u) = url {
        let mut builder = WebviewBuilder::new(&id, WebviewUrl::External(u)).on_page_load(|view, p| {
            if p.event() != PageLoadEvent::Finished { return; }
            let url = p.url().to_string();
            if !url.starts_with("http") { return; }
            let db = view.state::<Db>();
            if !view.label().ends_with('p') { if let Ok(db) = db.0.lock() { let _ = storage::visit(&db, &url); } }
            let _ = view.emit_to("main", "loaded", (view.label().to_string(), url));
        }).incognito(id.ends_with('p')).additional_browser_args(ARGS).browser_extensions_enabled(true).initialization_script(include_str!("adblock.js")).on_download(|view, e| {
            let msg = match e {
                DownloadEvent::Requested { url, destination } => (url.to_string(), destination.display().to_string(), "Загружается"),
                DownloadEvent::Finished { url, path, success } => (url.to_string(), path.map(|p| p.display().to_string()).unwrap_or_default(), if success { "Готово" } else { "Ошибка" }),
                _ => return true,
            };
            let _ = view.emit_to("main", "download", msg);
            true
        });
        if !id.ends_with('p') {
            let ext = app.path().app_data_dir().map_err(s)?.join("extensions");
            if ext.is_dir() { builder = builder.extensions_path(ext); }
        }
        // ссылки "в новом окне" открываются новой вкладкой
        let (handle, private) = (app.clone(), id.ends_with('p'));
        builder = builder.on_new_window(move |url, _| {
            if url.scheme().starts_with("http") { let _ = handle.emit_to("main", "newtab", (url.to_string(), private)); }
            tauri::webview::NewWindowResponse::Deny
        });
        app.get_window("main").ok_or("нет окна")?.add_child(builder, pos, size).map_err(s)?;
    }
    Ok(())
}
#[tauri::command]
fn page(app: AppHandle, id: String, action: String) -> Result<(), String> {
    let code = match action.as_str() {
        "back" => "history.back()", "forward" => "history.forward()", "reload" => "location.reload()",
        "close" => return app.get_webview(&id).map_or(Ok(()), |v| v.close().map_err(s)),
        _ => return Err("неизвестное действие".into()),
    };
    app.get_webview(&id).map_or(Ok(()), |v| v.eval(code).map_err(s))
}
#[tauri::command]
fn list(db: State<Db>, bookmarks: bool, q: String) -> Result<Vec<String>, String> {
    storage::list(&*db.0.lock().map_err(s)?, bookmarks, &q).map_err(s)
}
#[tauri::command]
fn toggle(db: State<Db>, url: String) -> Result<(), String> {
    storage::toggle(&*db.0.lock().map_err(s)?, &url).map_err(s)
}
#[tauri::command]
fn clear(db: State<Db>) -> Result<(), String> {
    storage::clear(&*db.0.lock().map_err(s)?).map(|_| ()).map_err(s)
}
#[tauri::command]
fn folder(app: AppHandle) -> Result<(), String> {
    std::process::Command::new("explorer").arg(app.path().download_dir().map_err(s)?).spawn().map(|_| ()).map_err(s)
}
fn copy(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy(&e.path(), &t)?; } else { std::fs::copy(e.path(), t)?; }
    }
    Ok(())
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Db(Mutex::new(storage::open(&dir)?)));
            let (src, dst) = (app.path().resource_dir()?.join("extensions"), dir.join("extensions"));
            let m = "ubol/manifest.json";
            if std::fs::read(src.join(m)).ok() != std::fs::read(dst.join(m)).ok() {
                let _ = std::fs::remove_dir_all(&dst);
                if let Err(e) = copy(&src, &dst) { eprintln!("adblock: {e}"); }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![show, page, list, toggle, clear, folder])
        .run(tauri::generate_context!())
        .expect("ошибка запуска");
}
