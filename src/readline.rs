use std::io::{self, BufRead, Read, Write};

// termios layout for macOS (x86-64 and arm64 agree on this layout)
const STDIN_FILENO: i32 = 0;
const ECHO: u64 = 0x00000008;
const ICANON: u64 = 0x00000100;
const TCSANOW: i32 = 0;
const VMIN: usize = 16;
const VTIME: usize = 17;

#[repr(C)]
struct Termios {
    c_iflag: u64,
    c_oflag: u64,
    c_cflag: u64,
    c_lflag: u64,
    c_cc: [u8; 20],
    c_ispeed: u64,
    c_ospeed: u64,
}

unsafe extern "C" {
    fn tcgetattr(fd: i32, termios: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, action: i32, termios: *const Termios) -> i32;
    fn isatty(fd: i32) -> i32;
}

struct RawGuard {
    saved: Termios,
}

impl RawGuard {
    fn enter() -> Option<Self> {
        let mut saved = Termios {
            c_iflag: 0, c_oflag: 0, c_cflag: 0, c_lflag: 0,
            c_cc: [0; 20], c_ispeed: 0, c_ospeed: 0,
        };
        unsafe {
            if tcgetattr(STDIN_FILENO, &mut saved) != 0 {
                return None;
            }
            let mut raw = Termios {
                c_iflag: saved.c_iflag,
                c_oflag: saved.c_oflag,
                c_cflag: saved.c_cflag,
                c_lflag: saved.c_lflag,
                c_cc: saved.c_cc,
                c_ispeed: saved.c_ispeed,
                c_ospeed: saved.c_ospeed,
            };
            raw.c_lflag &= !(ECHO | ICANON);
            raw.c_cc[VMIN] = 1;
            raw.c_cc[VTIME] = 0;
            tcsetattr(STDIN_FILENO, TCSANOW, &raw);
        }
        Some(RawGuard { saved })
    }
}

impl Drop for RawGuard {
    fn drop(&mut self) {
        unsafe { tcsetattr(STDIN_FILENO, TCSANOW, &self.saved); }
    }
}

// Returns completions for the last word in `line`.
fn complete(line: &str) -> Vec<String> {
    let partial = line.split_whitespace().last().unwrap_or("");
    if partial.is_empty() {
        return vec![];
    }

    let (dir, file_prefix) = if let Some(slash) = partial.rfind('/') {
        (&partial[..=slash], &partial[slash + 1..])
    } else {
        (".", partial)
    };

    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };

    let mut matches: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with(file_prefix) {
                return None;
            }
            let trail = if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { "/" } else { "" };
            Some(if dir == "." {
                format!("{}{}", name, trail)
            } else {
                format!("{}{}{}", dir, name, trail)
            })
        })
        .collect();

    matches.sort();
    matches
}

fn longest_common_prefix(candidates: &[String]) -> String {
    if candidates.is_empty() {
        return String::new();
    }
    let first = &candidates[0];
    let len = candidates[1..]
        .iter()
        .fold(first.len(), |acc, c| {
            first.chars().zip(c.chars()).take_while(|(a, b)| a == b).count().min(acc)
        });
    first[..len].to_string()
}

pub fn read_line(prompt: &str) -> Option<String> {
    let interactive = unsafe { isatty(STDIN_FILENO) } == 1;

    if !interactive {
        let mut line = String::new();
        return match io::stdin().lock().read_line(&mut line) {
            Ok(0) => None,
            Ok(_) => Some(line),
            Err(_) => None,
        };
    }

    let _guard = RawGuard::enter()?;
    let mut stdout = io::stdout();
    write!(stdout, "{}", prompt).ok();
    stdout.flush().ok();

    let mut buf: Vec<u8> = Vec::new();
    let mut stdin_bytes = io::stdin().bytes();

    loop {
        let byte = match stdin_bytes.next() {
            Some(Ok(b)) => b,
            _ => {
                if buf.is_empty() { return None; }
                break;
            }
        };

        match byte {
            b'\n' | b'\r' => {
                write!(stdout, "\r\n").ok();
                stdout.flush().ok();
                break;
            }
            4 => {
                // Ctrl-D
                if buf.is_empty() {
                    write!(stdout, "\r\n").ok();
                    stdout.flush().ok();
                    return None;
                }
                break;
            }
            8 | 127 => {
                // Backspace / DEL
                if !buf.is_empty() {
                    buf.pop();
                    write!(stdout, "\x08 \x08").ok();
                    stdout.flush().ok();
                }
            }
            b'\t' => {
                let current = String::from_utf8_lossy(&buf).into_owned();
                let partial_len = current.split_whitespace().last().map(|w| w.len()).unwrap_or(0);
                let matches = complete(&current);

                match matches.len() {
                    0 => {
                        write!(stdout, "\x07").ok();
                        stdout.flush().ok();
                    }
                    1 => {
                        // Erase the partial word already typed, insert the full match + space.
                        for _ in 0..partial_len {
                            buf.pop();
                            write!(stdout, "\x08 \x08").ok();
                        }
                        let m = &matches[0];
                        write!(stdout, "{} ", m).ok();
                        buf.extend_from_slice(m.as_bytes());
                        buf.push(b' ');
                        stdout.flush().ok();
                    }
                    _ => {
                        let lcp = longest_common_prefix(&matches);
                        if lcp.len() > partial_len {
                            // Extend to longest common prefix.
                            let extension = &lcp[partial_len..];
                            write!(stdout, "{}", extension).ok();
                            buf.extend_from_slice(extension.as_bytes());
                            stdout.flush().ok();
                        } else {
                            write!(stdout, "\x07").ok();
                            stdout.flush().ok();
                        }
                    }
                }
            }
            0x1b => {
                // ESC — consume the bracket + letter of escape sequences (arrows, etc.)
                let _ = stdin_bytes.next();
                let _ = stdin_bytes.next();
            }
            3 => {
                // Ctrl-C: cancel current line, reprint prompt
                write!(stdout, "^C\r\n{}", prompt).ok();
                stdout.flush().ok();
                buf.clear();
            }
            21 => {
                // Ctrl-U: erase to start of line
                for _ in 0..buf.len() {
                    write!(stdout, "\x08 \x08").ok();
                }
                buf.clear();
                stdout.flush().ok();
            }
            b => {
                buf.push(b);
                write!(stdout, "{}", b as char).ok();
                stdout.flush().ok();
            }
        }
    }

    let mut line = String::from_utf8_lossy(&buf).into_owned();
    line.push('\n');
    Some(line)
}
