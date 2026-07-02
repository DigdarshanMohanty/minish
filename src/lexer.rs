#[derive(Debug, PartialEq)]
pub enum Token {
    Word(String),
    Pipe,
    RedirectIn,
    RedirectOut,
    RedirectAppend,
    Background,
    Semicolon,
    Newline,
    Eof,
}

#[derive(Debug, PartialEq)]
pub struct LexError {
    pub offset: usize,
    pub message: &'static str,
}

pub fn lex(input: &str) -> Result<Vec<Token>, LexError> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' => i += 1,
            b'\n' => {
                tokens.push(Token::Newline);
                i += 1;
            }
            b';' => {
                tokens.push(Token::Semicolon);
                i += 1;
            }
            b'|' => {
                tokens.push(Token::Pipe);
                i += 1;
            }
            b'&' => {
                tokens.push(Token::Background);
                i += 1;
            }
            b'<' => {
                tokens.push(Token::RedirectIn);
                i += 1;
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                    tokens.push(Token::RedirectAppend);
                    i += 2;
                } else {
                    tokens.push(Token::RedirectOut);
                    i += 1;
                }
            }
            b'\'' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += 1;
                }
                if i >= bytes.len() {
                    return Err(LexError {
                        offset: start - 1,
                        message: "unclosed single quote",
                    });
                }
                let word = input[start..i].to_string();
                tokens.push(Token::Word(word));
                i += 1;
            }
            b'"' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += 1;
                }
                if i >= bytes.len() {
                    return Err(LexError {
                        offset: start - 1,
                        message: "unclosed double quote",
                    });
                }
                let word = input[start..i].to_string();
                tokens.push(Token::Word(word));
                i += 1;
            }
            _ => {
                let start = i;
                while i < bytes.len() && !is_delimiter(bytes[i]) {
                    i += 1;
                }
                tokens.push(Token::Word(input[start..i].to_string()));
            }
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

fn is_delimiter(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\n' | b'|' | b'&' | b';' | b'<' | b'>' | b'\'' | b'"'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!(
            lex("echo hello").unwrap(),
            vec![
                Token::Word("echo".into()),
                Token::Word("hello".into()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn redirects() {
        assert_eq!(
            lex("cat < in.txt > out.txt").unwrap(),
            vec![
                Token::Word("cat".into()),
                Token::RedirectIn,
                Token::Word("in.txt".into()),
                Token::RedirectOut,
                Token::Word("out.txt".into()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn pipe() {
        assert_eq!(
            lex("ls | grep foo").unwrap(),
            vec![
                Token::Word("ls".into()),
                Token::Pipe,
                Token::Word("grep".into()),
                Token::Word("foo".into()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn single_quoted_string() {
        assert_eq!(
            lex("echo 'hello world'").unwrap(),
            vec![
                Token::Word("echo".into()),
                Token::Word("hello world".into()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn unclosed_quote() {
        assert!(lex("echo 'hello").is_err());
    }

    #[test]
    fn redirect_append() {
        assert_eq!(
            lex("echo hi >> log.txt").unwrap(),
            vec![
                Token::Word("echo".into()),
                Token::Word("hi".into()),
                Token::RedirectAppend,
                Token::Word("log.txt".into()),
                Token::Eof,
            ]
        );
    }
}
