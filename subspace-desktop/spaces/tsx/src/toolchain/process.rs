//! Running nsh: waiting for it within the time limit, and reading what it
//! says as plain text.

use std::io::Read as _;
use std::time::{Duration, Instant};

use super::{LOG_MAX, Outcome, RUN_LIMIT};

/// How often a run is checked for its end.
const POLL: Duration = Duration::from_millis(50);
/// The bytes read from a stream at a time.
const CHUNK_BYTES: usize = 8192;

pub(super) fn failed(output: String) -> Outcome {
    Outcome {
        passed: false,
        output,
    }
}

/// Waits for `child`, stopping it after [`RUN_LIMIT`]. Its output is
/// drained as it comes, so a full pipe never stops it.
pub(super) fn wait(mut child: std::process::Child) -> Outcome {
    let readers: Vec<_> = [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|stream| std::thread::spawn(move || drain(stream)))
    .collect();
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() > RUN_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(_) => break None,
        }
    };
    let output: String = readers
        .into_iter()
        .filter_map(|reader| reader.join().ok())
        .collect();
    let output = plain(&output);
    match status {
        Some(status) => Outcome {
            passed: status.success(),
            output,
        },
        None => failed(format!(
            "{output}\nnsh took longer than {} s and was stopped.",
            RUN_LIMIT.as_secs()
        )),
    }
}

/// Everything `stream` says, keeping at most [`LOG_MAX`] bytes.
fn drain(mut stream: Box<dyn std::io::Read + Send>) -> String {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; CHUNK_BYTES];
    while let Ok(read) = stream.read(&mut chunk) {
        if read == 0 {
            break;
        }
        if bytes.len() < LOG_MAX {
            bytes.extend_from_slice(&chunk[..read]);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `text` without terminal colour codes.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
