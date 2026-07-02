#[derive(Debug, PartialEq)]
pub struct List {
    pub pipelines: Vec<Pipeline>,
}

#[derive(Debug, PartialEq)]
pub struct Pipeline {
    pub commands: Vec<Command>,
    pub background: bool,
}

#[derive(Debug, PartialEq)]
pub struct Command {
    pub argv: Vec<String>,
    pub redirects: Vec<Redirect>,
}

#[derive(Debug, PartialEq)]
pub enum Redirect {
    In(String),
    Out(String),
    Append(String),
}
