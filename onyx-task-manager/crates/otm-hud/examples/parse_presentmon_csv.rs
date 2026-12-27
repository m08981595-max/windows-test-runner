//! CI diagnostic: feed a real PresentMon capture file through the actual
//! `PresentMonParser` and report what it made of it.
//!
//! Usage: `cargo run -p otm-hud --example parse_presentmon_csv -- <file.csv>`
//! Exit 0 when a valid PresentMon header was found (data rows may be 0 —
//! that is reported, not hidden); exit 2 when no header was found, exit 1
//! on usage / IO errors. This proves parser behaviour on real output; it
//! never invents frames.

use otm_hud::PresentMonParser;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: parse_presentmon_csv <presentmon-capture.csv>");
        return ExitCode::from(1);
    };
    // PresentMon's redirected stdout is not guaranteed UTF-8 (observed on
    // the Windows runner 2026-12-27: capture file was not valid UTF-8).
    // Decode UTF-16LE when it looks like it, otherwise lossy UTF-8; the
    // header/frame detection below then judges the real content.
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(1);
        }
    };
    println!("file_bytes: {}", bytes.len());
    let text = if bytes.starts_with(&[0xFF, 0xFE])
        || (bytes.len() > 100 && bytes[1..100].iter().step_by(2).filter(|b| **b == 0).count() > 40)
    {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let mut parser: Option<PresentMonParser> = None;
    let mut total_lines = 0usize;
    let mut data_lines = 0usize;
    let mut parsed = 0usize;
    let mut first: Vec<String> = Vec::new();
    for line in text.lines() {
        total_lines += 1;
        if let Some(p) = PresentMonParser::from_header(line) {
            parser = Some(p);
            continue;
        }
        if let Some(p) = &parser {
            if line.trim().is_empty() {
                continue;
            }
            data_lines += 1;
            if let Some(ev) = p.parse_line(line) {
                parsed += 1;
                if first.len() < 3 {
                    first.push(format!(
                        "{} pid={:?} frame_time_ms={:.3}",
                        ev.process_name, ev.pid, ev.frame_time_ms
                    ));
                }
            }
        }
    }
    println!("file: {path}");
    println!("total_lines: {total_lines}");
    println!("header_found: {}", parser.is_some());
    println!("data_lines_after_header: {data_lines}");
    println!("frames_parsed: {parsed}");
    for line in &first {
        println!("sample: {line}");
    }
    if parser.is_some() {
        ExitCode::SUCCESS
    } else {
        eprintln!("no PresentMon CSV header (MsBetweenPresents) found in {path}");
        ExitCode::from(2)
    }
}
