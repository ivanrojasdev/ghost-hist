# ghost-hist

Un editor de línea minimalista y rápido escrito en **Rust** para **Git Bash** (Windows) que muestra **sugerencias fantasma en gris** basadas únicamente en tu historial (`~/.bash_history`).

Se ejecuta de forma permanente al abrir Git Bash (sin atajos de teclado) y reemplaza la sesión mediante `exec` para evitar la sobrecarga de los scripts en Bash puro.

## Requisitos

- **Git Bash** (Windows)
- **Rust y Cargo** instalados (`rustup`)

## Instalación

Clona el repositorio y ejecuta el script de instalación:

```bash
git clone [https://github.com/ivanrojasdev/ghost-hist.git](https://github.com/ivanrojasdev/ghost-hist.git)
cd ghost-hist
./install.sh
```

Luego **cierra y vuelve a abrir Git Bash** para que `ghost-hist` se inicie automáticamente.

### ¿Qué hace `install.sh`?

1. Compila `ghost-hist` en modo `--release`.
2. Copia el ejecutable a `~/.local/bin/ghost-hist.exe`.
3. Agrega la configuración al final de `~/.bashrc` (reemplazando cualquier bloque anterior de `ghost-hist`).

## Uso y atajos

| Tecla / Comando     | Acción                                              |
| :------------------ | :-------------------------------------------------- |
| **`Tab`** o **`→`** | Acepta la sugerencia fantasma en gris               |
| **`↑` / `↓`**       | Navega por el historial                             |
| **`Enter`**         | Ejecuta el comando y lo guarda en `~/.bash_history` |
| **`Ctrl + C`**      | Limpia la línea actual                              |
| **`exit`**          | Cierra la ventana de la terminal                    |

## Actualizar

Si haces cambios o descargas una nueva versión del repo:

```bash
git pull
./install.sh
```

_(El script cierra automáticamente cualquier instancia activa de `ghost-hist.exe` antes de reemplazar el binario.)_

## Desinstalar

1. Elimina el bloque entre `# >>> ghost-hist >>>` y `# <<< ghost-hist <<<` en tu archivo `~/.bashrc`.
2. Borra el ejecutable:
   ```bash
   rm -f ~/.local/bin/ghost-hist.exe
   ```
