use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [rows, path] = args.as_slice() else {
        eprintln!("usage: sample ROWS OUT.fits");
        return ExitCode::FAILURE;
    };

    let Ok(rows) = rows.replace('_', "").parse::<usize>() else {
        eprintln!("sample: ROWS must be a whole number, got {rows}");
        return ExitCode::FAILURE;
    };

    let path = PathBuf::from(path);
    let bytes = skytable_core::sample::gaia_fits(rows, 1);

    if let Err(e) = std::fs::write(&path, bytes) {
        eprintln!("sample: {}: {e}", path.display());
        return ExitCode::FAILURE;
    }

    println!("{rows} rows written to {}", path.display());
    ExitCode::SUCCESS
}
