use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{self, ClearType},
};
use std::{
    collections::{HashSet, VecDeque},
    env,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::{self, Command},
    time::Duration,
};

/// ¿Estamos dentro de la terminal de VS Code?
fn in_vscode() -> bool {
    env::var("TERM_PROGRAM").is_ok_and(|t| t == "vscode")
}

/// Aviso para la integración de shell de VS Code (OSC 633).
/// Fuera de VS Code no se envía nada.
fn vscode(mark: &str) -> String {
    if in_vscode() {
        format!("\x1b]633;{mark}\x07")
    } else {
        String::new()
    }
}

/// Protege los caracteres que cortarían el aviso.
fn vscode_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\x3b"),
            c if c < ' ' => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn history_path() -> PathBuf {
    let home = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".bash_history")
}

fn load_history() -> Vec<String> {
    let Ok(file) = File::open(history_path()) else {
        return Vec::new();
    };

    let lines: Vec<String> = BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();

    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for line in lines.into_iter().rev() {
        if seen.insert(line.clone()) {
            unique.push(line);
        }
    }
    unique
}

fn append_history(history: &mut Vec<String>, cmd: &str) {
    history.retain(|entry| entry != cmd);
    history.insert(0, cmd.to_string());

    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(history_path())
    {
        let _ = writeln!(file, "{cmd}");
    }
}

/// Comandos cuyos argumentos son archivos o carpetas: solo se sugiere lo que existe.
const PATH_COMMANDS: &[&str] = &[
    "cd", "ls", "cat", "less", "head", "tail", "rm", "rmdir", "cp", "mv", "code", "vim", "nvim",
    "nano", "source", ".", "start", "explorer", "python", "python3", "node", "bash", "sh", "stat",
    "wc",
];

/// Caracteres que bash necesita con "\" delante cuando no hay comillas.
const SPECIAL: &str = " ()&;'\"$`|<>*?[]{}!#";

fn home_dir() -> String {
    env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string())
}

fn expand_tilde(path: &str) -> String {
    if path == "~" {
        home_dir()
    } else if let Some(rest) = path.strip_prefix("~/") {
        PathBuf::from(home_dir())
            .join(rest)
            .to_string_lossy()
            .into_owned()
    } else {
        path.to_string()
    }
}

/// La última palabra de la línea, ya sin comillas ni escapes.
#[derive(Default)]
struct Word {
    start: usize,            // dónde empieza en la línea
    text: String,            // texto real
    quote: Option<char>,     // comilla que sigue abierta
    sep_raw: Option<usize>,  // posición en la línea después del último "/" o "\"
    sep_text: usize,         // lo mismo, pero dentro de `text`
    sep_quote: Option<char>, // comilla abierta en ese separador
    command: String,         // comando al que pertenece (vacío si la palabra es el comando)
}

fn parse_line(input: &str) -> Word {
    let mut w = Word::default();
    let mut active = false;
    let mut chars = input.char_indices().peekable();

    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|&(_, n)| n);

        if let Some(q) = w.quote {
            if c == q {
                w.quote = None;
                continue;
            }
            if q == '"' && c == '\\' {
                if let Some(n) = next.filter(|n| "\"\\$`".contains(*n)) {
                    w.text.push(n);
                    chars.next();
                    continue;
                }
            }
        } else if c == ' ' || "|;&<>".contains(c) {
            if active && w.command.is_empty() {
                w.command = w.text.clone();
            }
            if "|;&".contains(c) {
                w.command.clear();
            }
            active = false;
            w.start = i + 1;
            w.text.clear();
            w.sep_raw = None;
            w.sep_text = 0;
            w.sep_quote = None;
            continue;
        } else if c == '"' || c == '\'' {
            w.quote = Some(c);
            active = true;
            continue;
        } else if c == '\\' {
            if let Some(n) = next.filter(|n| SPECIAL.contains(*n)) {
                w.text.push(n);
                chars.next();
                active = true;
                continue;
            }
        }

        active = true;
        w.text.push(c);
        if c == '/' || c == '\\' {
            w.sep_raw = Some(i + 1);
            w.sep_text = w.text.len();
            w.sep_quote = w.quote;
        }
    }
    w
}

