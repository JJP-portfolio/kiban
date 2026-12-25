use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;

use kiban_render::locate_assets_root;
use kiban_types::SoundCue;

/// Non-blocking audio engine playing extracted Lichess/Lishogi `.ogg` effects.
pub struct AudioEngine {
    tx: Sender<SoundCue>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<SoundCue>();
        let assets_root = locate_assets_root();
        let _ = thread::Builder::new()
            .name("kiban-audio".into())
            .spawn(move || run_audio_loop(assets_root, rx));
        Self { tx }
    }

    pub fn play(&self, cue: SoundCue, muted: bool) {
        if muted {
            return;
        }
        let _ = self.tx.send(cue);
    }
}

fn cue_relative_path(cue: SoundCue) -> (&'static str, &'static str) {
    match cue {
        SoundCue::ChessMove => ("standard", "Move.ogg"),
        SoundCue::ChessCapture => ("standard", "Capture.ogg"),
        SoundCue::ChessCheck => ("standard", "Check.ogg"),
        SoundCue::ChessLowTime => ("standard", "LowTime.ogg"),
        SoundCue::ChessVictory => ("standard", "Victory.ogg"),
        SoundCue::ChessDefeat => ("standard", "Defeat.ogg"),
        SoundCue::ShogiMove => ("shogi", "move.ogg"),
        SoundCue::ShogiCapture => ("shogi", "capture.ogg"),
        SoundCue::ShogiByoyomi => ("shogi", "byoyomi.ogg"),
        SoundCue::ShogiVictory => ("shogi", "victory.ogg"),
        SoundCue::ShogiDefeat => ("shogi", "defeat.ogg"),
        SoundCue::Notify => ("standard", "GenericNotify.ogg"),
    }
}

fn run_audio_loop(assets_root: PathBuf, rx: mpsc::Receiver<SoundCue>) {
    let Ok(sink_handle) = rodio::DeviceSinkBuilder::open_default_sink() else {
        // Degrade silently when running without an audio output device.
        while rx.recv().is_ok() {}
        return;
    };
    while let Ok(cue) = rx.recv() {
        let (sub, file) = cue_relative_path(cue);
        let path = assets_root.join("sounds").join(sub).join(file);
        if let Ok(f) = File::open(&path) {
            if let Ok(player) = rodio::play(sink_handle.mixer(), BufReader::new(f)) {
                player.detach();
            }
        }
    }
}
