
#!/usr/bin/env bash
set -euo pipefail

REPO="ivanrojasdev/ghost-hist"
ASSET="ghost-hist.exe"
DOWNLOAD_URL="https://github.com/$REPO/releases/latest/download/$ASSET"

BASHRC="$HOME/.bashrc"

echo "1) Comprobando requisitos..."

if [[ "$OSTYPE" != msys* && "$OSTYPE" != cygwin* ]]; then
  echo "Error: este instalador requiere Git Bash en Windows."
  exit 1
fi

for cmd in curl cygpath; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Error: no se encontró el comando $cmd."
    exit 1
  fi
done

if [[ -z "${LOCALAPPDATA:-}" ]]; then
  echo "Error: no se encontró la variable LOCALAPPDATA."
  exit 1
fi

LOCAL_APP_DATA="$(cygpath -u "$LOCALAPPDATA")"

BIN_DIR="$LOCAL_APP_DATA/Programs/ghost-hist"
TARGET="$BIN_DIR/$ASSET"

echo "2) Preparando directorio de instalación..."

mkdir -p "$BIN_DIR"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "3) Descargando ghost-hist desde GitHub Releases..."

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

echo "4) Instalando ghost-hist..."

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

if [[ -n "$BACKUP" ]]; then
  rm -f "$BACKUP"
fi

echo "5) Configurando el arranque automático..."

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
if [[ -n "${LOCALAPPDATA:-}" ]]; then
  export PATH="$(cygpath -u "$LOCALAPPDATA")/Programs/ghost-hist:$PATH"
fi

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
echo "Ubicación: $TARGET"
echo "Cierra y vuelve a abrir Git Bash para utilizarlo."
