//! Open RustIDE: an independent, native code editor written in Rust, part of the Open World family
//! (see docs/DECISOES.md and docs/ROADMAP.md).
//!
//! Usage: `open-rustide [folder] [files...] [--screenshot out.png [--size WxH] [--scene name]] [--export-icon dir]`

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod brand;
mod workbench;

use eframe::egui;
use std::path::PathBuf;

/// When the process started, for `OPEN_RUSTIDE_TIMING` (see docs/BENCHMARKS.md).
pub static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// With `OPEN_RUSTIDE_TIMING=<file>`, appends `label=<ms since start>` to it.
pub fn timing_mark(label: &str) {
    if let (Ok(path), Some(start)) = (std::env::var("OPEN_RUSTIDE_TIMING"), START.get()) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{label}={}", start.elapsed().as_millis());
        }
    }
}

fn main() -> eframe::Result<()> {
    START.get_or_init(std::time::Instant::now);
    let mut args = std::env::args().skip(1);
    let mut screenshot: Option<PathBuf> = None;
    let mut size = [1400.0_f32, 860.0];
    let mut scene = String::from("editor");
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
        } else if a == "--size" {
            let v = args.next().unwrap_or_default();
            match v.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?])) {
                Some(s) => size = s,
                None => {
                    eprintln!("Tamanho inválido: {v} (use LARGURAxALTURA, por exemplo 1360x860)");
                    std::process::exit(2);
                }
            }
        } else if a == "--scene" {
            scene = args.next().unwrap_or(scene);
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
        .with_inner_size(size)
        .with_min_inner_size([640.0, 400.0])
        .with_icon(egui::IconData { rgba: brand::icon_rgba(64), width: 64, height: 64 });
    if shot {
        // Drawn off screen so checks never cover what the person is doing.
        viewport = viewport.with_active(false).with_position([-20000.0, -20000.0]);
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
    eframe::run_native(
        "Open RustIDE",
        options,
        Box::new(move |cc| Ok(Box::new(workbench::Workbench::new(&cc.egui_ctx, folder, files, screenshot.map(|p| (p, scene)))))),
    )
}
