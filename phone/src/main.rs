//! `formation-phone`: see and steer Formation from a phone or a browser. It
//! serves one page on this computer, to devices its owner paired, and hands
//! what they confirm to the headless worker beside it. It sends alerts to
//! those devices. It adds no rule about runs of its own.
mod acts;
mod api;
mod board;
mod http;
mod push;
mod qr;
mod setup;
mod store;
mod watch;
#[path = "../../local/workbench.rs"]
#[allow(dead_code)]
mod wb;
mod worker;

use std::{
    io::Read,
    net::{Ipv4Addr, TcpListener},
    process::ExitCode,
    sync::Arc,
};

/// A refusal is one plain sentence for the owner.
pub type Res<T> = Result<T, String>;

const HELP: &str = "formation-phone: the page for your phone and browser.

'formation phone' sets it up and pairs devices.

  --serve        Answer paired devices on this computer's own port.
  --ask          Answer one request from 'formation phone', read from stdin.
  --version, -V  Show the version.
";

fn serve() -> Res<()> {
    let port = store::read()?.port;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|_| format!("Port {port} on this computer is in use."))?;
    let api = Arc::new(api::Api::new(port));
    api.watch.start();
    println!("Formation's page is at http://localhost:{port}");
    http::serve(&listener, move |request| api.answer(request));
    Ok(())
}

fn ask() -> Res<serde_json::Value> {
    let mut text = vec![];
    std::io::stdin()
        .lock()
        .take(64 * 1024)
        .read_to_end(&mut text)
        .map_err(|e| e.to_string())?;
    let ask = serde_json::from_slice(&text).map_err(|_| "This request is not understood.")?;
    serde_json::to_value(setup::ask(ask)?).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--serve"] => serve(),
        ["--ask"] => {
            let (answer, code) = match ask() {
                Ok(answer) => (answer, 0),
                Err(why) => (serde_json::json!({"error": why}), 1),
            };
            println!("{answer}");
            return ExitCode::from(code);
        }
        ["--version" | "-V"] => {
            println!("formation-phone {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--help" | "-h"] => {
            print!("{HELP}");
            Ok(())
        }
        _ => {
            eprint!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("formation-phone: {why}");
            ExitCode::FAILURE
        }
    }
}
