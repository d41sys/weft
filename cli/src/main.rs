//! `weft` command-line tool (`new`, `dev`, `snap`, `check`).

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    weft_cli::main_entry()
}
