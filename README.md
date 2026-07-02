# minish

A Unix shell written in Rust. No unsafe code beyond two thin FFI wrappers
(`signal`, `pipe`+`fcntl`), no external crates, standard library only.

## Build

```
cargo build --release
```

Binary: `./target/release/minish`

## Run

```
./target/release/minish
```

Or via Make:

```
make run
```

## Test

```
cargo test && bash tests/acceptance.sh
```

`cargo test` runs 41 tests (33 unit, 8 integration).  
`acceptance.sh` runs 15 end-to-end cases against the release binary.

## Acceptance test results

All 15 acceptance tests pass:

| Test | Status |
|---|---|
| `echo hello` | PASS |
| `echo hello \| cat` (two-stage pipe) | PASS |
| `echo hello \| cat \| cat` (three-stage pipe) | PASS |
| `cat < file` (redirect stdin) | PASS |
| `echo … > file` (redirect stdout) | PASS |
| `echo … >> file` (redirect append) | PASS |
| `echo a; echo b` (semicolon list) | PASS |
| `$?` is 1 after `false` | PASS |
| `$?` is 0 after `true` | PASS |
| `export FOO=bar; echo $FOO` | PASS |
| `unset` removes variable | PASS |
| `cd /tmp; pwd` | PASS |
| single-quoted string preserves spaces | PASS |
| lex error recovery (shell continues) | PASS |
| multi-command sequence | PASS |

## Why `cd` must be a builtin

`cd` changes the working directory of the calling process. If the shell
forked a child to run `cd`, `chdir(2)` would only affect that child's
working directory. The child exits, the shell's working directory is
unchanged, and `cd` would have no observable effect. The same reasoning
applies to `exit`, `export`, and `unset` — all of them mutate shell state
that a child process cannot reach.

## Architecture

```
lexer.rs    — &str → Vec<Token>
parser.rs   — Vec<Token> → ast::List
expand.rs   — tilde, $VAR, glob expansion
builtins.rs — cd, exit, export, unset
exec.rs     — exec_command (single), exec_pipeline (N commands + pipes)
main.rs     — REPL: prompt, read, lex, parse, exec, update $?
```

## Known limitations

- **No double-quote escape sequences.** `"\n"` is literal backslash-n inside
  double quotes. Escape processing is deferred to a later phase.
- **No `$( )` or backtick command substitution.**
- **No here-documents (`<<`).**
- **No `&&` / `||` conditional operators.** The grammar supports only `;`,
  `&`, `|`, and newline as separators.
- **Background jobs are not reaped.** A `cmd &` child becomes a zombie until
  the shell exits. No `wait` builtin or SIGCHLD handler is implemented.
- **No job control.** `fg`, `bg`, Ctrl-Z are not handled.
- **No history or line editing.** The prompt reads raw lines via `read_line`.
- **Glob expansion is cwd-only.** Patterns like `src/*.rs` are not supported;
  only bare filenames in the current directory are matched.
- **`printf` is not a builtin.** On macOS, `printf` is a zsh/bash builtin and
  is not on `PATH` as an external binary. Use `echo` instead.
- **`cd` with no args requires `$HOME` set in the env HashMap.** It reads from
  the shell's own env copy, not the system env, so if `HOME` was unset before
  launch, `cd` with no args will fail.
- Stray files `bar.rs`, `baz.txt`, `ast.rs` exist in the project root — left
  by an earlier glob expansion test. They do not affect the build.
