//! A record of failures: when something panics, what and where is written to
//! `streamtube-crash.log` next to the program (the release build has no console, so
//! without this a failure just closes the app).

use std::io::Write;
use std::path::PathBuf;

fn log_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("streamtube-crash.log")))
        .unwrap_or_else(|| PathBuf::from("streamtube-crash.log"))
}

pub fn note(text: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path()) {
        let _ = writeln!(f, "[{}] {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), text);
    }
}

pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let trace = std::backtrace::Backtrace::force_capture();
        note(&format!("panic: {info}\n{trace}\n"));
        previous(info);
    }));
}
