use std::path::PathBuf;
use std::process::Stdio;

use kiban_types::{EngineProfile, EngineProtocol};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("failed to spawn engine '{path}': {source}")]
    Spawn {
        path: String,
        source: std::io::Error,
    },
    #[error("engine I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("engine did not respond with expected token '{expected}'")]
    HandshakeTimeout { expected: &'static str },
    #[error("engine exited before emitting bestmove")]
    UnexpectedEof,
}

/// Evaluation snapshot parsed from UCI/USI `info` lines.
#[derive(Debug, Clone, Default)]
pub struct EngineEval {
    pub depth: Option<u32>,
    pub score_cp: Option<i32>,
    pub score_mate: Option<i32>,
    pub pv: String,
}

/// Result of a single engine search request.
#[derive(Debug, Clone)]
pub struct EngineSearchResult {
    pub bestmove: String,
    pub eval: EngineEval,
}

/// Async child-process controller supporting both UCI (Chess) and USI (Shogi).
pub struct LocalEngineSession {
    pub protocol: EngineProtocol,
    pub name: String,
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl LocalEngineSession {
    pub async fn spawn(profile: &EngineProfile) -> Result<Self, EngineError> {
        let mut child = Command::new(&profile.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|source| EngineError::Spawn {
                path: profile.path.clone(),
                source,
            })?;

        let stdin = child.stdin.take().ok_or(EngineError::UnexpectedEof)?;
        let stdout = BufReader::new(child.stdout.take().ok_or(EngineError::UnexpectedEof)?);
        let mut session = Self {
            protocol: profile.protocol,
            name: profile.name.clone(),
            _child: child,
            stdin,
            stdout,
        };
        session.handshake().await?;
        Ok(session)
    }

    async fn send_line(&mut self, line: &str) -> Result<(), EngineError> {
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.write_all(b"\n").await?;
        self.stdin.flush().await?;
        Ok(())
    }

    async fn handshake(&mut self) -> Result<(), EngineError> {
        let (init_cmd, ok_tok) = match self.protocol {
            EngineProtocol::Uci => ("uci", "uciok"),
            EngineProtocol::Usi => ("usi", "usiok"),
        };
        self.send_line(init_cmd).await?;
        self.wait_for_token(ok_tok).await?;
        self.send_line("isready").await?;
        self.wait_for_token("readyok").await?;
        self.send_line("usinewgame").await?;
        Ok(())
    }

    async fn wait_for_token(&mut self, token: &'static str) -> Result<(), EngineError> {
        let mut line = String::new();
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            loop {
                line.clear();
                let n = self.stdout.read_line(&mut line).await?;
                if n == 0 {
                    return Err(EngineError::UnexpectedEof);
                }
                let trimmed = line.trim();
                if let Some(id_name) = trimmed.strip_prefix("id name ") {
                    self.name = id_name.to_owned();
                }
                if trimmed == token {
                    return Ok(());
                }
            }
        })
        .await
        .map_err(|_| EngineError::HandshakeTimeout { expected: token })?
    }

    /// Requests a move from the engine with a fixed search time (`movetime_ms`).
    pub async fn search_movetime(
        &mut self,
        initial_pos: &str,
        moves: &[String],
        movetime_ms: u64,
    ) -> Result<EngineSearchResult, EngineError> {
        let pos_cmd = build_position_command(self.protocol, initial_pos, moves);
        self.send_line(&pos_cmd).await?;
        let go_cmd = match self.protocol {
            EngineProtocol::Uci => format!("go movetime {movetime_ms}"),
            EngineProtocol::Usi => format!("go byoyomi {movetime_ms}"),
        };
        self.send_line(&go_cmd).await?;

        let mut line = String::new();
        let mut eval = EngineEval::default();
        loop {
            line.clear();
            let n = self.stdout.read_line(&mut line).await?;
            if n == 0 {
                return Err(EngineError::UnexpectedEof);
            }
            let trimmed = line.trim();
            if trimmed.starts_with("info ") {
                update_eval_from_info(&mut eval, trimmed);
            } else if let Some(rest) = trimmed.strip_prefix("bestmove ") {
                let bestmove = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("resign")
                    .to_owned();
                return Ok(EngineSearchResult { bestmove, eval });
            }
        }
    }

    pub async fn quit(mut self) {
        let _ = self.send_line("quit").await;
    }
}

