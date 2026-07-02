use std::collections::HashMap;
use std::env;

pub fn run_builtin(argv: &[String], env: &mut HashMap<String, String>) -> Option<i32> {
    match argv[0].as_str() {
        "cd" => Some(builtin_cd(argv, env)),
        "exit" => builtin_exit(argv),
        "export" => Some(builtin_export(argv, env)),
        "unset" => Some(builtin_unset(argv, env)),
        "pwd" => Some(builtin_pwd()),
        _ => None,
    }
}

fn builtin_cd(argv: &[String], env: &HashMap<String, String>) -> i32 {
    let target = if argv.len() < 2 {
        match env.get("HOME") {
            Some(h) => h.clone(),
            None => {
                eprintln!("cd: HOME not set");
                return 1;
            }
        }
    } else {
        argv[1].clone()
    };

    if let Err(e) = env::set_current_dir(&target) {
        eprintln!("cd: {}: {}", target, e);
        return 1;
    }
    0
}

fn builtin_exit(argv: &[String]) -> Option<i32> {
    let code = argv.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    std::process::exit(code);
}

fn builtin_export(argv: &[String], env: &mut HashMap<String, String>) -> i32 {
    for arg in argv.iter().skip(1) {
        if let Some((k, v)) = arg.split_once('=') {
            env.insert(k.to_string(), v.to_string());
        }
    }
    0
}

fn builtin_unset(argv: &[String], env: &mut HashMap<String, String>) -> i32 {
    for arg in argv.iter().skip(1) {
        env.remove(arg);
    }
    0
}

fn builtin_pwd() -> i32 {
    match env::current_dir() {
        Ok(dir) => {
            println!("{}", dir.display());
            0
        }
        Err(e) => {
            eprintln!("pwd: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_env() -> HashMap<String, String> {
        HashMap::new()
    }

    #[test]
    fn cd_existing_dir() {
        let mut env = make_env();
        let tmp = std::env::temp_dir();
        let argv = vec!["cd".to_string(), tmp.to_string_lossy().to_string()];
        assert_eq!(run_builtin(&argv, &mut env), Some(0));
    }

    #[test]
    fn cd_nonexistent_dir() {
        let mut env = make_env();
        let argv = vec!["cd".to_string(), "/no/such/path/xyz123".to_string()];
        assert_eq!(run_builtin(&argv, &mut env), Some(1));
    }

    #[test]
    fn export_sets_key() {
        let mut env = make_env();
        let argv = vec!["export".to_string(), "FOO=bar".to_string()];
        assert_eq!(run_builtin(&argv, &mut env), Some(0));
        assert_eq!(env.get("FOO").map(String::as_str), Some("bar"));
    }

    #[test]
    fn unset_removes_key() {
        let mut env = make_env();
        env.insert("FOO".to_string(), "bar".to_string());
        let argv = vec!["unset".to_string(), "FOO".to_string()];
        assert_eq!(run_builtin(&argv, &mut env), Some(0));
        assert!(!env.contains_key("FOO"));
    }

    #[test]
    fn unknown_command_returns_none() {
        let mut env = make_env();
        let argv = vec!["ls".to_string()];
        assert_eq!(run_builtin(&argv, &mut env), None);
    }
}
