use std::io::Read;
use std::path::Path;
use std::process::{Child, ExitStatus};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use subspace_core::http::Error;

use super::{Checkout, environment, failed};

pub(super) mod platform;
#[cfg(test)]
mod tests;

const STDOUT_BYTES: u64 = 4 * 1024 * 1024;
const STDERR_BYTES: u64 = 64 * 1024;
const POLL: Duration = Duration::from_millis(10);
type Pipe = Receiver<Result<Vec<u8>, Error>>;

pub(super) fn configure(command: &mut std::process::Command) {
    platform::configure(command);
}

pub(super) struct Git<'a> {
    tool: &'a Path,
    request: &'a Checkout<'a>,
    deadline: Instant,
}

impl<'a> Git<'a> {
    pub(super) fn new(tool: &'a Path, request: &'a Checkout<'a>, deadline: Instant) -> Self {
        Self {
            tool,
            request,
            deadline,
        }
    }

    pub(super) fn run(&self, arguments: &[&str]) -> Result<Vec<u8>, Error> {
        run_command(
            environment::command(self.tool, self.request, arguments),
            self.deadline,
        )
    }
}

fn run_command(mut command: std::process::Command, deadline: Instant) -> Result<Vec<u8>, Error> {
    if Instant::now() >= deadline {
        return Err(failed());
    }
    platform::configure(&mut command);
    let mut child = command.spawn().map_err(|_| failed())?;
    let result = capture(&mut child, deadline);
    // Kill and reap on every path, including pipe setup failure and deadlines.
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn capture(child: &mut Child, deadline: Instant) -> Result<Vec<u8>, Error> {
    if Instant::now() >= deadline {
        return Err(failed());
    }
    let _tree = platform::Tree::attach(child)?;
    let stdout = reader(child.stdout.take().ok_or_else(failed)?, STDOUT_BYTES);
    let stderr = reader(child.stderr.take().ok_or_else(failed)?, STDERR_BYTES);
    let output = wait(child, stdout, stderr, deadline)?;
    checked(output)
}

fn reader(pipe: impl Read + Send + 'static, max: u64) -> Pipe {
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = pipe.take(max + 1).read_to_end(&mut bytes);
        let result = match result {
            Ok(_) if bytes.len() as u64 <= max => Ok(bytes),
            _ => Err(failed()),
        };
        let _ = sender.send(result);
    });
    receiver
}

struct Captured {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn wait(
    child: &mut Child,
    stdout: Pipe,
    stderr: Pipe,
    deadline: Instant,
) -> Result<Captured, Error> {
    let (mut out, mut err, mut status) = (None, None, None);
    loop {
        poll_pipe(&stdout, &mut out)?;
        poll_pipe(&stderr, &mut err)?;
        status = child.try_wait().map_err(|_| failed())?.or(status);
        if status.is_some() && out.is_some() && err.is_some() {
            return Ok(Captured {
                status: status.ok_or_else(failed)?,
                stdout: out.ok_or_else(failed)?,
                stderr: err.ok_or_else(failed)?,
            });
        }
        if Instant::now() >= deadline {
            return Err(failed());
        }
        thread::sleep(POLL);
    }
}

fn poll_pipe(pipe: &Pipe, result: &mut Option<Vec<u8>>) -> Result<(), Error> {
    if result.is_some() {
        return Ok(());
    }
    match pipe.try_recv() {
        Ok(bytes) => {
            *result = Some(bytes?);
            Ok(())
        }
        Err(TryRecvError::Empty) => Ok(()),
        Err(TryRecvError::Disconnected) => Err(failed()),
    }
}

fn checked(output: Captured) -> Result<Vec<u8>, Error> {
    let warning = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    if !output.status.success()
        || warning.contains("filtering not recognized")
        || warning.contains("does not support filter")
        || warning.contains("filtering is not supported")
    {
        return Err(failed());
    }
    Ok(output.stdout)
}
