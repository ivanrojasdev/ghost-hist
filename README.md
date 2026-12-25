# ghost-hist

Un editor de línea minimalista y rápido escrito en **Rust** para **Git Bash** (Windows) que muestra **sugerencias fantasma en gris** a partir de tu historial (`~/.bash_history`) y de los archivos y carpetas del directorio actual.

Se inicia automáticamente al abrir Git Bash, sin atajos de teclado.

## Requisitos

- **Git Bash** (Windows)
- **Rust y Cargo** instalados (`rustup`)

## Instalación

Clona el repositorio y ejecuta el script de instalación:

```bash
git clone https://github.com/ivanrojasdev/ghost-hist.git
cd ghost-hist
./install.sh
```

Eliminar la carpeta de clonacion del proyecto:

```bash
rm -rf ~/ghost-hist
```

Luego **cierra y vuelve a abrir Git Bash** para que `ghost-hist` se inicie automáticamente.

### ¿Qué hace `install.sh`?

1. Compila `ghost-hist` en modo `--release`.
2. Copia el ejecutable a `~/.local/bin/ghost-hist.exe`.
3. Crea `~/.ghost-hist.sh` con la configuración de arranque.
4. Agrega a `~/.bashrc` una línea que carga esa configuración (reemplazando la de instalaciones anteriores).

## Uso y atajos

| Tecla / Comando     | Acción                                                                |
| :------------------ | :-------------------------------------------------------------------- |
| **`Tab`** o **`→`** | Acepta la sugerencia en gris (`→` con el cursor al final de la línea) |
| **`↑` / `↓`**       | Navega por el historial                                               |
| **`Enter`**         | Ejecuta el comando y lo guarda en `~/.bash_history`                   |
| **`Ctrl + C`**      | Descarta la línea actual o cancela el programa en ejecución           |
| **`exit`**          | Cierra la terminal                                                    |

## Actualizar

Si haces cambios o descargas una nueva versión del repositorio:

```bash
git pull
./install.sh
```

Después, cierra y vuelve a abrir Git Bash. No hace falta cerrarlo antes: el script renombra el ejecutable en uso antes de copiar el nuevo.

## Desinstalar

1. Quita el arranque automático:

   ```bash
   rm -f ~/.ghost-hist.sh
   sed -i '/# ghost-hist$/d' ~/.bashrc
   ```

2. **Cierra todas las terminales** y abre una nueva.

3. Borra el ejecutable y sus copias antiguas:

   ```bash
   rm -f ~/.local/bin/ghost-hist*.exe
   ```

Tu historial (`~/.bash_history`) se conserva.
