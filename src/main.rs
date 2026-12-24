use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{self, ClearType},
};
use std::{
    collections::HashSet,
    env,
    fs::File,
    io::{self, BufRead, BufReader, Write},
    path::PathBuf,
};

fn load_history() -> Vec<String> {
    let home = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    let path = PathBuf::from(home).join(".bash_history");

    let Ok(file) = File::open(path) else {
        return Vec::new();
    };

    let lines: Vec<String> = BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();

    // Recorrer de más reciente a más antiguo y eliminar duplicados
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for line in lines.into_iter().rev() {
        if seen.insert(line.clone()) {
            unique.push(line);
        }
    }
    unique
}

fn find_suggestion<'a>(history: &'a [String], input: &str) -> Option<&'a str> {
    if input.is_empty() {
        return None;
    }
    history
        .iter()
        .find(|entry| entry.starts_with(input) && entry.len() > input.len())
        .map(|s| s.as_str())
}

fn render(
    stderr: &mut io::Stderr,
    prompt: &str,
    input: &str,
    suggestion: Option<&str>,
) -> io::Result<()> {
    execute!(
        stderr,
        cursor::MoveToColumn(0),
        terminal::Clear(ClearType::CurrentLine),
        Print(prompt),
        Print(input),
    )?;

    if let Some(full) = suggestion {
        let ghost = &full[input.len()..];
        execute!(
            stderr,
            SetForegroundColor(Color::DarkGrey),
            Print(ghost),
            ResetColor,
            cursor::MoveLeft(ghost.chars().count() as u16),
        )?;
    }

    stderr.flush()
}

fn main() -> io::Result<()> {
    let history = load_history();
    let prompt = "$ ";
    let mut input = String::new();
    let mut hist_idx: Option<usize> = None;

    // Usamos stderr para dibujar la UI y reservar stdout solo para el comando final
    let mut stderr = io::stderr();

    terminal::enable_raw_mode()?;

    let result = (|| -> io::Result<Option<String>> {
        render(&mut stderr, prompt, &input, None)?;

        loop {
            if let Event::Key(key) = event::read()? {
                // En Windows, crossterm emite Press y Release; ignoramos Release
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                // Ctrl+C o Ctrl+D -> cancelar / salir
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    match key.code {
                        KeyCode::Char('c') => {
                            execute!(stderr, Print("\r\n"))?;
                            return Ok(None);
                        }
                        KeyCode::Char('d') if input.is_empty() => {
                            execute!(stderr, Print("\r\n"))?;
                            return Ok(None);
                        }
                        _ => {}
                    }
                }

                match key.code {
                    KeyCode::Enter => {
                        execute!(stderr, Print("\r\n"))?;
                        return Ok(Some(input.clone()));
                    }
                    KeyCode::Tab | KeyCode::Right => {
                        if let Some(full) = find_suggestion(&history, &input) {
                            input = full.to_string();
                            hist_idx = None;
                        }
                    }
                    KeyCode::Backspace => {
                        input.pop();
                        hist_idx = None;
                    }
                    KeyCode::Up => {
                        if !history.is_empty() {
                            let next = match hist_idx {
                                None => 0,
                                Some(i) if i + 1 < history.len() => i + 1,
                                Some(i) => i,
                            };
                            hist_idx = Some(next);
                            input = history[next].clone();
                        }
                    }
                    KeyCode::Down => {
                        if let Some(i) = hist_idx {
                            if i == 0 {
                                hist_idx = None;
                                input.clear();
                            } else {
                                hist_idx = Some(i - 1);
                                input = history[i - 1].clone();
                            }
                        }
                    }
                    KeyCode::Char(c) => {
                        input.push(c);
                        hist_idx = None;
                    }
                    _ => {}
                }

                let suggestion = find_suggestion(&history, &input);
                render(&mut stderr, prompt, &input, suggestion)?;
            }
        }
    })();

    terminal::disable_raw_mode()?;

    if let Ok(Some(cmd)) = result {
        if !cmd.is_empty() {
            println!("{cmd}");
        }
    }

    Ok(())
}