/// Quita comillas y escapes sin separar en palabras: "Mi\ Carpeta" -> "Mi Carpeta".
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '\\' && chars.peek().is_some_and(|n| SPECIAL.contains(*n)) => {
                out.extend(chars.next());
            }
            _ => out.push(c),
        }
    }
    out
}

/// Prepara un nombre para escribirlo en la línea.
fn escape(name: &str, quote: Option<char>) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let needs = match quote {
            None => SPECIAL.contains(c),
            Some('"') => "\"$`".contains(c),
            _ => false,
        };
        if needs {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Completa la última palabra con un archivo o carpeta que exista en el disco.
fn complete_path(input: &str, w: &Word) -> Option<String> {
    let prefix = &w.text[w.sep_text..];
    if prefix.is_empty() || (w.quote.is_none() && input.ends_with(['"', '\''])) {
        return None;
    }

    let dir_text = &w.text[..w.sep_text];
    let dir = if dir_text.is_empty() {
        PathBuf::from(".")
    } else {
        normalize_bash_path(&expand_tilde(dir_text))
    };

    // En Windows no importan las mayúsculas
    let fold = |s: &str| {
        if cfg!(windows) {
            s.to_lowercase()
        } else {
            s.to_string()
        }
    };
    let wanted = fold(prefix);
    let only_dirs = matches!(w.command.as_str(), "cd" | "rmdir");

    let mut found: Vec<(String, bool)> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| {
            let is_dir = e.path().is_dir();
            (e.file_name().to_string_lossy().into_owned(), is_dir)
        })
        .filter(|(name, is_dir)| fold(name).starts_with(&wanted) && (*is_dir || !only_dirs))
        .collect();

    // Primero coincidencia exacta de mayúsculas, luego el nombre más corto
    found.sort_by_key(|(name, _)| (!name.starts_with(prefix), name.len(), name.clone()));
    let (name, is_dir) = found.into_iter().next()?;

    let mut keep = w.sep_raw.unwrap_or(w.start);
    let mut quote = w.sep_quote;
    let mut opening = None;
    let first = input[keep..].chars().next();
    if quote.is_some() && first == quote {
        keep += 1; // esa comilla cierra la parte anterior
        quote = None;
    } else if quote.is_none() {
        opening = first.filter(|c| *c == '"' || *c == '\'');
        quote = opening;
    }

    let mut full = input[..keep].to_string();
    full.extend(opening);
    full.push_str(&escape(&name, quote));
    if is_dir {
        full.push('/');
    }
    full.extend(quote);

    (full.len() > input.len()).then_some(full)
}

/// Busca en el historial, saltando los "cd" a carpetas que no existen aquí.
fn history_suggestion(history: &[String], input: &str) -> Option<String> {
    history
        .iter()
        .find(|entry| {
            entry.starts_with(input)
                && entry.len() > input.len()
                && entry.strip_prefix("cd ").map_or(true, |arg| {
                    cd_path(&expand_tilde(&unescape(arg.trim()))).is_dir()
                })
        })
        .cloned()
}

fn find_suggestion(history: &[String], input: &str) -> Option<String> {
    if input.is_empty() {
        return None;
    }
    let w = parse_line(input);
    let is_command = w.command.is_empty();

    if is_command && w.sep_raw.is_some() {
        complete_path(input, &w)
    } else if !is_command && !w.text.starts_with('-') && PATH_COMMANDS.contains(&w.command.as_str())
    {
        complete_path(input, &w)
    } else {
        history_suggestion(history, input).or_else(|| complete_path(input, &w))
    }
}

