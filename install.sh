#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
BASHRC="$HOME/.bashrc"
START_MARKER="# >>> ghost-hist >>>"
END_MARKER="# <<< ghost-hist <<<"

echo "1) Compilando ghost-hist en modo release..."
cargo build --release

echo "2) Instalando binario en $BIN_DIR..."
mkdir -p "$BIN_DIR"
# Por si está en ejecución, evitar error de archivo bloqueado en Windows
taskkill //F //IM ghost-hist.exe >/dev/null 2>&1 || true
cp target/release/ghost-hist.exe "$BIN_DIR/ghost-hist.exe"

echo "3) Configurando $BASHRC..."
# Si ya existía una versión anterior del bloque, la eliminamos para actualizarla limpia
if grep -qF "$START_MARKER" "$BASHRC" 2>/dev/null; then
  sed -i "/$START_MARKER/,/$END_MARKER/d" "$BASHRC"
fi

cat <<'EOF' >> "$BASHRC"

# >>> ghost-hist >>>
export PATH="$HOME/.local/bin:$PATH"
if [[ $- == *i* && -z "${GHOST_HIST_ACTIVE:-}" && -t 0 ]]; then
  export GHOST_HIST_ACTIVE=1
  exec ghost-hist.exe
fi
# <<< ghost-hist <<<
EOF

echo "Listo. Cierra y vuelve a abrir Git Bash para usar ghost-hist."
