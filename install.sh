#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

BIN_DIR="$HOME/.local/bin"
BASHRC="$HOME/.bashrc"
CONFIG="$HOME/.ghost-hist.sh"

echo "1) Compilando ghost-hist en modo release..."
cargo build --release

echo "2) Instalando binario en $BIN_DIR..."
mkdir -p "$BIN_DIR"
# Windows permite renombrar un .exe en uso, así no hay que cerrar la terminal actual
rm -f "$BIN_DIR"/ghost-hist.old*.exe 2>/dev/null || true
if [[ -f "$BIN_DIR/ghost-hist.exe" ]]; then
  mv "$BIN_DIR/ghost-hist.exe" "$BIN_DIR/ghost-hist.old.$$.exe"
fi
cp target/release/ghost-hist.exe "$BIN_DIR/ghost-hist.exe"

echo "3) Configurando el arranque automático..."
cat > "$CONFIG" <<'EOF'
export PATH="$HOME/.local/bin:$PATH"
# Sin variables exportadas: VS Code las heredaría al abrirlo con "code ."
# y no arrancaría ghost-hist. No hay bucle porque ghost-hist usa "bash -c",
# que no es interactivo.
if [[ $- == *i* && -t 0 ]]; then
  trap ':' INT            # Ctrl+C no cierra este bash
  ghost-hist.exe && exit  # "exit" cierra la terminal
  trap - INT              # si ghost-hist falla, queda Git Bash normal
fi
EOF

touch "$BASHRC"
# Quita el bloque antiguo y la línea anterior, si existen
sed -i '/# >>> ghost-hist >>>/,/# <<< ghost-hist <<</d' "$BASHRC"
sed -i '/# ghost-hist$/d' "$BASHRC"
# Asegura que el archivo termine en salto de línea
if [[ -s "$BASHRC" && -n "$(tail -c1 "$BASHRC")" ]]; then
  echo >> "$BASHRC"
fi
echo '[ -f "$HOME/.ghost-hist.sh" ] && . "$HOME/.ghost-hist.sh" # ghost-hist' >> "$BASHRC"

# En un equipo nuevo, hace que Git Bash cargue .bashrc al abrirse
if [[ ! -f "$HOME/.bash_profile" && ! -f "$HOME/.bash_login" && ! -f "$HOME/.profile" ]]; then
  echo '[ -f "$HOME/.bashrc" ] && . "$HOME/.bashrc"' > "$HOME/.bash_profile"
fi

echo "Listo. Cierra y vuelve a abrir Git Bash para usar ghost-hist."
