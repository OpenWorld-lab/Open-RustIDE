//! Open RustIDE: an independent, native code editor written in Rust, modelled on the architecture
//! of VS Code (see ARCHITECTURE.md and PLAN.md).
//!
//! Usage: `open-rustide [folder] [files...] [--screenshot out.png] [--export-icon dir]`

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod brand;
mod workbench;

use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut screenshot: Option<PathBuf> = None;
    let mut folder: Option<PathBuf> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    while let Some(a) = args.next() {
        if a == "--export-icon" {
            let dir = PathBuf::from(args.next().unwrap_or_else(|| "assets".into()));
            if let Err(e) = brand::export(&dir) {
                eprintln!("Não deu para exportar o ícone: {e}");
                std::process::exit(1);
            }
            return Ok(());
        } else if a == "--screenshot" {
            screenshot = args.next().map(PathBuf::from);
        } else if !a.starts_with("--") {
            let p = PathBuf::from(&a);
            if p.is_dir() && folder.is_none() {
                folder = Some(p);
            } else {
                files.push(p);
            }
        }
    }
    let shot = screenshot.is_some();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Open RustIDE")
        .with_inner_size([1400.0, 860.0])
        .with_min_inner_size([640.0, 400.0])
        .with_icon(egui::IconData { rgba: brand::icon_rgba(64), width: 64, height: 64 });
    if shot {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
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
    eframe::run_native("Open RustIDE", options, Box::new(move |cc| Ok(Box::new(workbench::Workbench::new(&cc.egui_ctx, folder, files, screenshot)))))
}
