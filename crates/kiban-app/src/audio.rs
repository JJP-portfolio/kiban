use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;

use kiban_render::locate_assets_root;
use kiban_types::SoundCue;

/// Non-blocking audio engine with all `.ogg` sound cues preloaded in RAM for <0.2ms latency.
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

const ALL_CUES: [SoundCue; 12] = [
    SoundCue::ChessMove,
    SoundCue::ChessCapture,
    SoundCue::ChessCheck,
    SoundCue::ChessLowTime,
    SoundCue::ChessVictory,
    SoundCue::ChessDefeat,
    SoundCue::ShogiMove,
    SoundCue::ShogiCapture,
    SoundCue::ShogiByoyomi,
    SoundCue::ShogiVictory,
    SoundCue::ShogiDefeat,
    SoundCue::Notify,
];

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

fn preload_sounds(assets_root: &Path) -> HashMap<SoundCue, Arc<[u8]>> {
    let mut map = HashMap::with_capacity(ALL_CUES.len());
    for cue in ALL_CUES {
        let (sub, file) = cue_relative_path(cue);
        let path = assets_root.join("sounds").join(sub).join(file);
        if let Ok(bytes) = std::fs::read(&path) {
            map.insert(cue, Arc::from(bytes));
        }
    }
    map
}

fn run_audio_loop(assets_root: PathBuf, rx: mpsc::Receiver<SoundCue>) {
    let Ok(sink_handle) = rodio::DeviceSinkBuilder::open_default_sink() else {
        while rx.recv().is_ok() {}
        return;
    };
    let bank = preload_sounds(&assets_root);
    while let Ok(cue) = rx.recv() {
        if let Some(bytes) = bank.get(&cue) {
            let owned = bytes.to_vec();
            if let Ok(player) = rodio::play(sink_handle.mixer(), Cursor::new(owned)) {
                player.detach();
            }
        }
    }
}
