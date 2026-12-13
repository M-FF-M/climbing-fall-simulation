//! Local native host. The resolved JSON supplies the complete initial state.
mod capture;
mod recording;
mod service;

use recording::Recording;
use std::{
    env, fs,
    io::BufWriter,
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const USAGE: &str = "Usage: fall run SCENARIO.json --output RESULT.fallcap [--stop-at SECONDS]\n       fall serve [--port PORT] [--site-dir DIRECTORY]\nFor fall run, Ctrl+C saves the accepted frames. The output path must be new.";

fn execute() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let cmd = args.next().ok_or(USAGE)?;
    if cmd == "--help" || cmd == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    if cmd == "serve" {
        return service::serve(args);
    }
    if cmd != "run" {
        return Err(USAGE.into());
    }
    let source = PathBuf::from(args.next().ok_or(USAGE)?);
    if source.as_os_str() == "--help" || source.as_os_str() == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    let mut dest = None;
    let mut stop = None;
    while let Some(flag) = args.next() {
        if flag == "--output" && dest.is_none() {
            dest = Some(PathBuf::from(args.next().ok_or(USAGE)?));
        } else if flag == "--stop-at" && stop.is_none() {
            stop = Some(
                args.next()
                    .and_then(|v| v.to_str()?.parse::<f64>().ok())
                    .ok_or("expected seconds after --stop-at")?,
            );
        } else {
            return Err(USAGE.into());
        }
    }
    let dest = dest.ok_or(USAGE)?;
    if fs::symlink_metadata(&dest).is_ok() {
        return Err(format!("output already exists: {}", dest.display()));
    }
    let bytes = fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    let cancel = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&cancel);
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed)).map_err(|e| e.to_string())?;
    let capture = Recording::start(&bytes, stop)?.finish(&cancel, |_, _| {})?;
    let status = capture.manifest["run"].clone();
    // Exclusive creation also protects the input and concurrent invocations.
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|e| format!("{}: {e}", dest.display()))?;
    if let Err(e) = capture.write(&mut BufWriter::new(file)) {
        let _ = fs::remove_file(&dest);
        return Err(format!("could not write {}: {e}", dest.display()));
    }
    println!(
        "{} at {} s, saved {}",
        status["outcome"].as_str().unwrap(),
        status["lastSolverTime_s"],
        dest.display()
    );
    if let Some(reason) = status["reason"].as_str() {
        return Err(reason.into());
    }
    Ok(())
}

fn main() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
