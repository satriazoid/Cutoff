// GUI subsystem: no console window pops up when launched from Explorer.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod backend;

use eframe::egui::ViewportBuilder;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        run_gui().unwrap_or_else(|e| {
            eprintln!("GUI error: {e}");
            std::process::exit(1);
        });
        return;
    }

    match args.first().map(String::as_str) {
        Some("status") => {
            let s = backend::get_status();
            if let Some(e) = s.error {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
            println!(
                "battery={} enabled={} start={} stop={}",
                s.battery_key, s.enabled, s.start, s.stop
            );
        }
        Some("on") => {
            let stop = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(80);
            let start = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(75);
            report(backend::set_on(stop, start))
        }
        Some("off") => report(backend::set_off()),
        _ => {
            let s = backend::get_status();
            if s.battery_key.is_empty() {
                eprintln!("tidak ada baterai lenovo terdeteksi");
                std::process::exit(1);
            }
            if let Some(e) = s.error {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
            println!(
                "battery={} enabled={} start={} stop={}",
                s.battery_key, s.enabled, s.start, s.stop
            );
        }
    }
}

fn report(result: Result<String, backend::Error>) {
    match result {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn run_gui() -> eframe::Result {
    // App icon (RGBA, 64x64) used for the window chrome and taskbar while running.
    let icon_data = eframe::egui::IconData {
        rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([380.0, 560.0])
            .with_min_inner_size([320.0, 400.0])
            .with_icon(icon_data),
        ..Default::default()
    };
    eframe::run_native(
        "Battery Charge Threshold",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}