//! Output sink: every line goes to stdout and to `soundlane-probe-<time>-<command>.txt` next to the exe.

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;

pub trait Sink {
    fn line(&mut self, text: &str);
}

/// Prints and appends to the report file, flushing each line so Ctrl+C in `watch` loses nothing.
pub struct Report {
    file: Option<File>,
    pub path: Option<PathBuf>,
}

impl Report {
    /// Creates `soundlane-probe-<date>-<time>-<ms>-<command>.txt` next to the exe. Files are made
    /// with `create_new`, so two probes never overwrite each other's report.
    pub fn create(command: &str) -> Self {
        let (secs, millis) = now_parts();
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let mut last_err = None;
        for n in 0..100u32 {
            let path = dir.join(report_name(secs, millis, command, n));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return Self {
                        file: Some(file),
                        path: Some(path),
                    };
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => {
                    last_err = Some((path, e));
                    break;
                }
            }
        }
        if let Some((path, e)) = last_err {
            eprintln_warn(&format!("cannot write report {}: {e}", path.display()));
        }
        Self {
            file: None,
            path: None,
        }
    }
}

/// `soundlane-probe-20261218-104030-123-route.txt`; `n > 0` adds `-<n>` before the extension
/// (two probes started in the same millisecond).
pub fn report_name(secs: u64, millis: u32, command: &str, n: u32) -> String {
    let cmd: String = command
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let cmd = if cmd.is_empty() {
        "help".to_string()
    } else {
        cmd
    };
    let suffix = if n == 0 {
        String::new()
    } else {
        format!("-{n}")
    };
    format!(
        "soundlane-probe-{}-{millis:03}-{cmd}{suffix}.txt",
        timestamp(secs)
    )
}

#[allow(
    clippy::print_stderr,
    reason = "a CLI reports its own problems on stderr"
)]
fn eprintln_warn(text: &str) {
    eprintln!("warning: {text}");
}

impl Sink for Report {
    #[allow(clippy::print_stdout, reason = "a CLI prints its results")]
    fn line(&mut self, text: &str) {
        println!("{text}");
        if let Some(f) = &mut self.file {
            let _ = writeln!(f, "{text}");
            let _ = f.flush();
        }
    }
}

/// Collects lines in memory (tests).
#[cfg(test)]
#[derive(Default)]
pub struct VecSink(pub Vec<String>);

#[cfg(test)]
impl Sink for VecSink {
    fn line(&mut self, text: &str) {
        self.0.push(text.to_string());
    }
}

fn now_parts() -> (u64, u32) {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or((0, 0), |d| (d.as_secs(), d.subsec_millis()))
}

/// `YYYYMMDD-HHMMSS` in UTC (civil-from-days, Howard Hinnant's algorithm).
pub fn timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::{report_name, timestamp};

    #[test]
    fn report_names_carry_millis_and_command() {
        assert_eq!(
            report_name(1_700_000_000, 7, "route", 0),
            "soundlane-probe-20231114-221320-007-route.txt"
        );
        assert_eq!(
            report_name(1_700_000_000, 123, "reset-all", 2),
            "soundlane-probe-20231114-221320-123-reset-all-2.txt"
        );
        assert!(report_name(0, 0, "../x", 0).ends_with("-___x.txt"));
        assert!(report_name(0, 0, "", 0).ends_with("-help.txt"));
    }

    #[test]
    fn timestamps_are_utc_civil_time() {
        assert_eq!(timestamp(0), "19700101-000000");
        assert_eq!(timestamp(1_700_000_000), "20231114-221320");
        assert_eq!(timestamp(1_709_164_800), "20240229-000000"); // leap day
    }
}
