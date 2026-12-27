//! Runs ffmpeg to its end, or ends it early when the user cancels: a long recording can take minutes.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// How long a cancel may go unnoticed.
const LOOK: Duration = Duration::from_millis(50);

/// What ffmpeg said (on stderr) and how it ended, or `None` when `cancel` ended it.
pub fn run(command: &mut Command, cancel: &AtomicBool) -> io::Result<Option<(ExitStatus, String)>> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    let mut stderr = child.stderr.take().expect("it's piped");
    // Read all along: ffmpeg stops when nobody empties a full pipe.
    let reader = thread::spawn(move || {
        let mut said = Vec::new();
        let _ = stderr.read_to_end(&mut said);
        said
    });
    let status = loop {
        if let Some(status) = wait(&mut child, LOOK)? {
            break Some(status);
        }
        if cancel.load(Ordering::Relaxed) {
            child.kill()?;
            child.wait()?;
            break None;
        }
    };
    let said = reader.join().unwrap_or_default();
    Ok(status.map(|status| (status, String::from_utf8_lossy(&said).into_owned())))
}

/// Waits for the end, but no longer than `time`.
#[cfg(windows)]
fn wait(child: &mut Child, time: Duration) -> io::Result<Option<ExitStatus>> {
    use std::os::windows::io::AsRawHandle;
    // Safety: the handle belongs to `child`, which outlives the call.
    unsafe {
        windows_sys::Win32::System::Threading::WaitForSingleObject(child.as_raw_handle(), time.as_millis() as u32);
    }
    child.try_wait()
}

#[cfg(not(windows))]
fn wait(child: &mut Child, time: Duration) -> io::Result<Option<ExitStatus>> {
    let end = std::time::Instant::now() + time;
    loop {
        let status = child.try_wait()?;
        if status.is_some() || std::time::Instant::now() >= end {
            return Ok(status);
        }
        thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any program that takes a while will do.
    fn slow() -> Command {
        let (program, args): (_, &[&str]) =
            if cfg!(windows) { ("ping", &["-n", "30", "127.0.0.1"]) } else { ("sleep", &["30"]) };
        let mut command = Command::new(program);
        command.args(args);
        command
    }

    #[test]
    fn cancelling_ends_a_running_program() {
        let cancel = AtomicBool::new(true);
        let start = std::time::Instant::now();
        assert!(run(&mut slow(), &cancel).unwrap().is_none());
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
