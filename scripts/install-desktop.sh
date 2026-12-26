#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_SRC="$REPO_ROOT/target/release/kiban"
BIN_DST="$HOME/.local/bin/kiban"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
APP_DIR="$HOME/.local/share/applications"

mkdir -p "$HOME/.local/bin" "$ICON_DIR" "$APP_DIR"

if [[ -f "$BIN_SRC" ]]; then
  ln -sf "$BIN_SRC" "$BIN_DST"
fi

install -m 0644 "$REPO_ROOT/assets/icons/kiban.svg" "$ICON_DIR/kiban.svg"
install -m 0644 "$REPO_ROOT/assets/icons/kiban-chess.svg" "$ICON_DIR/kiban-chess.svg"
install -m 0644 "$REPO_ROOT/assets/icons/kiban-shogi.svg" "$ICON_DIR/kiban-shogi.svg"

cat > "$APP_DIR/kiban.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Kiban (Ajedrez & Shogi)
GenericName=Board Games Client
Comment=Cliente nativo en Rust para Lichess y Lishogi integrado con HyDE
Exec=/home/sanodesu/.local/bin/kiban
Icon=kiban
Terminal=false
Categories=Game;BoardGame;
StartupWMClass=kiban
Keywords=chess;shogi;lichess;lishogi;ajedrez;kiban;
EOF

cat > "$APP_DIR/kiban-chess.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Kiban Ajedrez
GenericName=Lichess Native Client
Comment=Emparejamiento rápido y partidas nativas de Lichess
Exec=/home/sanodesu/.local/bin/kiban --chess
Icon=kiban-chess
Terminal=false
Categories=Game;BoardGame;
StartupWMClass=kiban-chess
Keywords=chess;lichess;ajedrez;kiban;
EOF

cat > "$APP_DIR/kiban-shogi.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Kiban Shogi
GenericName=Lishogi Native Client
Comment=Emparejamiento rápido y partidas nativas de Lishogi
Exec=/home/sanodesu/.local/bin/kiban --shogi
Icon=kiban-shogi
Terminal=false
Categories=Game;BoardGame;
StartupWMClass=kiban-shogi
Keywords=shogi;lishogi;kiban;kanji;
EOF

update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
gtk-update-icon-cache -f "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
echo "Installed Kiban icons and 3 desktop launchers in $APP_DIR"
