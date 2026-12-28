# ghost-hist

Un editor de línea minimalista y rápido escrito en **Rust** para **Git Bash** (Windows) que muestra **sugerencias fantasma en gris** basadas únicamente en tu historial (`~/.bash_history`).

Se inicia automáticamente al abrir Git Bash, sin necesidad de atajos de teclado. Utiliza `exec` para reemplazar el proceso de Bash y evitar procesos adicionales innecesarios.

## Requisitos

- **Git Bash** (Windows).
- **Git**.
- **Conexión a Internet** para descargar el ejecutable desde GitHub Releases.

**Nota:** No necesitas instalar Rust ni Cargo. El ejecutable ya está compilado y se descarga automáticamente durante la instalación.

## Instalación

Abre Git Bash y ejecuta los siguientes comandos:

```bash
# Elimina una copia anterior del repositorio, si existe
rm -rf ~/ghost-hist
git clone https://github.com/ivanrojasdev/ghost-hist.git
cd ghost-hist
./install.sh
```
Despues de la instalación elimina la carpeta del repositorio junto con todo su contenido
```bash
rm -rf ~/ghost-hist
```

Luego, **cierra y vuelve a abrir Git Bash** para que `ghost-hist` se inicie automáticamente.

**Importante:** El comando `rm -rf ~/ghost-hist` elimina la carpeta del repositorio y cualquier cambio local que no hayas subido a GitHub. No elimina el ejecutable instalado ni tu historial de Bash.

### ¿Qué hace `install.sh`?

1. Comprueba que se esté ejecutando en Git Bash sobre Windows.
2. Descarga el ejecutable precompilado desde GitHub Releases.
3. Instala el ejecutable en `~/.local/bin/ghost-hist.exe`.
4. Configura el `PATH` para que Git Bash encuentre el ejecutable.
5. Agrega la configuración de inicio automático directamente en `~/.bashrc`.
6. Reemplaza cualquier bloque de configuración anterior de `ghost-hist` para evitar duplicados.
7. Si es necesario, configura `.bash_profile` para que Git Bash cargue `.bashrc`.

**Nota:** No se crea ningún archivo adicional de configuración. Todo se gestiona directamente desde `~/.bashrc`.

## Uso y atajos

| Tecla / Comando | Acción |
| :--- | :--- |
| **`Tab`** o **`→`** | Acepta la sugerencia fantasma en gris. |
| **`↑` / `↓`** | Navega por el historial. |
| **`Enter`** | Ejecuta el comando y lo guarda en `~/.bash_history`. |
| **`Ctrl + C`** | Limpia la línea actual. |
| **`exit`** | Cierra la sesión de `ghost-hist`. |

## Actualizar

Para descargar la última versión del repositorio y actualizar el ejecutable, ejecuta:

```bash
cd ~/ghost-hist
git pull
./install.sh
```

El instalador descarga la última versión publicada en GitHub Releases y reemplaza el ejecutable anterior. También actualiza el bloque de configuración en `~/.bashrc`, sin generar entradas duplicadas.

## Desinstalar

1. Elimina el bloque de configuración de `ghost-hist` de `~/.bashrc`:

   ```bash
   sed -i '/# >>> ghost-hist >>>/,/# <<< ghost-hist <<</d' ~/.bashrc
   ```

2. Elimina el ejecutable:

   ```bash
   rm -rf "$LOCALAPPDATA/Programs/ghost-hist"
   ```

3. Abre una nueva sesión de Git Bash.

**Nota:** La desinstalación no elimina tu historial (`~/.bash_history`) ni modifica tus demás configuraciones de Bash.
