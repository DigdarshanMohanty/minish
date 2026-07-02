use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::process::{Child, Command, Stdio};

use crate::ast::{Command as Cmd, Pipeline, Redirect};
use crate::builtins::run_builtin;
use crate::expand::expand_word;

pub fn exec_command(cmd: &Cmd, env: &mut HashMap<String, String>) -> i32 {
    let argv: Vec<String> = cmd.argv.iter()
        .flat_map(|w| expand_word(w, env))
        .collect();

    if argv.is_empty() {
        return 0;
    }

    if let Some(code) = run_builtin(&argv, env) {
        return code;
    }

    let mut child = Command::new(&argv[0]);
    child.args(&argv[1..]).envs(env.iter());

    for redirect in &cmd.redirects {
        match redirect {
            Redirect::In(path) => {
                match File::open(path) {
                    Ok(f) => { child.stdin(f); }
                    Err(e) => {
                        eprintln!("minish: {}: {}", path, e);
                        return 1;
                    }
                }
            }
            Redirect::Out(path) => {
                match File::create(path) {
                    Ok(f) => { child.stdout(f); }
                    Err(e) => {
                        eprintln!("minish: {}: {}", path, e);
                        return 1;
                    }
                }
            }
            Redirect::Append(path) => {
                match OpenOptions::new().append(true).create(true).open(path) {
                    Ok(f) => { child.stdout(f); }
                    Err(e) => {
                        eprintln!("minish: {}: {}", path, e);
                        return 1;
                    }
                }
            }
        }
    }

    match child.spawn() {
        Ok(mut handle) => handle.wait().map(|s| s.code().unwrap_or(1)).unwrap_or(1),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("minish: {}: command not found", argv[0]);
            127
        }
        Err(e) => {
            eprintln!("minish: {}: {}", argv[0], e);
            1
        }
    }
}

pub fn exec_pipeline(pipeline: &Pipeline, env: &mut HashMap<String, String>) -> i32 {
    let cmds = &pipeline.commands;

    if cmds.len() == 1 {
        return exec_command(&cmds[0], env);
    }

    // Build N-1 pipes: pipes[i] connects cmds[i] stdout → cmds[i+1] stdin.
    let mut pipes: Vec<(std::os::unix::io::RawFd, std::os::unix::io::RawFd)> = Vec::new();
    for _ in 0..cmds.len() - 1 {
        let mut fds = [0i32; 2];
        if unsafe { libc_pipe(&mut fds) } != 0 {
            eprintln!("minish: pipe failed");
            return 1;
        }
        pipes.push((fds[0], fds[1]));
    }

    let mut children: Vec<Child> = Vec::new();

    for (i, cmd) in cmds.iter().enumerate() {
        let pipe_in  = if i == 0              { None } else { Some(pipes[i - 1].0) };
        let pipe_out = if i == cmds.len() - 1 { None } else { Some(pipes[i].1) };

        match spawn_cmd(cmd, env, pipe_in, pipe_out, pipeline.background) {
            Ok(child) => children.push(child),
            Err(e) => {
                eprintln!("minish: {}", e);
                return 1;
            }
        }
    }
    // fd ownership transferred into Stdio in spawn_cmd; no explicit close needed here.

    if pipeline.background {
        if let Some(child) = children.first() {
            eprintln!("[1] {}", child.id());
        }
        return 0;
    }


    let mut last_status = 0i32;
    for (i, mut child) in children.into_iter().enumerate() {
        let status = child.wait().map(|s| s.code().unwrap_or(1)).unwrap_or(1);
        if i == cmds.len() - 1 {
            last_status = status;
        }
    }
    last_status
}

fn spawn_cmd(
    cmd: &Cmd,
    env: &HashMap<String, String>,
    pipe_in: Option<i32>,
    pipe_out: Option<i32>,
    background: bool,
) -> Result<Child, String> {
    let argv: Vec<String> = cmd.argv.iter()
        .flat_map(|w| expand_word(w, env))
        .collect();

    if argv.is_empty() {
        return Err("empty command".to_string());
    }

    let mut builder = Command::new(&argv[0]);
    builder.args(&argv[1..]).envs(env.iter());

    // Background jobs get null stdio so they don't hold the terminal's fds.
    if background {
        builder.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    }

    // Pipe ends are defaults; user redirects override them below.
    let mut stdin_set = false;
    let mut stdout_set = false;

    for redirect in &cmd.redirects {
        match redirect {
            Redirect::In(path) => {
                let f = File::open(path)
                    .map_err(|e| format!("{}: {}", path, e))?;
                builder.stdin(f);
                stdin_set = true;
            }
            Redirect::Out(path) => {
                let f = File::create(path)
                    .map_err(|e| format!("{}: {}", path, e))?;
                builder.stdout(f);
                stdout_set = true;
            }
            Redirect::Append(path) => {
                let f = OpenOptions::new().append(true).create(true).open(path)
                    .map_err(|e| format!("{}: {}", path, e))?;
                builder.stdout(f);
                stdout_set = true;
            }
        }
    }

    if !stdin_set {
        if let Some(fd) = pipe_in {
            builder.stdin(unsafe { fd_to_stdio(fd) });
        }
    }
    if !stdout_set {
        if let Some(fd) = pipe_out {
            builder.stdout(unsafe { fd_to_stdio(fd) });
        }
    }

    builder.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("{}: command not found", argv[0])
        } else {
            format!("{}: {}", argv[0], e)
        }
    })
}

