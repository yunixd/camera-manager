use std::path::PathBuf;

pub const USAGE: &str = "Usage:
  camera-cli shutter [--verbose]
  camera-cli photos [--exif]
  camera-cli exif FILE...";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Shutter { verbose: bool },
    Photos { exif: bool },
    Exif { files: Vec<PathBuf> },
}

pub fn parse(args: &[&str]) -> Option<Command> {
    match args {
        ["shutter"] => Some(Command::Shutter { verbose: false }),
        ["shutter", "--verbose"] => Some(Command::Shutter { verbose: true }),
        ["photos"] => Some(Command::Photos { exif: false }),
        ["photos", "--exif"] => Some(Command::Photos { exif: true }),
        ["exif", files @ ..] if !files.is_empty() => Some(Command::Exif {
            files: files.iter().map(PathBuf::from).collect(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_options() {
        assert_eq!(
            parse(&["photos", "--exif"]),
            Some(Command::Photos { exif: true })
        );
        assert_eq!(parse(&["photos", "--thumbs", "t"]), None);
    }
}
