use crate::ast::{Command, List, Pipeline, Redirect};
use crate::lexer::Token;

#[derive(Debug, PartialEq)]
pub struct ParseError {
    pub message: &'static str,
}

pub fn parse(tokens: &[Token]) -> Result<List, ParseError> {
    let mut pos = 0;
    let mut pipelines = Vec::new();

    skip_separators(tokens, &mut pos);

    while tokens[pos] != Token::Eof {
        let (pipeline, background) = parse_pipeline(tokens, &mut pos)?;
        pipelines.push(Pipeline {
            commands: pipeline,
            background,
        });

        if tokens[pos] == Token::Background {
            skip_separators(tokens, &mut pos);
        } else if is_separator(&tokens[pos]) {
            skip_separators(tokens, &mut pos);
        } else if tokens[pos] != Token::Eof {
            return Err(ParseError {
                message: "unexpected token",
            });
        }
    }

    Ok(List { pipelines })
}

fn parse_pipeline(tokens: &[Token], pos: &mut usize) -> Result<(Vec<Command>, bool), ParseError> {
    let mut commands = Vec::new();

    let cmd = parse_command(tokens, pos)?;
    commands.push(cmd);

    while tokens[*pos] == Token::Pipe {
        *pos += 1;
        let cmd = parse_command(tokens, pos)?;
        commands.push(cmd);
    }

    let background = if tokens[*pos] == Token::Background {
        *pos += 1;
        true
    } else {
        false
    };

    Ok((commands, background))
}

fn parse_command(tokens: &[Token], pos: &mut usize) -> Result<Command, ParseError> {
    let mut argv = Vec::new();
    let mut redirects = Vec::new();

    match &tokens[*pos] {
        Token::Word(w) => {
            argv.push(w.clone());
            *pos += 1;
        }
        _ => {
            return Err(ParseError {
                message: "expected command name",
            });
        }
    }

    loop {
        match &tokens[*pos] {
            Token::Word(w) => {
                argv.push(w.clone());
                *pos += 1;
            }
            Token::RedirectIn => {
                *pos += 1;
                let target = expect_word(tokens, pos)?;
                redirects.push(Redirect::In(target));
            }
            Token::RedirectOut => {
                *pos += 1;
                let target = expect_word(tokens, pos)?;
                redirects.push(Redirect::Out(target));
            }
            Token::RedirectAppend => {
                *pos += 1;
                let target = expect_word(tokens, pos)?;
                redirects.push(Redirect::Append(target));
            }
            _ => break,
        }
    }

    Ok(Command { argv, redirects })
}

fn expect_word(tokens: &[Token], pos: &mut usize) -> Result<String, ParseError> {
    match &tokens[*pos] {
        Token::Word(w) => {
            let s = w.clone();
            *pos += 1;
            Ok(s)
        }
        _ => Err(ParseError {
            message: "expected filename after redirect",
        }),
    }
}

fn is_separator(tok: &Token) -> bool {
    matches!(tok, Token::Semicolon | Token::Newline)
}

fn skip_separators(tokens: &[Token], pos: &mut usize) {
    while is_separator(&tokens[*pos]) {
        *pos += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Command, List, Pipeline, Redirect};
    use crate::lexer::lex;

    fn p(input: &str) -> Result<List, ParseError> {
        let tokens = lex(input).expect("lex failed");
        parse(&tokens)
    }

    #[test]
    fn simple_command() {
        let list = p("echo hello").unwrap();
        assert_eq!(
            list,
            List {
                pipelines: vec![Pipeline {
                    commands: vec![Command {
                        argv: vec!["echo".into(), "hello".into()],
                        redirects: vec![]
                    }],
                    background: false,
                }],
            }
        );
    }

    #[test]
    fn pipeline_three_commands() {
        let list = p("ls | grep foo | wc -l").unwrap();
        assert_eq!(list.pipelines.len(), 1);
        assert_eq!(list.pipelines[0].commands.len(), 3);
        assert_eq!(list.pipelines[0].commands[0].argv, vec!["ls"]);
        assert_eq!(list.pipelines[0].commands[1].argv, vec!["grep", "foo"]);
        assert_eq!(list.pipelines[0].commands[2].argv, vec!["wc", "-l"]);
    }

    #[test]
    fn redirects() {
        let list = p("cat < a > b").unwrap();
        let cmd = &list.pipelines[0].commands[0];
        assert_eq!(cmd.argv, vec!["cat"]);
        assert_eq!(
            cmd.redirects,
            vec![Redirect::In("a".into()), Redirect::Out("b".into())]
        );
    }

    #[test]
    fn background() {
        let list = p("sleep 5 &").unwrap();
        assert!(list.pipelines[0].background);
        assert_eq!(list.pipelines[0].commands[0].argv, vec!["sleep", "5"]);
    }

    #[test]
    fn semicolon_list() {
        let list = p("echo a; echo b").unwrap();
        assert_eq!(list.pipelines.len(), 2);
        assert_eq!(list.pipelines[0].commands[0].argv, vec!["echo", "a"]);
        assert_eq!(list.pipelines[1].commands[0].argv, vec!["echo", "b"]);
    }

    #[test]
    fn bare_pipe_is_error() {
        assert!(p("|").is_err());
    }

    #[test]
    fn empty_input() {
        let list = p("").unwrap();
        assert_eq!(list.pipelines.len(), 0);
    }
}
