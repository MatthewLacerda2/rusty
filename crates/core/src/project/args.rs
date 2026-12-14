use std::path::PathBuf;

const PROJECT_FLAG: &str = "--project";

const HELP_FLAGS: [&str; 2] = ["--help", "-h"];

/// Every binary calls it before opening a project, a window or a session
/// (`tests/bin_help.rs`), so `--help` is a safe first look.
pub fn answer_help(args: &[String], usage: &str) {
    if asks_for_help(args) {
        println!("{usage}");
        std::process::exit(0);
    }
}

fn asks_for_help(args: &[String]) -> bool {
    args.iter().any(|a| HELP_FLAGS.contains(&a.as_str()))
}

pub fn take_flag(args: &mut Vec<String>) -> Result<Option<PathBuf>, String> {
    Ok(take_value(args, PROJECT_FLAG)?.map(PathBuf::from))
}

pub fn take_value(args: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    let joined = format!("{flag}=");
    let Some(at) = args
        .iter()
        .position(|a| a == flag || a.starts_with(&joined))
    else {
        return Ok(None);
    };
    let taken = args.remove(at);
    let value = match taken.strip_prefix(&joined) {
        Some(value) => value.to_string(),
        None if at < args.len() && !args[at].starts_with("--") => args.remove(at),
        None => String::new(),
    };
    if value.is_empty() {
        return Err(format!("{flag} needs a value"));
    }
    Ok(Some(value))
}

/// The arguments left once a binary took its flags, all positional and at most
/// `most` of them; otherwise the first it does not recognise, named.
pub fn positionals(rest: &[String], most: usize) -> Result<&[String], String> {
    let unknown = rest.iter().find(|a| a.starts_with('-') && a.len() > 1);
    match unknown.or(rest.get(most)) {
        Some(arg) => Err(format!("unknown argument {arg}")),
        None => Ok(rest),
    }
}

#[cfg(test)]
mod tests {
    use super::{asks_for_help, positionals};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn either_help_flag_anywhere_asks_for_the_usage() {
        assert!(asks_for_help(&args(&["--help"])));
        assert!(asks_for_help(&args(&["--project", "game", "-h"])));
        assert!(!asks_for_help(&args(&[])));
        assert!(!asks_for_help(&args(&["--helpful", "-hx", "help"])));
    }

    #[test]
    fn leftovers_past_the_positionals_or_unknown_flags_are_named() {
        assert_eq!(
            positionals(&args(&["s.scene"]), 1),
            Ok(&args(&["s.scene"])[..])
        );
        assert_eq!(
            positionals(&args(&["-"]), 1),
            Ok(&args(&["-"])[..]),
            "stdin's dash"
        );
        assert_eq!(positionals(&args(&[]), 0), Ok(&args(&[])[..]));
        let refused = |list: &[&str], most| positionals(&args(list), most).unwrap_err();
        assert_eq!(refused(&["--emtpy"], 1), "unknown argument --emtpy");
        assert_eq!(refused(&["a", "-x"], 2), "unknown argument -x");
        assert_eq!(refused(&["a", "b"], 1), "unknown argument b");
        assert_eq!(refused(&["a"], 0), "unknown argument a");
    }
}
