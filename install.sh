#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="$HOME/.local/bin"
BASHRC="$HOME/.bashrc"
MARKER="# >>> ghost-hist >>>"

echo "1) Compilando ghost-hist en modo release..."
cargo build --release

echo "2) Instalando binario en $BIN_DIR..."
mkdir -p "$BIN_DIR"
cp target/release/ghost-hist.exe "$BIN_DIR/ghost-hist.exe"

echo "3) Configurando $BASHRC..."
if ! grep -qF "$MARKER" "$BASHRC" 2>/dev/null; then
  cat <<'EOF' >> "$BASHRC"

# >>> ghost-hist >>>
export PATH="$HOME/.local/bin:$PATH"
shopt -s histappend
HISTCONTROL=ignoredups:erasedups
PROMPT_COMMAND="history -a; $PROMPT_COMMAND"

__ghost_hist_widget() {
  local cmd
  cmd=$(ghost-hist.exe)
  if [[ -n "$cmd" ]]; then
    history -s "$cmd"
    READLINE_LINE="$cmd"
    READLINE_POINT=${#cmd}
  fi
}
bind -x '"\C-g": __ghost_hist_widget'
# <<< ghost-hist <<<
EOF
  echo "Bloque agregado a $BASHRC."
else
  echo "ghost-hist ya estaba configurado en $BASHRC (no se duplicó)."
fi

echo "Listo. Ejecuta: source ~/.bashrc"
