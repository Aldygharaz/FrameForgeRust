// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            *s
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.as_str()
        } else {
            "Unknown panic payload"
        };
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let backtrace = std::backtrace::Backtrace::capture();
        let msg = format!(
            "FATAL PANIC at {}: {}\nBacktrace:\n{:?}",
            location, payload, backtrace
        );

        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let log_dir = std::path::Path::new(&local_app_data)
                .join("com.frameforge.desktop")
                .join("logs");
            let _ = std::fs::create_dir_all(&log_dir);
            let _ = std::fs::write(log_dir.join("crash.log"), &msg);
        }
        let _ = std::fs::write("crash.log", &msg);
        eprintln!("{}", msg);
    }));

    app_lib::run()
}
