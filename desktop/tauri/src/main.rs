use formation::Session;
use std::sync::Mutex;

#[tauri::command]
fn exchange(
    frame: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Result<serde_json::Value, String> {
    Ok(session
        .lock()
        .map_err(|_| "session unavailable")?
        .handle(&frame))
}

#[tauri::command]
fn smoke_result(app: tauri::AppHandle, ok: bool) {
    if std::env::args().any(|arg| arg == "--smoke") {
        println!("Tauri preview smoke {ok}");
        app.exit(if ok { 0 } else { 1 });
    }
}

// WebKit samples GTK's logical DPI during construction. A Wayland screen can
// report -1 here, producing a negative layout viewport. Leave configured DPI
// and the compositor's separate per-output scale untouched.
#[cfg(target_os = "linux")]
fn initialize_display() {
    gtk::init().expect("initialize GTK");
    if let Some(screen) = gtk::gdk::Screen::default() {
        let dpi = screen.resolution();
        if !dpi.is_finite() || dpi <= 0.0 {
            screen.set_resolution(96.0);
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    initialize_display();

    let smoke = std::env::args().any(|arg| arg == "--smoke");
    tauri::Builder::default()
        .manage(Mutex::new(Session::default()))
        .invoke_handler(tauri::generate_handler![exchange, smoke_result])
        .on_page_load(move |view, event| {
            if event.event() != tauri::webview::PageLoadEvent::Finished {
                return;
            }
            view.window().show().expect("show preview");
            if smoke {
                view.eval(
                    r#"
                  (async () => {
                    const invoke = window.__TAURI__.core.invoke;
                    const frame = JSON.stringify({v:1,run:'test',op:'start',input:{
                      app:'architecture',models:['qwen'],prompt:'test',sources:[]}})
                    try {
                      const result = await invoke('exchange',{frame});
                      await document.fonts.ready;
                      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                      const rect = selector => document.querySelector(selector).getBoundingClientRect();
                      const composer = rect('.composer');
                      const cards = [...document.querySelectorAll('article')].map(e => e.getBoundingClientRect());
                      const ok = result.data?.accepted === true &&
                        innerWidth > 0 && innerHeight > 0 &&
                        composer.width > 200 && composer.height > 40 &&
                        composer.top > 0 && composer.bottom <= innerHeight + 1 &&
                        cards.length === 2 && cards.every(c =>
                          c.width > 120 && c.height > 100 && c.left >= 0 && c.right <= innerWidth + 1);
                      if (!ok) console.error('Invalid preview geometry', {innerWidth,innerHeight,cards,composer});
                      await invoke('smoke_result', {ok})
                    } catch (_) { await invoke('smoke_result',{ok:false}) }
                  })()"#,
                )
                .expect("start smoke test");
            }
        })
        .run(tauri::generate_context!())
        .expect("desktop failed to launch");
}
