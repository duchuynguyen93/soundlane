//! Output sink: every line goes to stdout and to `soundlane-probe-<time>.txt` next to the exe.

use std::fs::File;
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
    pub fn create() -> Self {
        let name = format!("soundlane-probe-{}.txt", timestamp(now_secs()));
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let path = dir.join(name);
        match File::create(&path) {
            Ok(file) => Self {
                file: Some(file),
                path: Some(path),
            },
            Err(e) => {
                eprintln_warn(&format!("cannot write report {}: {e}", path.display()));
                Self {
                    file: None,
                    path: None,
                }
            }
        }
    }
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

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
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
    use super::timestamp;

    #[test]
    fn timestamps_are_utc_civil_time() {
        assert_eq!(timestamp(0), "19700101-000000");
        assert_eq!(timestamp(1_700_000_000), "20231114-221320");
        assert_eq!(timestamp(1_709_164_800), "20240229-000000"); // leap day
    }
}
