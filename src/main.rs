// DataDive - an open source desktop app for exploring data and building interactive reports.
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod app;
mod charts;
mod panels;

pub use datadive_core::{data, engine, model, pbix};

use eframe::egui;

fn parse_args() -> app::Args {
    let mut a = app::Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--screenshot" => a.screenshot = it.next().map(Into::into),
            "--page" => a.page = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--view" => a.view = it.next(),
            "--select" => a.select = it.next().and_then(|v| v.parse().ok()),
            "--open" => a.open = it.next().map(Into::into),
            other if !other.starts_with("--") => a.open = Some(other.into()),
            _ => {}
        }
    }
    a
}

fn main() -> eframe::Result {
    let args = parse_args();
    let shot = args.screenshot.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("DataDive")
        .with_inner_size([1480.0, 900.0])
        .with_min_inner_size([980.0, 620.0]);
    if shot {
        // A check must never steal focus: open without activating, and (on Windows) behind other windows.
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native("DataDive", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, args.clone())))))
}