fn git_branch() -> Option<String> {
    let output = Command::new("git")
        .args(["branch", "--show-current"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if branch.is_empty() {
        None
    } else {
        Some(branch)
    }
}

fn normalize_bash_path(arg: &str) -> PathBuf {
    let bytes = arg.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b'/' && bytes[1].is_ascii_alphabetic() {
        let drive = (bytes[1] as char).to_ascii_uppercase();
        let rest = arg[2..].replace('/', "\\");
        return PathBuf::from(format!("{drive}:{rest}"));
    }
    PathBuf::from(arg)
}

fn active_venv(venv_dir: Option<&Path>) -> Option<String> {
    if let Some(dir) = venv_dir {
        if let Some(name) = dir.file_name() {
            return Some(name.to_string_lossy().into_owned());
        }
    }

    if let Ok(venv) = env::var("VIRTUAL_ENV") {
        let trimmed = venv.trim();
        if !trimmed.is_empty() {
            if let Some(name) = Path::new(trimmed).file_name() {
                return Some(name.to_string_lossy().into_owned());
            }
        }
    }

    None
}

/// Nombre de la carpeta que muestra el prompt: solo la última.
/// La carpeta personal se muestra como "~" y la raíz de una unidad como "C:\".
fn folder_label(path: &str, home: &str) -> String {
    let path = path.replace('/', "\\");
    let path = path.trim_end_matches('\\');
    let home = home.replace('/', "\\");
    if !home.is_empty() && path.eq_ignore_ascii_case(home.trim_end_matches('\\')) {
        return "~".to_string();
    }

    match path.rsplit('\\').next() {
        Some(name) if name.len() == 2 && name.ends_with(':') => {
            format!("{}\\", name.to_ascii_uppercase())
        }
        Some(name) if !name.is_empty() => name.to_string(),
        _ => "\\".to_string(),
    }
}

fn current_prompt(venv_dir: Option<&Path>) -> String {
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .unwrap_or_default();

    let cwd = env::current_dir()
        .ok()
        .map(|p| folder_label(&p.to_string_lossy(), &home))
        .unwrap_or_else(|| "~".to_string());

    let branch = match git_branch() {
        Some(b) => format!(" \x1b[34m(\x1b[31m{b}\x1b[34m)\x1b[0m"),
        None => String::new(),
    };

    let venv = match active_venv(venv_dir) {
        Some(v) => format!(
            "\x1b[38;2;229;216;155m(\x1b[38;2;200;205;213m{v}\x1b[38;2;229;216;155m)\x1b[0m "
        ),
        None => String::new(),
    };

    format!("{venv}\x1b[38;2;255;170;210m❯\x1b[0m \x1b[36m{cwd}\x1b[0m{branch} ")
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or(s.len())
}

/// Longitud visible de un texto, sin contar los códigos de color ANSI.
fn visible_len(s: &str) -> usize {
    let mut len = 0;
    let mut in_escape = false;
    for c in s.chars() {
        if in_escape {
            in_escape = c != 'm';
        } else if c == '\x1b' {
            in_escape = true;
        } else {
            len += 1;
        }
    }
    len
}

/// Columnas que ocupa un carácter escrito: los de control se ven como "^X" (2).
fn cells(c: char) -> usize {
    if c.is_ascii_control() { 2 } else { 1 }
}

/// Convierte los caracteres de control en "^X". Con `color`, los pinta de amarillo.
fn show_controls(text: &str, color: bool) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_control() {
            let letter = (c as u8 ^ 0x40) as char;
            if color {
                out.push_str(&format!("\x1b[33m^{letter}\x1b[0m"));
            } else {
                out.push('^');
                out.push(letter);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Dibuja la línea, aunque ocupe varias filas.
/// `cursor_offset` es la posición (contando el prompt) donde quedó el cursor la vez anterior.
/// Con ella se calcula la fila según el ancho actual, aunque la ventana haya cambiado.
fn render(
    stdout: &mut io::Stdout,
    prompt: &str,
    input: &str,
    cursor_pos: usize,
    suggestion: Option<&str>,
    cursor_offset: &mut usize,
) -> io::Result<()> {
    let width = terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(80)
        .max(1);
    let ghost = suggestion
        .and_then(|full| full.get(input.len()..))
        .unwrap_or("");

    // Solo en el primer dibujo se marca dónde empieza y termina el prompt
    let first_draw = *cursor_offset == 0;
    let prompt_start = if first_draw {
        vscode("A")
    } else {
        String::new()
    };
    let prompt_end = if first_draw {
        vscode("B")
    } else {
        String::new()
    };

    // Vuelve a la primera fila de la línea y borra todo lo que hay debajo
    execute!(stdout, cursor::Hide)?;
    let previous_row = *cursor_offset / width;
    if previous_row > 0 {
        execute!(stdout, cursor::MoveUp(previous_row as u16))?;
    }
    execute!(
        stdout,
        cursor::MoveToColumn(0),
        terminal::Clear(ClearType::FromCursorDown),
        Print(prompt_start),
        Print(prompt),
        Print(prompt_end),
        Print(show_controls(input, true)),
        SetForegroundColor(Color::DarkGrey),
        Print(show_controls(ghost, false)),
        ResetColor,
    )?;

    let prompt_len = visible_len(prompt);
    let total = prompt_len + input.chars().chain(ghost.chars()).map(cells).sum::<usize>();
    // Si el texto llena justo la fila, forzamos el salto para que las cuentas cuadren
    if total % width == 0 {
        execute!(stdout, Print("\r\n"))?;
    }

    let end_row = total / width;
    let target = prompt_len + input.chars().take(cursor_pos).map(cells).sum::<usize>();
    let row = target / width;

    if end_row > row {
        execute!(stdout, cursor::MoveUp((end_row - row) as u16))?;
    }
    execute!(
        stdout,
        cursor::MoveToColumn((target % width) as u16),
        cursor::Show
    )?;
    *cursor_offset = target;
    stdout.flush()
}

/// Mueve el cursor sin borrar ni volver a dibujar la línea.
fn move_cursor_only(
    stdout: &mut io::Stdout,
    prompt: &str,
    input: &str,
    cursor_pos: usize,
    cursor_offset: &mut usize,
    width: usize,
) -> io::Result<()> {
    let target = visible_len(prompt)
        + input.chars().take(cursor_pos).map(cells).sum::<usize>();

    let previous_row = *cursor_offset / width;
    let target_row = target / width;

    if target_row < previous_row {
        execute!(stdout, cursor::MoveUp((previous_row - target_row) as u16))?;
    } else if target_row > previous_row {
        execute!(stdout, cursor::MoveDown((target_row - previous_row) as u16))?;
    }

    execute!(
        stdout,
        cursor::MoveToColumn((target % width) as u16),
        cursor::Show
    )?;

    *cursor_offset = target;
    stdout.flush()
}

/// Lo que se hace al terminar de escribir una línea.
enum Action {
    Run(String), // Enter: ejecutar
    Cancel,      // Ctrl+C: mostrar ^C y descartar
}

/// Procesa un único evento de teclado/paste. Devuelve una acción con Enter o Ctrl+C.
fn process_event(
    ev: Event,
    history: &[String],
    input: &mut String,
    cursor_pos: &mut usize,
    hist_idx: &mut Option<usize>,
    cleared: &mut bool,
) -> io::Result<Option<Action>> {
    match ev {
        Event::Paste(text) => {
            let cleaned = text.replace("\r\n", "\n").replace('\r', "\n");
            let has_newline = cleaned.contains('\n');
            let first_line = cleaned.lines().next().unwrap_or("");
            for c in first_line.chars() {
                let byte_idx = char_to_byte_idx(input, *cursor_pos);
                input.insert(byte_idx, c);
                *cursor_pos += 1;
            }
            *hist_idx = None;
            if has_newline {
                return Ok(Some(Action::Run(input.clone())));
            }
        }
        Event::Key(mut key) => {
            if key.kind != KeyEventKind::Press {
                return Ok(None);
            }

            // AltGr llega como Ctrl+Alt (sirve para @, [, ], etc.): no cuenta como Ctrl
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT);

            // Ctrl+J (salto de línea, también al pegar) siempre es Enter.
            // Ctrl+M solo en VS Code o con su botón Run.
            let ctrl_enter = ctrl
                && (key.code == KeyCode::Char('j')
                    || (key.code == KeyCode::Char('m') && (in_vscode() || is_python_run(input))));

            let is_enter =
                matches!(key.code, KeyCode::Enter | KeyCode::Char('\n' | '\r')) || ctrl_enter;

            if is_enter {
                return Ok(Some(Action::Run(input.clone())));
            }

            if ctrl {
                if let KeyCode::Char(c) = key.code {
                    if c.eq_ignore_ascii_case(&'c') {
                        return Ok(Some(Action::Cancel));
                    }
                    // Ctrl+L: como printf '\033c' y además \033[3J, que borra el historial de desplazamiento
                    if c.eq_ignore_ascii_case(&'l') {
                        let mut out = io::stdout();
                        out.write_all(b"\x1bc\x1b[3J")?;
                        out.flush()?;
                        *cleared = true;
                        return Ok(None);
                    }
                    // Ctrl+A = 1, Ctrl+B = 2 ... Ctrl+Z = 26
                    if c.is_ascii_alphabetic() {
                        let code = c.to_ascii_lowercase() as u8 - b'a' + 1;
                        key.code = KeyCode::Char(code as char);
                    }
                }
            }

            let input_len = input.chars().count();

            match key.code {
                KeyCode::Left => {
                    if *cursor_pos > 0 {
                        *cursor_pos -= 1;
                    }
                }
                KeyCode::Right => {
                    if *cursor_pos < input_len {
                        *cursor_pos += 1;
                    } else if let Some(full) = find_suggestion(history, input) {
                        *input = full;
                        *cursor_pos = input.chars().count();
                        *hist_idx = None;
                    }
                }
                KeyCode::Tab => {
                    if let Some(full) = find_suggestion(history, input) {
                        *input = full;
                        *cursor_pos = input.chars().count();
                        *hist_idx = None;
                    }
                }
                KeyCode::Home => {
                    *cursor_pos = 0;
                }
                KeyCode::End => {
                    *cursor_pos = input_len;
                }
                KeyCode::Backspace => {
                    if *cursor_pos > 0 {
                        let start = char_to_byte_idx(input, *cursor_pos - 1);
                        let end = char_to_byte_idx(input, *cursor_pos);
                        input.replace_range(start..end, "");
                        *cursor_pos -= 1;
                        *hist_idx = None;
                    }
                }
                KeyCode::Delete => {
                    if *cursor_pos < input_len {
                        let start = char_to_byte_idx(input, *cursor_pos);
                        let end = char_to_byte_idx(input, *cursor_pos + 1);
                        input.replace_range(start..end, "");
                        *hist_idx = None;
                    }
                }
                KeyCode::Up => {
                    if !history.is_empty() {
                        let next = match *hist_idx {
                            None => 0,
                            Some(i) if i + 1 < history.len() => i + 1,
                            Some(i) => i,
                        };
                        *hist_idx = Some(next);
                        *input = history[next].clone();
                        *cursor_pos = input.chars().count();
                    }
                }
                KeyCode::Down => {
                    if let Some(i) = *hist_idx {
                        if i == 0 {
                            *hist_idx = None;
                            input.clear();
                        } else {
                            *hist_idx = Some(i - 1);
                            *input = history[i - 1].clone();
                        }
                        *cursor_pos = input.chars().count();
                    }
                }
                KeyCode::Char(c) => {
                    let byte_idx = char_to_byte_idx(input, *cursor_pos);
                    input.insert(byte_idx, c);
                    *cursor_pos += 1;
                    *hist_idx = None;
                }
                _ => {}
            }
        }
        _ => {}
    }

    Ok(None)
}

/// Cuenta las teclas de texto que llegan sin ningún "Release".
/// Así se reconoce el texto que VS Code envió antes de que ghost-hist empezara a leer.
fn count_press_only(ev: &Event, count: &mut usize) {
    if let Event::Key(key) = ev {
        match key.kind {
            KeyEventKind::Release => *count = 0,
            KeyEventKind::Press if matches!(key.code, KeyCode::Char(_)) => *count += 1,
            _ => {}
        }
    }
}

/// ¿La línea parece el comando del botón Run de Python?
fn is_python_run(input: &str) -> bool {
    let line = input.trim_end_matches(['"', '\'', ' ']);
    input.contains("python") && line.ends_with(".py")
}

/// ¿La línea parece la activación automática del entorno virtual?
fn is_venv_activate(input: &str) -> bool {
    let line = input.trim().trim_end_matches(['"', '\'']);
    (line.starts_with("source ") || line.starts_with(". "))
        && (line.ends_with("/activate") || line.ends_with("\\activate"))
}

/// Lee una línea. Con Ctrl+C devuelve un texto vacío.
/// `pending` guarda lo que quedó por leer de un texto pegado con varias líneas.
fn read_line(
    history: &[String],
    prompt: &str,
    pending: &mut VecDeque<Event>,
    pasting: &mut bool,
) -> io::Result<String> {
    let mut input = String::new();
    let mut cursor_pos: usize = 0;
    let mut hist_idx: Option<usize> = None;
    let mut press_only: usize = 0;
    let mut stdout = io::stdout();

    terminal::enable_raw_mode()?;

    let mut cursor_offset: usize = 0;
    let mut drawn = (String::new(), 0); // último texto y posición dibujados
    let mut drawn_suggestion: Option<String> = None;
    let mut drawn_width = terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(80)
        .max(1);
    let mut cleared = false; // se presionó Ctrl+L

    let result = (|| -> io::Result<String> {
        render(
            &mut stdout,
            prompt,
            &input,
            cursor_pos,
            None,
            &mut cursor_offset,
        )?;
        drawn = (input.clone(), cursor_pos);

        let action = 'leer: loop {
            // Espera el primer evento
            let first = match pending.pop_front() {
                Some(ev) => ev,
                None => event::read()?,
            };
            count_press_only(&first, &mut press_only);
            if let Some(action) = process_event(
                first,
                history,
                &mut input,
                &mut cursor_pos,
                &mut hist_idx,
                &mut cleared,
            )? {
                break 'leer action;
            }

            // Drena todos los eventos que hayan llegado en ráfaga (ej. VS Code "Run" o Ctrl+V)
            // antes de volver a renderizar la línea.
            loop {
                let next = match pending.pop_front() {
                    Some(ev) => ev,
                    None if event::poll(Duration::ZERO)? => event::read()?,
                    None => break,
                };
                count_press_only(&next, &mut press_only);
                if let Some(action) = process_event(
                    next,
                    history,
                    &mut input,
                    &mut cursor_pos,
                    &mut hist_idx,
                    &mut cleared,
                )? {
                    break 'leer action;
                }
            }

            // En ese caso el Enter se pierde: si no llega nada más, lo ejecutamos
            // (pasa con el botón Run y al activar el entorno virtual al abrir la terminal)
            if press_only >= 5
                && (is_python_run(&input) || is_venv_activate(&input))
                && !event::poll(Duration::from_millis(300))?
            {
                break 'leer Action::Run(input.clone());
            }

            // Última línea de un pegado de varias líneas: no trae Enter, se ejecuta sola
            if *pasting
                && !input.is_empty()
                && pending.is_empty()
                && !event::poll(Duration::from_millis(300))?
            {
                break 'leer Action::Run(input.clone());
            }

            // Tras limpiar la pantalla hay que dibujar de nuevo el prompt y la línea.
            if cleared {
                cleared = false;
                cursor_offset = 0;
                drawn.1 = usize::MAX;
                drawn_suggestion = None;
                drawn_width = 0;
            }

            let suggestion = if cursor_pos == input.chars().count() {
                find_suggestion(history, &input)
            } else {
                None
            };

            let width = terminal::size()
                .map(|(w, _)| w as usize)
                .unwrap_or(80)
                .max(1);

            // Si solo se movió el cursor y no cambió la sugerencia ni el ancho,
            // desplazamos el cursor directamente sin limpiar la terminal.
            if input == drawn.0
                && suggestion == drawn_suggestion
                && width == drawn_width
            {
                if cursor_pos != drawn.1 {
                    move_cursor_only(
                        &mut stdout,
                        prompt,
                        &input,
                        cursor_pos,
                        &mut cursor_offset,
                        width,
                    )?;
                    drawn.1 = cursor_pos;
                }
                continue;
            }

            // El contenido, la sugerencia o el ancho cambiaron: redibujar.
            drawn = (input.clone(), cursor_pos);
            drawn_suggestion = suggestion.clone();
            drawn_width = width;

            render(
                &mut stdout,
                prompt,
                &input,
                cursor_pos,
                suggestion.as_deref(),
                &mut cursor_offset,
            )?;
        };

        // Recoge el resto de lo pegado ANTES de ejecutar: si se queda en la consola
        // mientras corre un programa, se pueden perder los saltos de línea
        if matches!(action, Action::Run(_)) {
            while event::poll(Duration::from_millis(30))? {
                pending.push_back(event::read()?);
            }
        } else {
            pending.clear();
        }
        // Si después del Enter queda más texto, se está pegando varias líneas
        *pasting = pending.iter().any(|ev| {
            matches!(ev, Event::Key(k)
                if k.kind == KeyEventKind::Press && matches!(k.code, KeyCode::Char(_)))
        });

        // Redibuja sin sugerencia, con el cursor al final, antes de ejecutar
        let end = input.chars().count();
        render(&mut stdout, prompt, &input, end, None, &mut cursor_offset)?;

        let cmd = match action {
            Action::Run(cmd) => cmd,
            Action::Cancel => {
                execute!(
                    stdout,
                    SetForegroundColor(Color::Red),
                    Print("^C"),
                    ResetColor
                )?;
                String::new()
            }
        };
        execute!(stdout, Print("\r\n"))?;
        Ok(cmd)
    })();

    let _ = execute!(stdout, cursor::Show);
    terminal::disable_raw_mode()?;
    result
}

/// Convierte "D:", "/d" y "/d/carpeta" en rutas que Windows entiende.
fn cd_path(target: &str) -> PathBuf {
    let bytes = target.as_bytes();
    if cfg!(windows) {
        if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return PathBuf::from(format!("{target}\\"));
        }
        if bytes.len() == 2 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() {
            let drive = (bytes[1] as char).to_ascii_uppercase();
            return PathBuf::from(format!("{drive}:\\"));
        }
        return normalize_bash_path(target);
    }
    PathBuf::from(target)
}

/// Devuelve el código de salida: 0 si se pudo cambiar de carpeta.
fn handle_cd(arg: &str) -> i32 {
    let target = if arg.is_empty() {
        home_dir()
    } else {
        expand_tilde(&unescape(arg))
    };

    match env::set_current_dir(cd_path(&target)) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("cd: {target}: {err}");
            1
        }
    }
}

