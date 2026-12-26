use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use kiban_types::{
    ChessBoardSurface, ChessPieceStyle, EngineProfile, EngineProtocol, GameKind, PuzzleRecord,
    ServerKind, ShogiPieceStyle, ThemePreference,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML error: {0}")]
    Toml(String),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Resolves XDG config/data paths for Kiban.
pub fn app_paths() -> (PathBuf, PathBuf) {
    if let Some(proj) = ProjectDirs::from("io", "kiban", "kiban") {
        (
            proj.config_dir().to_path_buf(),
            proj.data_dir().to_path_buf(),
        )
    } else {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()));
        (home.join(".config/kiban"), home.join(".local/share/kiban"))
    }
}

/// Stores OAuth2 / Personal Access Tokens in the OS keyring with `0600` file fallback.
#[derive(Debug, Clone)]
pub struct CredentialStore {
    fallback_path: PathBuf,
    use_keyring: bool,
}

impl Default for CredentialStore {
    fn default() -> Self {
        let (cfg, _) = app_paths();
        Self::new(cfg.join("credentials.toml"), true)
    }
}

impl CredentialStore {
    pub fn new(fallback_path: PathBuf, use_keyring: bool) -> Self {
        Self {
            fallback_path,
            use_keyring,
        }
    }

    fn key_for(server: ServerKind) -> &'static str {
        match server {
            ServerKind::Lichess => "lichess",
            ServerKind::Lishogi => "lishogi",
        }
    }

    pub fn save_token(&self, server: ServerKind, token: &str) -> Result<(), StorageError> {
        let key = Self::key_for(server);
        if self.use_keyring {
            if let Ok(entry) = keyring::Entry::new("kiban", key) {
                if entry.set_password(token).is_ok() {
                    return Ok(());
                }
            }
        }
        let mut map = self.read_fallback_map()?;
        map.insert(key.to_owned(), token.to_owned());
        self.write_fallback_map(&map)
    }

    pub fn load_token(&self, server: ServerKind) -> Option<String> {
        let key = Self::key_for(server);
        if self.use_keyring {
            if let Ok(entry) = keyring::Entry::new("kiban", key) {
                if let Ok(pw) = entry.get_password() {
                    if !pw.trim().is_empty() {
                        return Some(pw);
                    }
                }
            }
        }
        self.read_fallback_map()
            .ok()
            .and_then(|mut m| m.remove(key))
            .filter(|s| !s.trim().is_empty())
    }

    pub fn delete_token(&self, server: ServerKind) -> Result<(), StorageError> {
        let key = Self::key_for(server);
        if self.use_keyring {
            if let Ok(entry) = keyring::Entry::new("kiban", key) {
                let _ = entry.delete_credential();
            }
        }
        let mut map = self.read_fallback_map()?;
        map.remove(key);
        self.write_fallback_map(&map)
    }

    fn read_fallback_map(&self) -> Result<BTreeMap<String, String>, StorageError> {
        if !self.fallback_path.exists() {
            return Ok(BTreeMap::new());
        }
        let content = std::fs::read_to_string(&self.fallback_path)?;
        toml::from_str(&content).map_err(|e| StorageError::Toml(e.to_string()))
    }

    fn write_fallback_map(&self, map: &BTreeMap<String, String>) -> Result<(), StorageError> {
        if let Some(parent) = self.fallback_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(map).map_err(|e| StorageError::Toml(e.to_string()))?;
        std::fs::write(&self.fallback_path, encoded)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.fallback_path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

/// Persisted UI preferences.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiPreferences {
    pub chess_style: ChessPieceStyle,
    #[serde(default)]
    pub chess_surface: ChessBoardSurface,
    pub shogi_style: ShogiPieceStyle,
    pub show_shogi_move_guide: bool,
    pub muted: bool,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub default_game: Option<GameKind>,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            chess_style: ChessPieceStyle::Cburnett,
            chess_surface: ChessBoardSurface::MapleWood,
            shogi_style: ShogiPieceStyle::TwoKanjiWood,
            show_shogi_move_guide: true,
            muted: false,
            theme: ThemePreference::AutoHyde,
            default_game: None,
        }
    }
}

