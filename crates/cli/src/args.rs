pub const USAGE: &str = "Usage:
  camera-cli shutter [--verbose]";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Shutter { verbose: bool },
}

pub fn parse(args: &[&str]) -> Option<Command> {
    match args {
        ["shutter"] => Some(Command::Shutter { verbose: false }),
        ["shutter", "--verbose"] => Some(Command::Shutter { verbose: true }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutter_options() {
        assert_eq!(
            parse(&["shutter", "--verbose"]),
            Some(Command::Shutter { verbose: true })
        );
        assert_eq!(parse(&["photos"]), None);
    }
}