fn resolve_venv_from_activate(arg: &str) -> Option<(PathBuf, PathBuf)> {
    let script_path = normalize_bash_path(&expand_tilde(&unescape(arg)));
    let full_script = if script_path.is_absolute() {
        script_path
    } else {
        env::current_dir().ok()?.join(script_path)
    };

    let bin_dir = full_script.parent()?;
    let venv_dir = bin_dir.parent()?;
    if venv_dir.exists() {
        Some((venv_dir.to_path_buf(), bin_dir.to_path_buf()))
    } else {
        None
    }
}

/// Desactiva el entorno virtual, también si ya venía activado desde VS Code.
fn deactivate_venv(venv_state: &mut Option<(PathBuf, PathBuf)>) {
    let inherited = env::var_os("VIRTUAL_ENV").map(PathBuf::from);
    let venvs: Vec<PathBuf> = venv_state
        .take()
        .map(|(venv_dir, _)| venv_dir)
        .into_iter()
        .chain(inherited)
        .collect();

    // Forma común para comparar rutas: "/d/x", "d:/x" y "D:\x" son la misma
    let key = |p: &Path| {
        normalize_bash_path(&p.to_string_lossy())
            .to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_lowercase()
    };
    let bins: Vec<String> = venvs
        .iter()
        .flat_map(|v| [key(&v.join("Scripts")), key(&v.join("bin"))])
        .collect();

    let new_path = env::var_os("PATH").and_then(|path| {
        env::join_paths(env::split_paths(&path).filter(|p| !bins.contains(&key(p)))).ok()
    });

    // Seguro: ghost-hist no usa otros hilos
    unsafe {
        env::remove_var("VIRTUAL_ENV");
        env::remove_var("VIRTUAL_ENV_PROMPT");
        if let Some(path) = new_path {
            env::set_var("PATH", path);
        }
    }
}

