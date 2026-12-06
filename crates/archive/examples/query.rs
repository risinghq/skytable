use std::path::PathBuf;
use std::process::ExitCode;

use skytable_archive::{Cancel, Client, Query};
use skytable_core::fits;

const USAGE: &str = "usage: query <ADQL> <output.fits> [row limit]";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(adql), Some(path)) = (args.next(), args.next()) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let Ok(limit) = args.next().map_or(Ok(2000), |limit| limit.parse()) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

    let path = PathBuf::from(path);
    let fetched = match Client::gaia().run(&Query::new(adql, limit), &path, &Cancel::new()) {
        Ok(fetched) => fetched,
        Err(error) => {
            eprintln!("error: {error}");
            eprintln!("{error:?}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "saved {} rows to {}, truncated: {}",
        fetched.rows,
        path.display(),
        fetched.truncated
    );

    match fits::read_path(&path) {
        Ok(fits::Document { table, .. }) => {
            let names: Vec<&str> = table.columns().iter().map(|c| c.name.as_str()).collect();
            println!("skytable reads {} rows: {}", table.rows(), names.join(", "));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("skytable cannot read the result: {error}");
            ExitCode::FAILURE
        }
    }
}
