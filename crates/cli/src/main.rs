mod args;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use args::{Command, USAGE};
use canon_ptp::usb::UsbTransport;
use canon_ptp::{Error, Probe, ShutterReport, probe, read_shutter_count};

static CANCEL: AtomicBool = AtomicBool::new(false);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(command) = args::parse(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    // Do not exit at once on Ctrl-C: restore the camera mode first
    if let Err(e) = ctrlc::set_handler(|| CANCEL.store(true, Ordering::SeqCst)) {
        eprintln!("Cannot set up the interrupt handler: {e}");
        return ExitCode::FAILURE;
    }

    let result = match command {
        Command::Shutter { verbose } => UsbTransport::open()
            .and_then(|t| read_shutter_count(t, &CANCEL))
            .map(|report| print_report(&report, verbose)),
        Command::Probe => UsbTransport::open()
            .and_then(|t| probe(t, &CANCEL, &OWNER_PROPS.map(|(prop, _)| prop)))
            .map(|answers| print_probe(&answers)),
    };
    result.unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        if let Some(help) = help_for(&e) {
            eprintln!("\n{help}");
        }
        ExitCode::FAILURE
    })
}

/// Candidates for the fields a photographer can name themselves by
const OWNER_PROPS: [(u32, &str); 3] = [
    (0xD115, "Owner name"),
    (0xD1D0, "Artist"),
    (0xD1D1, "Copyright"),
];

/// Says which fields answered. Their values are not shown.
fn print_probe(answers: &[(u32, Probe)]) -> ExitCode {
    for (&(prop, answer), (_, name)) in answers.iter().zip(OWNER_PROPS) {
        let answer = match answer {
            Probe::Reported(length) => format!("reported, {length} bytes"),
            Probe::Silent => "no value".into(),
            Probe::Refused(code) => format!("refused (0x{code:04X})"),
        };
        println!("{name} (0x{prop:04X}): {answer}");
    }
    ExitCode::SUCCESS
}

fn print_report(report: &ShutterReport, verbose: bool) -> ExitCode {
    println!("Model: {}", report.model);
    if let Some(firmware) = &report.firmware {
        println!("Firmware: {firmware}");
    }
    if let Some(battery) = report.battery {
        println!("Battery: {battery}");
    }
    if let Some(lens) = &report.lens {
        println!("Lens: {lens}");
    }
    if let Some(storage) = report.storage {
        println!(
            "Card space: {} of {} bytes free",
            storage.free, storage.total
        );
    }
    match report.count {
        Some(count) => println!("Shutter count: {count}"),
        None => println!("Shutter count: not available"),
    }
    if verbose || report.count.is_none() {
        let raw = report.raw.as_ref().map(|r| hex(r));
        println!("0xD1AC raw data: {}", raw.as_deref().unwrap_or("none"));
        let props: Vec<String> = report
            .seen_props
            .iter()
            .map(|p| format!("{p:04X}"))
            .collect();
        println!(
            "Reported property codes ({}): {}",
            props.len(),
            props.join(" ")
        );
    }
    if let Some(e) = &report.restore_error {
        eprintln!(
            "Warning: could not restore the camera mode ({e}). Turn the camera off and on again."
        );
        return ExitCode::FAILURE;
    }
    if report.count.is_some() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn help_for(e: &Error) -> Option<&'static str> {
    match e {
        Error::NoCamera => Some(
            "Please check that:\n\
             - the camera is turned on\n\
             - it is connected directly to the Mac with a USB data cable\n\
             - it is not asleep due to auto power off (half-press the shutter button)",
        ),
        Error::Busy(_) => Some(
            "Try the following in order:\n\
             1. Quit Photos, Image Capture, EOS Utility and similar apps\n\
             2. Turn the camera off and on again, then run the command again\n\
             If the problem remains, the macOS ptpcameradaemon may be using the camera.",
        ),
        _ => None,
    }
}