/// Ejecuta el comando en bash y devuelve su código de salida.
fn run_bash(cmd: &str, venv_state: &Option<(PathBuf, PathBuf)>) -> i32 {
    let mut command = Command::new("bash");

    // Desactiva la campana visual únicamente en Vim, después de cargar su vimrc.
    // La función conserva los argumentos y no afecta a Neovim ni a otros programas.
    let script = format!(
        "function vim() {{ command vim -c 'set noerrorbells novisualbell t_vb=' \"$@\"; }}\n{cmd}"
    );
    command.args(["-c", &script]);

    if let Some((venv_dir, bin_dir)) = venv_state {
        command.env("VIRTUAL_ENV", venv_dir);
        if let Some(current_path) = env::var_os("PATH") {
            let mut paths = vec![bin_dir.clone()];
            paths.extend(env::split_paths(&current_path));
            if let Ok(new_path) = env::join_paths(paths) {
                command.env("PATH", new_path);
            }
        }
    }

    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) => {
            eprintln!("ghost-hist: {err}");
            1
        }
    }
}

/// Evita que Ctrl+C cierre ghost-hist mientras se ejecuta un programa.
/// El programa sí recibe la señal y se detiene normalmente.
#[cfg(windows)]
fn keep_alive_on_ctrl_c() {
    type Handler = unsafe extern "system" fn(u32) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }

    // 0 = Ctrl+C, 1 = Ctrl+Break. Lo demás (ej. cerrar la ventana) sigue igual.
    unsafe extern "system" fn handler(event: u32) -> i32 {
        i32::from(event <= 1)
    }

    unsafe {
        SetConsoleCtrlHandler(Some(handler), 1);
    }
}

