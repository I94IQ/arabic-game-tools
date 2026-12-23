use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use arfix::{fix, Options};

const HELP: &str = "arfix - prepare Arabic text for games without right-to-left support

Usage: arfix [--wrap N] [--strip-tashkeel] [TEXT]

Without TEXT, reads standard input and converts it line by line.";

fn main() -> ExitCode {
    let mut options = Options::default();
    let mut text = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--strip-tashkeel" => options.strip_tashkeel = true,
            "--wrap" => match args.next().and_then(|v| v.parse().ok()) {
                Some(n) if n > 0 => options.wrap = Some(n),
                _ => {
                    eprintln!("--wrap needs a positive number");
                    return ExitCode::FAILURE;
                }
            },
            _ => text.push(arg),
        }
    }
    match run(&options, &text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("arfix: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options, text: &[String]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    if !text.is_empty() {
        return writeln!(out, "{}", fix(&text.join(" "), options));
    }
    for line in io::stdin().lock().lines() {
        writeln!(out, "{}", fix(&line?, options))?;
    }
    Ok(())
}
