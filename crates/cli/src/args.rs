//! Tiny argument parser: a command, positionals and `--key value` options.

pub struct Args {
    pub cmd: Option<String>,
    positional: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    pub fn parse(raw: Vec<String>) -> Args {
        let mut it = raw.into_iter();
        let cmd = it.next();
        let mut positional = Vec::new();
        let mut options = Vec::new();
        while let Some(a) = it.next() {
            if a.starts_with("--") {
                let v = it.next().unwrap_or_default();
                options.push((a, v));
            } else {
                positional.push(a);
            }
        }
        Args { cmd, positional, options }
    }

    pub fn pos(&self, i: usize) -> Option<&str> {
        self.positional.get(i).map(String::as_str)
    }

    pub fn opt(&self, key: &str) -> Option<&str> {
        self.options.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::Args;

    #[test]
    fn parses() {
        let a = Args::parse(vec!["check".into(), "policy".into(), "--profile".into(), "small".into()]);
        assert_eq!(a.cmd.as_deref(), Some("check"));
        assert_eq!(a.pos(0), Some("policy"));
        assert_eq!(a.opt("--profile"), Some("small"));
        assert_eq!(a.opt("--nope"), None);
    }
}
