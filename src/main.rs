#![forbid(unsafe_code)]

mod mcp;

use agri_pesticide_gate::{Candidate, Decision, Register, fixture};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::process::ExitCode;

const MAX_BYTES: u64 = 65536;

fn today() -> Date {
    TimeZone::UTC.to_datetime(Timestamp::now()).date()
}

fn check(db: &Register) -> io::Result<()> {
    let mut input = Vec::new();
    io::stdin().take(MAX_BYTES + 1).read_to_end(&mut input)?;
    let result = match serde_json::from_slice::<Candidate>(&input) {
        Ok(candidate) if input.len() <= MAX_BYTES as usize => db.evaluate(&candidate, today()),
        _ => Decision::Blocked,
    };
    writeln!(io::stdout(), "{}", serde_json::json!(result))
}

fn serve(db: &Register) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    let mut server = mcp::Server::default();
    loop {
        line.clear();
        let n = input
            .by_ref()
            .take(MAX_BYTES + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        let reply = if n > MAX_BYTES as usize {
            if !line.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            Some(mcp::invalid_request())
        } else {
            server.handle(&line, db, today())
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [command, path] = args.as_slice() else {
        return Err("usage".into());
    };
    let path = Path::new(path);
    match command.to_str() {
        Some("fixture") => fixture(path)?,
        Some("check") => check(&Register::read(path)?)?,
        Some("serve") => serve(&Register::read(path)?)?,
        _ => return Err("command".into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    if run().is_err() {
        eprintln!(
            "Cannot complete request. Usage: agri-pesticide-gate fixture|check|serve DATABASE"
        );
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
