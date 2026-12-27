# ghost-hist

Un editor de línea minimalista y rápido escrito en **Rust** para **Git Bash** (Windows) que muestra **sugerencias fantasma en gris** basadas únicamente en tu historial (`~/.bash_history`).

Se inicia automáticamente al abrir Git Bash, sin necesidad de atajos de teclado. Utiliza `exec` para reemplazar el proceso de Bash y evitar procesos adicionales innecesarios.

## Requisitos

- **Git Bash** (Windows).
- **Rust y Cargo** instalados (`rustup`).

## Instalación

Clona el repositorio y ejecuta el script de instalación:

```bash
git clone https://github.com/ivanrojasdev/ghost-hist.git
cd ghost-hist
./install.sh
```

Luego, **cierra y vuelve a abrir Git Bash** para que `ghost-hist` se inicie automáticamente.

### ¿Qué hace `install.sh`?

1. Compila `ghost-hist` en modo `--release`.
2. Instala el ejecutable en `~/.local/bin/ghost-hist.exe`.
3. Configura el `PATH` para que Git Bash encuentre el ejecutable.
4. Agrega la configuración de inicio automático directamente en `~/.bashrc`.
5. Reemplaza cualquier bloque de configuración anterior de `ghost-hist` para evitar duplicados.
6. Si es necesario, configura `.bash_profile` para que Git Bash cargue `.bashrc`.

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

Si haces cambios o descargas una nueva versión del repositorio:

```bash
git pull
./install.sh
```

El instalador compila la nueva versión y reemplaza el ejecutable anterior. También actualiza el bloque de configuración en `~/.bashrc`, sin generar entradas duplicadas.

## Desinstalar

1. Elimina el bloque comprendido entre `# >>> ghost-hist >>>` y `# <<< ghost-hist <<<` de tu archivo `~/.bashrc`.
2. Elimina el ejecutable:

   ```bash
   rm -f ~/.local/bin/ghost-hist.exe
   ```

3. Abre una nueva sesión de Git Bash.

**Nota:** La desinstalación no elimina tu historial (`~/.bash_history`) ni modifica tus demás configuraciones de Bash.