pub fn build_position_command(
    protocol: EngineProtocol,
    initial_pos: &str,
    moves: &[String],
) -> String {
    let is_start =
        initial_pos.trim().is_empty() || initial_pos.trim().eq_ignore_ascii_case("startpos");
    let mut cmd = match (protocol, is_start) {
        (_, true) => "position startpos".to_owned(),
        (EngineProtocol::Uci, false) => format!("position fen {}", initial_pos.trim()),
        (EngineProtocol::Usi, false) => format!("position sfen {}", initial_pos.trim()),
    };
    if !moves.is_empty() {
        cmd.push_str(" moves ");
        cmd.push_str(&moves.join(" "));
    }
    cmd
}

fn update_eval_from_info(eval: &mut EngineEval, line: &str) {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let mut i = 1;
    while i < tokens.len() {
        match tokens[i] {
            "depth" if i + 1 < tokens.len() => {
                eval.depth = tokens[i + 1].parse().ok();
                i += 2;
            }
            "score" if i + 2 < tokens.len() => {
                match tokens[i + 1] {
                    "cp" => {
                        eval.score_cp = tokens[i + 2].parse().ok();
                        eval.score_mate = None;
                    }
                    "mate" => {
                        eval.score_mate = tokens[i + 2].parse().ok();
                        eval.score_cp = None;
                    }
                    _ => {}
                }
                i += 3;
            }
            "pv" => {
                eval.pv = tokens[i + 1..].join(" ");
                break;
            }
            _ => i += 1,
        }
    }
}

/// Scans `$PATH` for well-known Chess (UCI) and Shogi (USI) engines.
pub fn discover_local_engines() -> Vec<EngineProfile> {
    let candidates = [
        ("stockfish", "Stockfish", EngineProtocol::Uci),
        (
            "fairy-stockfish",
            "Fairy-Stockfish (UCI)",
            EngineProtocol::Uci,
        ),
        (
            "fairy-stockfish",
            "Fairy-Stockfish (USI)",
            EngineProtocol::Usi,
        ),
        ("yaneuraou", "YaneuraOu", EngineProtocol::Usi),
        ("gpsfish", "GPSFish", EngineProtocol::Usi),
    ];
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_var).collect();
    let mut found = Vec::new();
    for (bin, label, protocol) in candidates {
        for dir in &dirs {
            let full = dir.join(bin);
            if full.is_file() {
                found.push(EngineProfile {
                    id: None,
                    name: label.to_owned(),
                    protocol,
                    path: full.to_string_lossy().into_owned(),
                });
                break;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_usi_subprocess_handshake_and_bestmove() {
        let script = r#"
while IFS= read -r line; do
  case "$line" in
    usi) echo "id name MockShogi"; echo "usiok" ;;
    isready) echo "readyok" ;;
    go*) echo "info depth 5 score cp 120 pv 7g7f 3c3d"; echo "bestmove 7g7f" ;;
    quit) exit 0 ;;
  esac
done
"#;
        let path = std::env::temp_dir().join(format!("kiban-mock-usi-{}.sh", std::process::id()));
        std::fs::write(&path, format!("#!/usr/bin/env sh\n{script}")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let profile = EngineProfile {
            id: None,
            name: "Mock".into(),
            protocol: EngineProtocol::Usi,
            path: path.to_string_lossy().into_owned(),
        };
        let mut session = LocalEngineSession::spawn(&profile).await.unwrap();
        assert_eq!(session.name, "MockShogi");
        let res = session.search_movetime("startpos", &[], 200).await.unwrap();
        assert_eq!(res.bestmove, "7g7f");
        assert_eq!(res.eval.depth, Some(5));
        assert_eq!(res.eval.score_cp, Some(120));
        session.quit().await;
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn build_position_cmd_variants() {
        assert_eq!(
            build_position_command(EngineProtocol::Uci, "startpos", &["e2e4".into()]),
            "position startpos moves e2e4"
        );
        assert_eq!(
            build_position_command(EngineProtocol::Usi, "9/9/9 b - 1", &["P*5e".into()]),
            "position sfen 9/9/9 b - 1 moves P*5e"
        );
    }
}
