//! soundlane-probe: verifies the per-app routing mechanism on a real Windows 11 PC (gate G0).
//! On other systems it only says it is unsupported.

mod commands;
mod report;

use std::io::{BufRead as _, Write as _};
use std::process::ExitCode;
use std::time::Duration;

use report::{Report, Sink};

const USAGE: &str = "\
soundlane-probe <command>
  list                              devices, sessions, persisted routes
  route <exe> <device>              route every process of <exe> to the device
                                    (<device>: name substring, any case, or exact device id)
  reset <exe>                       send <exe> back to the system default
  reset-all [--yes]                 clear every per-app route on this PC
                                    (asks first; --yes skips the question)
  selfcheck                         check the policy factory (used by CI)
  watch                             print process/session changes every second (Ctrl+C stops)";

// Copied from duchuynguyen93/luma @a90b653 (MIT) `crates/probe/src/main.rs`.
fn confirm(question: &str) -> bool {
    #[allow(clippy::print_stdout, reason = "a CLI asks its question")]
    {
        print!("{question} [y/N] ");
    }
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    // End of input or an error counts as "no".
    std::io::stdin().lock().read_line(&mut line).is_ok() && matches!(line.trim(), "y" | "Y" | "yes")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !cfg!(windows) {
        #[allow(clippy::print_stdout, reason = "a CLI prints its results")]
        {
            println!("unsupported: soundlane-probe needs Windows 11");
        }
        return ExitCode::SUCCESS;
    }
    let mut report = Report::create(args.first().map_or("help", String::as_str));
    // First thing, so a `watch` stopped with Ctrl+C still shows where its report is.
    match &report.path {
        Some(p) => report.line(&format!("report: {}", p.display())),
        None => report.line("report: (could not create the report file)"),
    }
    report.line(&format!(
        "soundlane-probe {} | {}",
        env!("CARGO_PKG_VERSION"),
        args.join(" ")
    ));
    report.line(&format!(
        "windows build: {}",
        soundlane_platform::sysinfo::windows_build()
            .map_or_else(|| "unknown".to_string(), |b| b.to_string())
    ));
    report.line(&format!(
        "probe elevated (administrator): {}",
        match soundlane_platform::sysinfo::is_elevated() {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        }
    ));
    let code = run(&args, &mut report);
    if let Some(p) = &report.path {
        report.line(&format!("report: {}", p.display()));
    }
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

fn run(args: &[String], out: &mut Report) -> i32 {
    use soundlane_platform::{WinAudio, WinProcesses};

    /// The two Windows halves behind one value, so the commands can take a single system.
    struct Win {
        audio: WinAudio,
        procs: WinProcesses,
    }
    impl soundlane_platform::AudioSystem for Win {
        fn devices(&mut self) -> Result<Vec<soundlane_core::Device>, soundlane_core::BackendError> {
            self.audio.devices()
        }
        fn sessions(
            &mut self,
        ) -> Result<Vec<soundlane_core::SessionInfo>, soundlane_core::BackendError> {
            self.audio.sessions()
        }
        fn persisted(&mut self, pid: u32) -> Result<Option<String>, soundlane_core::BackendError> {
            self.audio.persisted(pid)
        }
        fn persisted_raw(
            &mut self,
            pid: u32,
            role: soundlane_platform::Role,
        ) -> Result<Option<String>, soundlane_core::BackendError> {
            self.audio.persisted_raw(pid, role)
        }
        fn set_app_device(
            &mut self,
            pid: u32,
            d: Option<&str>,
        ) -> Result<(), soundlane_core::BackendError> {
            self.audio.set_app_device(pid, d)
        }
        fn set_volume(&mut self, pid: u32, v: f32) -> Result<(), soundlane_core::BackendError> {
            self.audio.set_volume(pid, v)
        }
        fn set_mute(&mut self, pid: u32, m: bool) -> Result<(), soundlane_core::BackendError> {
            self.audio.set_mute(pid, m)
        }
        fn set_system_default(&mut self, id: &str) -> Result<(), soundlane_core::BackendError> {
            self.audio.set_system_default(id)
        }
        fn clear_all_app_devices(&mut self) -> Result<(), soundlane_core::BackendError> {
            self.audio.clear_all_app_devices()
        }
    }
    impl soundlane_platform::Processes for Win {
        fn snapshot(
            &mut self,
        ) -> Result<Vec<soundlane_core::ProcInfo>, soundlane_core::BackendError> {
            self.procs.snapshot()
        }
    }

    let mut sys = Win {
        audio: WinAudio::new(),
        procs: WinProcesses::new(),
    };
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["list"] => commands::list(&mut sys, out),
        ["route", exe, device] => commands::route(&mut sys, exe, device, out),
        ["reset", exe] => commands::reset(&mut sys, exe, out),
        ["reset-all"] => commands::reset_all(&mut sys, false, &mut confirm, out),
        ["reset-all", "--yes"] => commands::reset_all(&mut sys, true, &mut confirm, out),
        ["selfcheck"] => {
            let probe = sys.audio.policy_probe(std::process::id());
            commands::selfcheck(&mut sys, &probe, out)
        }
        ["watch"] => commands::watch(&mut sys, out, None, Duration::from_secs(1)),
        _ => {
            for l in USAGE.lines() {
                out.line(l);
            }
            commands::EXIT_USAGE
        }
    }
}