// Thin wrappers around libc syscalls to avoid the libc crate.
unsafe fn libc_pipe(fds: &mut [i32; 2]) -> i32 {
    unsafe extern "C" {
        fn pipe(fds: *mut i32) -> i32;
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    const F_SETFD: i32 = 2;
    const FD_CLOEXEC: i32 = 1;
    let ret = unsafe { pipe(fds.as_mut_ptr()) };
    if ret == 0 {
        // CLOEXEC so fds don't leak into unintended children at exec.
        unsafe {
            fcntl(fds[0], F_SETFD, FD_CLOEXEC);
            fcntl(fds[1], F_SETFD, FD_CLOEXEC);
        }
    }
    ret
}


unsafe fn fd_to_stdio(fd: i32) -> Stdio {
    use std::os::unix::io::FromRawFd;
    unsafe { Stdio::from(File::from_raw_fd(fd)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Pipeline, Redirect};
    use std::fs;


    fn cmd(argv: &[&str], redirects: Vec<Redirect>) -> Cmd {
        Cmd {
            argv: argv.iter().map(|s| s.to_string()).collect(),
            redirects,
        }
    }

    fn empty_env() -> HashMap<String, String> {
        std::env::vars().collect()
    }

    #[test]
    fn exec_single_echo_exits_zero() {
        let out_path = tmp_path("echo_out");
        let c = cmd(&["echo", "hello"], vec![Redirect::Out(out_path.clone())]);
        let code = exec_command(&c, &mut empty_env());
        assert_eq!(code, 0);
        let contents = fs::read_to_string(&out_path).unwrap();
        assert!(contents.contains("hello"));
    }

    #[test]
    fn exec_single_false_exits_one() {
        let c = cmd(&["false"], vec![]);
        assert_eq!(exec_command(&c, &mut empty_env()), 1);
    }

    #[test]
    fn exec_single_redirect_in() {
        let in_path = tmp_path("cat_in");
        let out_path = tmp_path("cat_out");
        fs::write(&in_path, "hello from file\n").unwrap();
        let c = cmd(&["cat"], vec![
            Redirect::In(in_path),
            Redirect::Out(out_path.clone()),
        ]);
        let code = exec_command(&c, &mut empty_env());
        assert_eq!(code, 0);
        let contents = fs::read_to_string(&out_path).unwrap();
        assert_eq!(contents, "hello from file\n");
    }

    #[test]
    fn exec_single_nonexistent_returns_127() {
        let c = cmd(&["nonexistent_binary_xyz"], vec![]);
        assert_eq!(exec_command(&c, &mut empty_env()), 127);
    }

    fn tmp_path(tag: &str) -> String {
        std::env::temp_dir()
            .join(format!("minish_exec_{}_{}", std::process::id(), tag))
            .to_string_lossy()
            .into_owned()
    }

    fn pipeline(cmds: &[&[&str]]) -> Pipeline {
        Pipeline {
            commands: cmds.iter().map(|argv| cmd(argv, vec![])).collect(),
            background: false,
        }
    }

    #[test]
    fn exec_pipeline_two_stage() {
        let out = tmp_path("pipe2_out");
        let mut pl = pipeline(&[&["echo", "hello"], &["cat"]]);
        pl.commands.last_mut().unwrap().redirects.push(Redirect::Out(out.clone()));
        let code = exec_pipeline(&pl, &mut empty_env());
        assert_eq!(code, 0);
        assert!(fs::read_to_string(&out).unwrap().contains("hello"));
    }

    #[test]
    fn exec_pipeline_three_stage() {
        let out = tmp_path("pipe3_out");
        let mut pl = pipeline(&[&["echo", "hello"], &["cat"], &["cat"]]);
        pl.commands.last_mut().unwrap().redirects.push(Redirect::Out(out.clone()));
        let code = exec_pipeline(&pl, &mut empty_env());
        assert_eq!(code, 0);
        assert!(fs::read_to_string(&out).unwrap().contains("hello"));
    }

    #[test]
    fn exec_pipeline_sort() {
        let out = tmp_path("sort_out");
        let mut pl = pipeline(&[&["printf", "b\\na\\nc\\n"], &["sort"]]);
        pl.commands.last_mut().unwrap().redirects.push(Redirect::Out(out.clone()));
        let code = exec_pipeline(&pl, &mut empty_env());
        assert_eq!(code, 0);
        assert_eq!(fs::read_to_string(&out).unwrap(), "a\nb\nc\n");
    }

    #[test]
    fn exec_pipeline_background() {
        let pl = Pipeline {
            commands: vec![cmd(&["sleep", "100"], vec![])],
            background: true,
        };
        let code = exec_pipeline(&pl, &mut empty_env());
        assert_eq!(code, 0);
    }
}
