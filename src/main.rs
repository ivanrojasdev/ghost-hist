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
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{self, Command},
};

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

fn find_suggestion<'a>(history: &'a [String], input: &str) -> Option<&'a str> {
    if input.is_empty() {
        return None;
    }
    history
        .iter()
        .find(|entry| entry.starts_with(input) && entry.len() > input.len())
        .map(|s| s.as_str())
}

fn format_unix_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    if let Ok(home) = env::var("USERPROFILE") {
        let home_norm = home.replace('\\', "/");
        if s.eq_ignore_ascii_case(&home_norm) {
            return "~".to_string();
        }
        if let Some(rest) = s.strip_prefix(&home_norm) {
            return format!("~{rest}");
        }
    }
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        return format!("/{drive}{}", &s[2..]);
    }
    s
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

fn current_prompt() -> String {
    let user = env::var("USERNAME")
        .or_else(|_| env::var("USER"))
        .unwrap_or_else(|_| "user".to_string());
    let host = env::var("COMPUTERNAME")
        .or_else(|_| env::var("HOSTNAME"))
        .unwrap_or_else(|_| "pc".to_string())
        .to_lowercase();
    let msystem = env::var("MSYSTEM").unwrap_or_else(|_| "MINGW64".to_string());

    let cwd = env::current_dir()
        .map(|p| format_unix_path(&p))
        .unwrap_or_else(|_| "~".to_string());

    let branch = match git_branch() {
        Some(b) => format!(" \x1b[36m({b})\x1b[0m"),
        None => String::new(),
    };

    format!("\x1b[32m{user}@{host}\x1b[0m \x1b[35m{msystem}\x1b[0m \x1b[33m{cwd}\x1b[0m{branch}")
}

fn render(
    stdout: &mut io::Stdout,
    prompt: &str,
    input: &str,
    suggestion: Option<&str>,
) -> io::Result<()> {
    execute!(
        stdout,
        cursor::MoveToColumn(0),
        terminal::Clear(ClearType::CurrentLine),
        Print(prompt),
        Print(input),
    )?;

    if let Some(full) = suggestion {
        let ghost = &full[input.len()..];
        execute!(
            stdout,
            SetForegroundColor(Color::DarkGrey),
            Print(ghost),
            ResetColor,
            cursor::MoveLeft(ghost.chars().count() as u16),
        )?;
    }

    stdout.flush()
}

fn read_line(history: &[String], prompt_header: &str) -> io::Result<String> {
    let mut input = String::new();
    let mut hist_idx: Option<usize> = None;
    let mut stdout = io::stdout();

    println!("{prompt_header}");
    let prompt = "$ ";

    terminal::enable_raw_mode()?;

    let result = (|| -> io::Result<String> {
        render(&mut stdout, prompt, &input, None)?;

        loop {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    match key.code {
                        KeyCode::Char('c') => {
                            execute!(stdout, Print("\r\n"))?;
                            return Ok(String::new());
                        }
                        KeyCode::Char('d') => {
                            continue;
                        }
                        _ => {}
                    }
                }

                match key.code {
                    KeyCode::Enter => {
                        execute!(stdout, Print("\r\n"))?;
                        return Ok(input);
                    }
                    KeyCode::Tab | KeyCode::Right => {
                        if let Some(full) = find_suggestion(history, &input) {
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

                let suggestion = find_suggestion(history, &input);
                render(&mut stdout, prompt, &input, suggestion)?;
            }
        }
    })();

    terminal::disable_raw_mode()?;
    result
}

fn handle_cd(arg: &str) {
    let target = if arg.is_empty() || arg == "~" {
        env::var("HOME")
            .or_else(|_| env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string())
    } else if let Some(rest) = arg.strip_prefix("~/") {
        let home = env::var("HOME")
            .or_else(|_| env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
            .join(rest)
            .to_string_lossy()
            .into_owned()
    } else {
        arg.to_string()
    };

    if let Err(err) = env::set_current_dir(&target) {
        eprintln!("cd: {target}: {err}");
    }
}

fn main() -> io::Result<()> {
    let mut history = load_history();

    loop {
        let prompt = current_prompt();
        let cmd = read_line(&history, &prompt)?;

        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "exit" {
            process::exit(0);
        }

        append_history(&mut history, trimmed);

        if trimmed == "cd" {
            handle_cd("");
        } else if let Some(arg) = trimmed.strip_prefix("cd ") {
            handle_cd(arg.trim());
        } else {
            let status = Command::new("bash").args(["-c", trimmed]).status();
            if let Err(err) = status {
                eprintln!("ghost-hist: {err}");
            }
        }
    }
}