#[cfg(not(windows))]
fn keep_alive_on_ctrl_c() {}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if !args.is_empty() {
        let status = Command::new("bash").args(&args).status()?;
        process::exit(status.code().unwrap_or(1));
    }

    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        let mut script = String::new();
        io::stdin().read_to_string(&mut script)?;
        let status = Command::new("bash").args(["-c", &script]).status()?;
        process::exit(status.code().unwrap_or(1));
    }

    keep_alive_on_ctrl_c();

    let mut history = load_history();
    let mut venv_state: Option<(PathBuf, PathBuf)> = None;

    if cfg!(windows) {
        print!("{}", vscode("P;IsWindows=True"));
    }

    let mut pending = VecDeque::new();
    let mut pasting = false;

    loop {
        // Le dice a VS Code en qué carpeta estamos
        if let Ok(dir) = env::current_dir() {
            let dir = vscode_escape(&dir.to_string_lossy());
            print!("{}", vscode(&format!("P;Cwd={dir}")));
        }

        let current_venv = venv_state.as_ref().map(|(v, _)| v.as_path());
        let prompt = current_prompt(current_venv);
        let cmd = read_line(&history, &prompt, &mut pending, &mut pasting)?;

        // No se usa trim(): borraría Ctrl+K y Ctrl+L, que cuentan como espacios
        let trimmed = cmd.trim_matches([' ', '\t', '\r', '\n']);
        if trimmed.is_empty() {
            print!("{}", vscode("D"));
            continue;
        }
        if trimmed == "exit" {
            process::exit(0);
        }

        // Las líneas con caracteres de control no se guardan en el historial
        if !trimmed.chars().any(|c| c.is_ascii_control() && c != '\t') {
            append_history(&mut history, trimmed);
        }

        // Comando que se va a ejecutar
        let line = vscode(&format!("E;{}", vscode_escape(trimmed)));
        print!("{line}{}", vscode("C"));
        io::stdout().flush()?;

        let code = if trimmed == "cd" {
            handle_cd("")
        } else if let Some(arg) = trimmed.strip_prefix("cd ") {
            handle_cd(arg.trim())
        } else if trimmed == "deactivate" {
            deactivate_venv(&mut venv_state);
            0
        } else if let Some(arg) = trimmed
            .strip_prefix("source ")
            .or_else(|| trimmed.strip_prefix(". "))
            .map(str::trim)
        {
            let script = unescape(arg); // la ruta puede venir entre comillas
            if script.ends_with("/activate") || script.ends_with("\\activate") {
                match resolve_venv_from_activate(arg) {
                    Some(state) => {
                        venv_state = Some(state);
                        0
                    }
                    None => {
                        eprintln!("activate: no se encontró el entorno virtual en {arg}");
                        1
                    }
                }
            } else {
                run_bash(trimmed, &venv_state)
            }
        } else {
            run_bash(trimmed, &venv_state)
        };

        // Si se interrumpe con Ctrl+C, no se ejecuta el resto de lo pegado
        if code == 130 || code == 0xC000013A_u32 as i32 {
            pending.clear();
            pasting = false;
        }

        // Resultado: VS Code pinta el círculo según este código
        print!("{}", vscode(&format!("D;{code}")));
    }
}
