use std::collections::HashMap;

use minish::exec::exec_pipeline;
use minish::lexer::lex;
use minish::parser::parse;
use minish::readline;

fn run_line(line: &str, env: &mut HashMap<String, String>) -> i32 {
    let tokens = match lex(line) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("minish: lex error at offset {}: {}", e.offset, e.message);
            env.insert("?".to_string(), "1".to_string());
            return 1;
        }
    };

    let list = match parse(&tokens) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("minish: parse error: {}", e.message);
            env.insert("?".to_string(), "1".to_string());
            return 1;
        }
    };

    let mut last = 0i32;
    for pipeline in &list.pipelines {
        last = exec_pipeline(pipeline, env);
    }
    env.insert("?".to_string(), last.to_string());
    last
}

fn main() {
    let mut env: HashMap<String, String> = std::env::vars().collect();
    env.insert("?".to_string(), "0".to_string());

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "-c" {
        let status = run_line(&args[2], &mut env);
        std::process::exit(status);
    }

    loop {
        let line = match readline::read_line("$ ") {
            Some(l) => l,
            None => break,
        };
        run_line(&line, &mut env);
    }
}
