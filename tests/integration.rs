use std::collections::HashMap;

use minish::exec::exec_pipeline;
use minish::lexer::lex;
use minish::parser::parse;

fn run(input: &str, env: &mut HashMap<String, String>) -> i32 {
    let tokens = lex(input).expect("lex failed");
    let list = parse(&tokens).expect("parse failed");
    let mut last = 0;
    for pipeline in &list.pipelines {
        last = exec_pipeline(pipeline, env);
    }
    last
}

fn env() -> HashMap<String, String> {
    std::env::vars().collect()
}

fn tmp(tag: &str) -> String {
    std::env::temp_dir()
        .join(format!("minish_integ_{}_{}", std::process::id(), tag))
        .to_string_lossy()
        .into_owned()
}

#[test]
fn full_pipeline_echo_cat() {
    let out = tmp("echo_cat");
    let mut e = env();
    let code = run(&format!("echo hello | cat > {}", out), &mut e);
    assert_eq!(code, 0);
    assert_eq!(std::fs::read_to_string(&out).unwrap().trim(), "hello");
}

#[test]
fn full_pipeline_redirect_in_out() {
    let in_path = tmp("redir_in");
    let out_path = tmp("redir_out");
    std::fs::write(&in_path, "roundtrip\n").unwrap();
    let mut e = env();
    let code = run(&format!("cat < {} > {}", in_path, out_path), &mut e);
    assert_eq!(code, 0);
    assert_eq!(std::fs::read_to_string(&out_path).unwrap(), "roundtrip\n");
}

#[test]
fn full_pipeline_exit_code_false() {
    let mut e = env();
    assert_eq!(run("false", &mut e), 1);
}

#[test]
fn full_pipeline_exit_code_true() {
    let mut e = env();
    assert_eq!(run("true", &mut e), 0);
}

#[test]
fn full_pipeline_semicolon_list() {
    let out = tmp("semi");
    let mut e = env();
    run(&format!("echo a > {}", out), &mut e);
    run(&format!("echo b >> {}", out), &mut e);
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "a\nb\n");
}

#[test]
fn full_pipeline_export_visible_in_child() {
    let out = tmp("export");
    let mut e = env();
    run("export MINISH_TEST_VAR=hello", &mut e);
    let code = run(&format!("sh -c 'echo $MINISH_TEST_VAR' > {}", out), &mut e);
    assert_eq!(code, 0);
    assert_eq!(std::fs::read_to_string(&out).unwrap().trim(), "hello");
}

#[test]
fn full_pipeline_nonexistent_command() {
    let mut e = env();
    assert_eq!(run("nonexistent_binary_xyz_integ", &mut e), 127);
}

#[test]
fn full_pipeline_three_stage_sort() {
    let out = tmp("sort3");
    let mut e = env();
    let code = run(&format!("echo b | cat | cat > {}", out), &mut e);
    assert_eq!(code, 0);
    assert_eq!(std::fs::read_to_string(&out).unwrap().trim(), "b");
}
