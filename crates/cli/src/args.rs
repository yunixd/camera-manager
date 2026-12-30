pub const USAGE: &str = "Usage:
  camera-cli shutter [--verbose]
  camera-cli probe      check which owner fields the camera answers";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Shutter { verbose: bool },
    Probe,
}

pub fn parse(args: &[&str]) -> Option<Command> {
    match args {
        ["shutter"] => Some(Command::Shutter { verbose: false }),
        ["shutter", "--verbose"] => Some(Command::Shutter { verbose: true }),
        ["probe"] => Some(Command::Probe),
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
        assert_eq!(parse(&["probe"]), Some(Command::Probe));
        assert_eq!(parse(&["photos"]), None);
    }
}
