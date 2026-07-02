use std::collections::HashMap;
use std::env;

pub fn expand_tilde(word: &str) -> String {
    if word == "~" || word.starts_with("~/") {
        let home = env::var("HOME").unwrap_or_default();
        format!("{}{}", home, &word[1..])
    } else {
        word.to_string()
    }
}

pub fn expand_vars(word: &str, env: &HashMap<String, String>) -> String {
    let mut result = String::new();
    let chars: Vec<char> = word.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] != '$' {
            result.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            result.push('$');
            break;
        }
        if chars[i] == '{' {
            i += 1;
            let start = i;
            while i < chars.len() && chars[i] != '}' {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            result.push_str(env.get(&name).map(String::as_str).unwrap_or(""));
            if i < chars.len() {
                i += 1; // skip '}'
            }
        } else if chars[i] == '?' {
            result.push_str(env.get("?").map(String::as_str).unwrap_or(""));
            i += 1;
        } else {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            result.push_str(env.get(&name).map(String::as_str).unwrap_or(""));
        }
    }

    result
}

pub fn expand_glob(word: &str) -> Vec<String> {
    expand_glob_in(word, &env::current_dir().unwrap_or_default())
}

fn expand_glob_in(word: &str, dir: &std::path::Path) -> Vec<String> {
    if !word.contains('*') && !word.contains('?') && !word.contains('[') {
        return vec![word.to_string()];
    }

    let mut matches: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| glob_match(word, name))
        .collect();

    if matches.is_empty() {
        return vec![word.to_string()];
    }

    matches.sort();
    matches
}

pub fn expand_word(word: &str, env: &HashMap<String, String>) -> Vec<String> {
    let after_tilde = expand_tilde(word);
    let after_vars = expand_vars(&after_tilde, env);
    expand_glob(&after_vars)
}

fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    glob_match_inner(&p, &n)
}

fn glob_match_inner(p: &[char], n: &[char]) -> bool {
    match (p.first(), n.first()) {
        (None, None) => true,
        (Some(&'*'), _) => {
            glob_match_inner(&p[1..], n)
                || (!n.is_empty() && glob_match_inner(p, &n[1..]))
        }
        (Some(&'?'), Some(_)) => glob_match_inner(&p[1..], &n[1..]),
        (Some(pc), Some(nc)) if pc == nc => glob_match_inner(&p[1..], &n[1..]),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn tilde_alone() {
        let home = env::var("HOME").unwrap_or_default();
        assert_eq!(expand_tilde("~"), home);
    }

    #[test]
    fn tilde_with_path() {
        let home = env::var("HOME").unwrap_or_default();
        assert_eq!(expand_tilde("~/foo"), format!("{}/foo", home));
    }

    #[test]
    fn var_simple() {
        let mut env = HashMap::new();
        env.insert("HOME".into(), "/home/user".into());
        assert_eq!(expand_vars("$HOME/foo", &env), "/home/user/foo");
    }

    #[test]
    fn var_braces() {
        let mut env = HashMap::new();
        env.insert("VAR".into(), "hello".into());
        assert_eq!(expand_vars("${VAR}suffix", &env), "hellosuffix");
    }

    #[test]
    fn var_missing_is_empty() {
        let env = HashMap::new();
        assert_eq!(expand_vars("$MISSING", &env), "");
    }

    #[test]
    fn glob_matches_rs_files() {
        let dir = tempdir("glob_rs");
        fs::write(dir.join("foo.rs"), "").unwrap();
        fs::write(dir.join("bar.rs"), "").unwrap();
        fs::write(dir.join("baz.txt"), "").unwrap();
        assert_eq!(expand_glob_in("*.rs", &dir), vec!["bar.rs", "foo.rs"]);
    }

    #[test]
    fn glob_no_match_returns_pattern() {
        let dir = tempdir("glob_nomatch");
        assert_eq!(expand_glob_in("*.xyz", &dir), vec!["*.xyz"]);
    }

    fn tempdir(tag: &str) -> std::path::PathBuf {
        let path = env::temp_dir().join(format!("minish_test_{}_{}", std::process::id(), tag));
        fs::create_dir_all(&path).unwrap();
        path
    }
}
