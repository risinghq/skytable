use std::path::PathBuf;
use std::process::ExitCode;

use skytable_core::sample::{self, fits_plus};

const USAGE: &str = "usage: sample gaia|galaxies ROWS OUT.fits [--overflow]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let overflow = args.iter().any(|a| a == "--overflow");
    let args: Vec<&String> = args.iter().filter(|a| *a != "--overflow").collect();

    let [kind, rows, path] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

    let Ok(rows) = rows.replace('_', "").parse::<usize>() else {
        eprintln!("sample: ROWS must be a whole number, got {rows}");
        return ExitCode::FAILURE;
    };

    let columns = match kind.as_str() {
        "gaia" => sample::gaia(rows, 1),
        "galaxies" => sample::galaxies(rows, 1),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let status = if overflow { "OVERFLOW" } else { "OK" };

    let path = PathBuf::from(path);
    let bytes = fits_plus(&columns, &[("QUERY_STATUS", status)]);

    if let Err(e) = std::fs::write(&path, bytes) {
        eprintln!("sample: {}: {e}", path.display());
        return ExitCode::FAILURE;
    }

    println!("{rows} {kind} rows written to {}", path.display());
    ExitCode::SUCCESS
}
