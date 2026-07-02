use std::collections::HashMap;

use minish::exec::exec_pipeline;
use minish::lexer::lex;
use minish::parser::parse;
use minish::readline;

fn main() {
    // Ignore SIGINT in the shell process. The kernel resets ignored signals to
    // SIG_DFL across exec, so foreground children receive Ctrl-C naturally.
    unsafe extern "C" { fn signal(sig: i32, handler: usize) -> usize; }
    const SIGINT: i32 = 2;
    const SIG_IGN: usize = 1;
    unsafe { signal(SIGINT, SIG_IGN); }

    let mut env: HashMap<String, String> = std::env::vars().collect();
    env.insert("?".to_string(), "0".to_string());

    loop {
        let line = match readline::read_line("$ ") {
            Some(l) => l,
            None => break,
        };

        let tokens = match lex(&line) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("minish: lex error at offset {}: {}", e.offset, e.message);
                env.insert("?".to_string(), "1".to_string());
                continue;
            }
        };

        let list = match parse(&tokens) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("minish: parse error: {}", e.message);
                env.insert("?".to_string(), "1".to_string());
                continue;
            }
        };

        let mut last = 0i32;
        for pipeline in &list.pipelines {
            last = exec_pipeline(pipeline, &mut env);
        }
        env.insert("?".to_string(), last.to_string());
    }
}
