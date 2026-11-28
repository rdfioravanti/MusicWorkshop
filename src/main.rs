mod audio;
mod midi_export;
mod music;
mod session;
mod ui;

use std::sync::mpsc;

use audio::spawn_audio_engine;
use eframe::egui;
use ui::MusicWorkshopApp;

fn main() -> eframe::Result<()> {
    let (audio_tx, audio_stream, audio_status) = match spawn_audio_engine() {
        Ok((tx, stream, info)) => (tx, Some(stream), info),
        Err(err) => {
            let msg = format!("Audio fallback (silent): {err}");
            eprintln!("{msg}");
            let (tx, _rx) = mpsc::channel();
            (tx, None, msg)
        }
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1340.0, 840.0]),
        ..Default::default()
    };

    eframe::run_native(
        "MusicWorkshop",
        native_options,
        Box::new(|_cc| {
            Ok(Box::new(MusicWorkshopApp::new(
                audio_tx,
                audio_stream,
                audio_status,
            )))
        }),
    )
}