/// Saved game record stored in local SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGameRecord {
    pub id: String,
    pub game: GameKind,
    pub source: String,
    pub first_player: String,
    pub second_player: String,
    pub initial_pos: String,
    pub moves_str: String,
    pub notation_export: String,
    pub created_at: String,
}

/// Local SQLite database backed by bundled `rusqlite`.
pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open_default() -> Result<Self, StorageError> {
        let (_, data_dir) = app_paths();
        std::fs::create_dir_all(&data_dir)?;
        Self::open_file(data_dir.join("kiban.db"))
    }

    pub fn open_file(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS preferences (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS engine_profiles (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                protocol TEXT NOT NULL,
                path TEXT NOT NULL UNIQUE
            );
            CREATE TABLE IF NOT EXISTS saved_games (
                id TEXT PRIMARY KEY,
                game TEXT NOT NULL,
                source TEXT NOT NULL,
                first_player TEXT NOT NULL,
                second_player TEXT NOT NULL,
                initial_pos TEXT NOT NULL,
                moves_str TEXT NOT NULL,
                notation_export TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS puzzles (
                id TEXT PRIMARY KEY,
                game TEXT NOT NULL,
                title TEXT NOT NULL,
                initial_pos TEXT NOT NULL,
                solution_json TEXT NOT NULL,
                rating INTEGER,
                source TEXT NOT NULL
            );
            "#,
        )?;
        self.seed_offline_puzzles()?;
        Ok(())
    }

    fn seed_offline_puzzles(&self) -> Result<(), StorageError> {
        let seeds = [
            PuzzleRecord {
                id: "offline-chess-1".into(),
                game: GameKind::Chess,
                title: "Mate del Pasillo (Ajedrez)".into(),
                initial_pos: "6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1".into(),
                solution_moves: vec!["e1e8".into()],
                rating: Some(950),
                source: "Offline".into(),
            },
            PuzzleRecord {
                id: "offline-shogi-1".into(),
                game: GameKind::Shogi,
                title: "Tsume en 1: Oro en Cabeza (頭金)".into(),
                initial_pos: "4k4/9/4P4/9/9/9/9/9/4K4 b G 1".into(),
                solution_moves: vec!["G*5b".into()],
                rating: Some(800),
                source: "Offline".into(),
            },
            PuzzleRecord {
                id: "offline-shogi-2".into(),
                game: GameKind::Shogi,
                title: "Tsume en 1: Promoción de Alfil".into(),
                initial_pos: "3gk4/9/3P5/9/9/1B7/9/9/4K4 b - 1".into(),
                solution_moves: vec!["8f5c+".into()],
                rating: Some(1100),
                source: "Offline".into(),
            },
        ];
        for p in seeds {
            let game_str = match p.game {
                GameKind::Chess => "chess",
                GameKind::Shogi => "shogi",
            };
            self.conn.execute(
                "INSERT OR IGNORE INTO puzzles (id, game, title, initial_pos, solution_json, rating, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    p.id,
                    game_str,
                    p.title,
                    p.initial_pos,
                    serde_json::to_string(&p.solution_moves)?,
                    p.rating.map(i64::from),
                    p.source
                ],
            )?;
        }
        Ok(())
    }

    pub fn load_preferences(&self) -> UiPreferences {
        let res: Result<String, _> = self.conn.query_row(
            "SELECT value_json FROM preferences WHERE key = 'ui'",
            [],
            |r| r.get(0),
        );
        res.ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_preferences(&self, prefs: &UiPreferences) -> Result<(), StorageError> {
        let json = serde_json::to_string(prefs)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO preferences (key, value_json) VALUES ('ui', ?1)",
            params![json],
        )?;
        Ok(())
    }

    pub fn upsert_engine(&self, engine: &EngineProfile) -> Result<(), StorageError> {
        let proto = match engine.protocol {
            EngineProtocol::Uci => "uci",
            EngineProtocol::Usi => "usi",
        };
        self.conn.execute(
            "INSERT OR REPLACE INTO engine_profiles (name, protocol, path) VALUES (?1, ?2, ?3)",
            params![engine.name, proto, engine.path],
        )?;
        Ok(())
    }

    pub fn list_engines(&self) -> Result<Vec<EngineProfile>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, protocol, path FROM engine_profiles ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            let proto_s: String = row.get(2)?;
            let protocol = if proto_s == "usi" {
                EngineProtocol::Usi
            } else {
                EngineProtocol::Uci
            };
            Ok(EngineProfile {
                id: Some(row.get(0)?),
                name: row.get(1)?,
                protocol,
                path: row.get(3)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn save_game(&self, g: &SavedGameRecord) -> Result<(), StorageError> {
        let game_str = match g.game {
            GameKind::Chess => "chess",
            GameKind::Shogi => "shogi",
        };
        self.conn.execute(
            "INSERT OR REPLACE INTO saved_games (id, game, source, first_player, second_player, initial_pos, moves_str, notation_export, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                g.id,
                game_str,
                g.source,
                g.first_player,
                g.second_player,
                g.initial_pos,
                g.moves_str,
                g.notation_export,
                g.created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_saved_games(&self, limit: usize) -> Result<Vec<SavedGameRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game, source, first_player, second_player, initial_pos, moves_str, notation_export, created_at FROM saved_games ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let gs: String = row.get(1)?;
            Ok(SavedGameRecord {
                id: row.get(0)?,
                game: if gs == "shogi" {
                    GameKind::Shogi
                } else {
                    GameKind::Chess
                },
                source: row.get(2)?,
                first_player: row.get(3)?,
                second_player: row.get(4)?,
                initial_pos: row.get(5)?,
                moves_str: row.get(6)?,
                notation_export: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_puzzles(&self, game: GameKind) -> Result<Vec<PuzzleRecord>, StorageError> {
        let gs = match game {
            GameKind::Chess => "chess",
            GameKind::Shogi => "shogi",
        };
        let mut stmt = self.conn.prepare(
            "SELECT id, title, initial_pos, solution_json, rating, source FROM puzzles WHERE game = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![gs], |row| {
            let sol_json: String = row.get(3)?;
            let solution_moves: Vec<String> = serde_json::from_str(&sol_json).unwrap_or_default();
            let rating: Option<i64> = row.get(4)?;
            Ok(PuzzleRecord {
                id: row.get(0)?,
                game,
                title: row.get(1)?,
                initial_pos: row.get(2)?,
                solution_moves,
                rating: rating.map(|r| r as u32),
                source: row.get(5)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_roundtrip_and_seeds() {
        let db = Database::open_in_memory().unwrap();
        let shogi_puzzles = db.list_puzzles(GameKind::Shogi).unwrap();
        assert!(shogi_puzzles.len() >= 2);
        let chess_puzzles = db.list_puzzles(GameKind::Chess).unwrap();
        assert!(!chess_puzzles.is_empty());

        let prefs = UiPreferences {
            shogi_style: ShogiPieceStyle::International,
            muted: true,
            ..Default::default()
        };
        db.save_preferences(&prefs).unwrap();
        let loaded = db.load_preferences();
        assert_eq!(loaded.shogi_style, ShogiPieceStyle::International);
        assert!(loaded.muted);
    }

    #[test]
    fn fallback_credentials_file_uses_0600_mode() {
        let path = std::env::temp_dir().join(format!("kiban-creds-{}.toml", std::process::id()));
        let store = CredentialStore::new(path.clone(), false);
        store
            .save_token(ServerKind::Lichess, "lip_test_secret")
            .unwrap();
        assert_eq!(
            store.load_token(ServerKind::Lichess).as_deref(),
            Some("lip_test_secret")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        store.delete_token(ServerKind::Lichess).unwrap();
        assert!(store.load_token(ServerKind::Lichess).is_none());
        let _ = std::fs::remove_file(path);
    }
}
