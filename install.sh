```bash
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

for cmd in curl cygpath file; do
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

TEMP_EXE="$TMP_DIR/$ASSET"

echo "3) Descargando la última versión de GitHub Releases..."

if ! curl -fL --retry 3 --connect-timeout 15 \
  "$DOWNLOAD_URL" \
  -o "$TEMP_EXE"; then
  echo "Error: no se pudo descargar ghost-hist."
  echo "Comprueba que exista un Release publicado en GitHub."
  exit 1
fi

if [[ ! -s "$TEMP_EXE" ]]; then
  echo "Error: el archivo descargado está vacío."
  exit 1
fi

echo "4) Verificando ejecutable..."

if ! file "$TEMP_EXE" | grep -qiE 'PE32|MS Windows'; then
  echo "Error: el archivo descargado no parece ser un ejecutable de Windows."
  exit 1
fi

echo "5) Instalando ghost-hist..."

BACKUP=""

if [[ -f "$TARGET" ]]; then
  BACKUP="$BIN_DIR/ghost-hist.old.$$.exe"

  if ! mv "$TARGET" "$BACKUP"; then
    echo "Error: no se pudo respaldar el ejecutable anterior."
    exit 1
  fi
fi

if ! mv "$TEMP_EXE" "$TARGET"; then
  echo "Error: no se pudo instalar ghost-hist."

  if [[ -n "$BACKUP" ]]; then
    mv "$BACKUP" "$TARGET"
  fi

  exit 1
fi

if [[ -n "$BACKUP" ]]; then
  rm -f "$BACKUP"
fi

echo "6) Configurando el arranque automático..."

touch "$BASHRC"

sed -i '/# >>> ghost-hist >>>/,/# <<< ghost-hist <<</d' "$BASHRC"
sed -i '/# ghost-hist$/d' "$BASHRC"

if [[ -s "$BASHRC" && -n "$(tail -c1 "$BASHRC")" ]]; then
  echo >> "$BASHRC"
fi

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

if [[ ! -f "$HOME/.bash_profile" &&
      ! -f "$HOME/.bash_login" &&
      ! -f "$HOME/.profile" ]]; then
  echo '[ -f "$HOME/.bashrc" ] && . "$HOME/.bashrc"' > "$HOME/.bash_profile"
fi

echo ""
echo "ghost-hist se instaló correctamente."
echo "Ubicación: $TARGET"
echo "Fuente: GitHub Releases (latest)"
echo "Cierra y vuelve a abrir Git Bash para utilizarlo."
```