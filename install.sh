
#!/usr/bin/env bash
set -euo pipefail

REPO="ivanrojasdev/ghost-hist"
ASSET="ghost-hist.exe"
DOWNLOAD_URL="https://github.com/$REPO/releases/latest/download/$ASSET"

BIN_DIR="$HOME/.local/bin"
BASHRC="$HOME/.bashrc"
TARGET="$BIN_DIR/ghost-hist.exe"

echo "1) Comprobando requisitos..."

if [[ "$OSTYPE" != msys* && "$OSTYPE" != cygwin* ]]; then
  echo "Error: este instalador requiere Git Bash en Windows."
  exit 1
fi

if ! command -v curl >/dev/null 2>&1; then
  echo "Error: curl no está disponible."
  exit 1
fi

echo "2) Descargando ghost-hist desde GitHub Releases..."

mkdir -p "$BIN_DIR"

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

if ! curl -fL --retry 3 --connect-timeout 15 \
  "$DOWNLOAD_URL" \
  -o "$TMP_DIR/$ASSET"; then
  echo "Error: no se pudo descargar ghost-hist."
  echo "Comprueba que exista una versión publicada en GitHub Releases."
  exit 1
fi

if [[ ! -s "$TMP_DIR/$ASSET" ]]; then
  echo "Error: el archivo descargado está vacío."
  exit 1
fi

echo "3) Instalando ghost-hist en $BIN_DIR..."

BACKUP=""

if [[ -f "$TARGET" ]]; then
  BACKUP="$BIN_DIR/ghost-hist.old.$$.exe"
  mv "$TARGET" "$BACKUP"
fi

if ! mv "$TMP_DIR/$ASSET" "$TARGET"; then
  echo "Error: no se pudo instalar ghost-hist."

  if [[ -n "$BACKUP" ]]; then
    mv "$BACKUP" "$TARGET"
  fi

  exit 1
fi

echo "4) Configurando el arranque automático..."

touch "$BASHRC"

# Elimina configuraciones anteriores
sed -i '/# >>> ghost-hist >>>/,/# <<< ghost-hist <<</d' "$BASHRC"
sed -i '/# ghost-hist$/d' "$BASHRC"

# Asegura que el archivo termine en salto de línea
if [[ -s "$BASHRC" && -n "$(tail -c1 "$BASHRC")" ]]; then
  echo >> "$BASHRC"
fi

# Configuración de ghost-hist
cat >> "$BASHRC" <<'EOF'
# >>> ghost-hist >>>
export PATH="$HOME/.local/bin:$PATH"

if [[ $- == *i* && -z "${GHOST_HIST_ACTIVE:-}" && -t 0 ]]; then
  export GHOST_HIST_ACTIVE=1
  exec ghost-hist.exe
fi
# <<< ghost-hist <<<
EOF

# Configura .bash_profile si no existe ningún archivo de inicio
if [[ ! -f "$HOME/.bash_profile" &&
      ! -f "$HOME/.bash_login" &&
      ! -f "$HOME/.profile" ]]; then
  echo '[ -f "$HOME/.bashrc" ] && . "$HOME/.bashrc"' > "$HOME/.bash_profile"
fi

echo ""
echo "ghost-hist se instaló correctamente."
echo "Cierra y vuelve a abrir Git Bash para utilizarlo."
