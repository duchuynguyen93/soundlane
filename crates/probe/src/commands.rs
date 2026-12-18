//! The probe commands, generic over the audio/process traits so they run against the mock too.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use soundlane_core::{AppKey, BackendError, Device, ProcInfo, SessionInfo};
use soundlane_platform::{AudioSystem, PolicyProbe, Processes};

use crate::report::Sink;

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAIL: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NOT_RUNNING: i32 = 3;

/// HRESULTs that mean the interface itself is missing: never acceptable.
const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
const E_POINTER: i32 = 0x8000_4003_u32 as i32;

fn describe(e: &BackendError) -> String {
    e.to_string()
}

fn hresult_text(r: &Result<(), BackendError>) -> String {
    match r {
        Ok(()) => "OK (HRESULT 0x00000000)".to_string(),
        Err(e) => format!("FAILED: {}", describe(e)),
    }
}

/// `vlc` and `VLC.exe` both mean `vlc.exe`.
pub fn app_key_of(arg: &str) -> AppKey {
    let k = AppKey::new(arg);
    if k.as_str().ends_with(".exe") {
        k
    } else {
        AppKey::new(&format!("{}.exe", k.as_str()))
    }
}

fn device_name<'a>(devices: &'a [Device], id: &str) -> &'a str {
    devices
        .iter()
        .find(|d| d.id == id)
        .map_or("(unknown device)", |d| d.name.as_str())
}

fn print_devices(devices: &[Device], out: &mut dyn Sink) {
    out.line("Devices:");
    if devices.is_empty() {
        out.line("  (none)");
    }
    for d in devices {
        out.line(&format!(
            "  {}  \"{}\"  present={} default={}",
            d.id, d.name, d.present, d.is_default
        ));
    }
}

pub fn list<S: AudioSystem + Processes>(sys: &mut S, out: &mut dyn Sink) -> i32 {
    let mut code = EXIT_OK;
    let devices = match sys.devices() {
        Ok(d) => d,
        Err(e) => {
            out.line(&format!("devices: {}", describe(&e)));
            code = EXIT_FAIL;
            Vec::new()
        }
    };
    print_devices(&devices, out);

    let sessions = match sys.sessions() {
        Ok(s) => s,
        Err(e) => {
            out.line(&format!("sessions: {}", describe(&e)));
            code = EXIT_FAIL;
            Vec::new()
        }
    };
    out.line("Sessions (pid, exe, device, volume, persisted route):");
    if sessions.is_empty() {
        out.line("  (none)");
    }
    for s in &sessions {
        let persisted = match sys.persisted(s.pid) {
            Ok(Some(id)) => format!("-> \"{}\"", device_name(&devices, &id)),
            Ok(None) => "-> system default".to_string(),
            Err(e) => format!("persisted: {}", describe(&e)),
        };
        out.line(&format!(
            "  pid {}  {}  on \"{}\"  vol {:.0}%{}  {persisted}",
            s.pid,
            s.app,
            device_name(&devices, &s.device_id),
            s.volume * 100.0,
            if s.muted { " muted" } else { "" },
        ));
    }

    // Routes of processes without a session right now: only those that have one.
    let with_session: HashSet<u32> = sessions.iter().map(|s| s.pid).collect();
    if let Ok(procs) = sys.snapshot() {
        let mut extra = Vec::new();
        for p in procs.iter().filter(|p| !with_session.contains(&p.pid)) {
            if let Ok(Some(id)) = sys.persisted(p.pid) {
                extra.push(format!(
                    "  pid {}  {}  -> \"{}\"",
                    p.pid,
                    p.app,
                    device_name(&devices, &id)
                ));
            }
        }
        out.line("Other processes with a route:");
        if extra.is_empty() {
            out.line("  (none)");
        }
        for l in extra {
            out.line(&l);
        }
    }
    code
}

fn pids_of<S: Processes>(sys: &mut S, app: &AppKey) -> Result<Vec<u32>, BackendError> {
    Ok(sys
        .snapshot()?
        .into_iter()
        .filter(|p| &p.app == app)
        .map(|p| p.pid)
        .collect())
}

pub fn route<S: AudioSystem + Processes>(
    sys: &mut S,
    exe: &str,
    needle: &str,
    out: &mut dyn Sink,
) -> i32 {
    let app = app_key_of(exe);
    let devices = match sys.devices() {
        Ok(d) => d,
        Err(e) => {
            out.line(&format!("devices: {}", describe(&e)));
            return EXIT_FAIL;
        }
    };
    let needle_lc = needle.to_lowercase();
    let hits: Vec<&Device> = devices
        .iter()
        .filter(|d| d.present && d.name.to_lowercase().contains(&needle_lc))
        .collect();
    let device = match hits.as_slice() {
        [one] => *one,
        [] => {
            out.line(&format!("No present device name contains \"{needle}\"."));
            print_devices(&devices, out);
            return EXIT_USAGE;
        }
        many => {
            out.line(&format!(
                "\"{needle}\" matches {} devices, be more specific:",
                many.len()
            ));
            print_devices(&devices, out);
            return EXIT_USAGE;
        }
    };
    let pids = match pids_of(sys, &app) {
        Ok(p) => p,
        Err(e) => {
            out.line(&format!("processes: {}", describe(&e)));
            return EXIT_FAIL;
        }
    };
    if pids.is_empty() {
        out.line(&format!("{app} is not running."));
        return EXIT_NOT_RUNNING;
    }
    out.line(&format!(
        "Routing {app} to \"{}\" ({})",
        device.name, device.id
    ));
    let mut code = EXIT_OK;
    for pid in pids {
        let r = sys.set_app_device(pid, Some(&device.id));
        out.line(&format!("  pid {pid}: set {}", hresult_text(&r)));
        if r.is_err() {
            code = EXIT_FAIL;
        }
        match sys.persisted(pid) {
            Ok(now) => out.line(&format!(
                "  pid {pid}: persisted now {}",
                now.map_or_else(
                    || "(system default)".to_string(),
                    |id| format!("\"{}\"", device_name(&devices, &id))
                )
            )),
            Err(e) => out.line(&format!("  pid {pid}: get {}", describe(&e))),
        }
    }
    code
}

pub fn reset<S: AudioSystem + Processes>(sys: &mut S, exe: &str, out: &mut dyn Sink) -> i32 {
    let app = app_key_of(exe);
    let pids = match pids_of(sys, &app) {
        Ok(p) => p,
        Err(e) => {
            out.line(&format!("processes: {}", describe(&e)));
            return EXIT_FAIL;
        }
    };
    if pids.is_empty() {
        out.line(&format!("{app} is not running."));
        return EXIT_NOT_RUNNING;
    }
    let mut code = EXIT_OK;
    for pid in pids {
        let r = sys.set_app_device(pid, None);
        out.line(&format!("  pid {pid}: reset {}", hresult_text(&r)));
        if r.is_err() {
            code = EXIT_FAIL;
        }
    }
    code
}

pub fn reset_all<S: AudioSystem>(sys: &mut S, out: &mut dyn Sink) -> i32 {
    let r = sys.clear_all_app_devices();
    out.line(&format!("clear all per-app routes: {}", hresult_text(&r)));
    if r.is_ok() { EXIT_OK } else { EXIT_FAIL }
}

/// Verdict on a [`PolicyProbe`]. `active_devices == 0` makes a failing `Get` acceptable (the CI
/// runner has no sound card), unless the HRESULT says the interface is missing.
pub fn judge_selfcheck(probe: &PolicyProbe, active_devices: usize, out: &mut dyn Sink) -> i32 {
    match &probe.factory {
        Ok(()) => out.line("factory AudioPolicyConfig: OK"),
        Err(e) => {
            out.line(&format!(
                "factory AudioPolicyConfig: FAIL ({})",
                describe(e)
            ));
            return EXIT_FAIL;
        }
    }
    match &probe.get_own_pid {
        Ok(v) => {
            out.line(&format!(
                "GetPersistedDefaultAudioEndpoint(own pid): OK ({v:?})"
            ));
            EXIT_OK
        }
        Err(BackendError::Failed {
            hresult: Some(h), ..
        }) if [E_NOTIMPL, E_NOINTERFACE, E_POINTER].contains(h) => {
            out.line(&format!(
                "GetPersistedDefaultAudioEndpoint(own pid): FAIL (HRESULT 0x{:08X}, interface problem)",
                *h as u32
            ));
            EXIT_FAIL
        }
        Err(e) if active_devices == 0 => {
            out.line(&format!(
                "GetPersistedDefaultAudioEndpoint(own pid): {} - accepted, no active audio device",
                describe(e)
            ));
            EXIT_OK
        }
        Err(e) => {
            out.line(&format!(
                "GetPersistedDefaultAudioEndpoint(own pid): FAIL ({})",
                describe(e)
            ));
            EXIT_FAIL
        }
    }
}

/// Number of active devices; an enumeration error counts as none (audio service stopped).
pub fn active_device_count<S: AudioSystem>(sys: &mut S) -> usize {
    sys.devices()
        .map_or(0, |d| d.iter().filter(|d| d.present).count())
}

pub fn selfcheck<S: AudioSystem>(sys: &mut S, probe: &PolicyProbe, out: &mut dyn Sink) -> i32 {
    let active = active_device_count(sys);
    out.line(&format!("active render devices: {active}"));
    judge_selfcheck(probe, active, out)
}

fn session_line(s: &SessionInfo, devices: &[Device]) -> String {
    format!(
        "pid {}  {}  on \"{}\"  vol {:.0}%",
        s.pid,
        s.app,
        device_name(devices, &s.device_id),
        s.volume * 100.0
    )
}

/// One watch step: prints what changed since `prev`.
#[derive(Default)]
pub struct WatchState {
    procs: HashMap<u32, AppKey>,
    sessions: BTreeMap<(u32, String), f32>,
    first: bool,
}

impl WatchState {
    pub fn new() -> Self {
        Self {
            first: true,
            ..Self::default()
        }
    }

    pub fn step<S: AudioSystem + Processes>(&mut self, sys: &mut S, out: &mut dyn Sink) {
        let devices = sys.devices().unwrap_or_default();
        let procs: HashMap<u32, AppKey> = sys
            .snapshot()
            .unwrap_or_default()
            .into_iter()
            .map(|ProcInfo { pid, app }| (pid, app))
            .collect();
        let sessions = sys.sessions().unwrap_or_default();
        if !self.first {
            for (pid, app) in &procs {
                if !self.procs.contains_key(pid) {
                    out.line(&format!("+ process {pid}  {app}"));
                }
            }
            for (pid, app) in &self.procs {
                if !procs.contains_key(pid) {
                    out.line(&format!("- process {pid}  {app}"));
                }
            }
        }
        let mut now = BTreeMap::new();
        for s in &sessions {
            let key = (s.pid, s.device_id.clone());
            match self.sessions.get(&key) {
                None if !self.first => {
                    out.line(&format!("+ session {}", session_line(s, &devices)))
                }
                Some(v) if (v - s.volume).abs() > 0.005 => out.line(&format!(
                    "~ volume {}  ({:.0}% -> {:.0}%)",
                    session_line(s, &devices),
                    v * 100.0,
                    s.volume * 100.0
                )),
                _ => {}
            }
            now.insert(key, s.volume);
        }
        if !self.first {
            for (pid, dev) in self.sessions.keys() {
                if !now.contains_key(&(*pid, dev.clone())) {
                    out.line(&format!(
                        "- session pid {pid} on \"{}\"",
                        device_name(&devices, dev)
                    ));
                }
            }
        }
        if self.first {
            out.line(&format!(
                "watching: {} processes, {} sessions (Ctrl+C to stop)",
                procs.len(),
                sessions.len()
            ));
        }
        self.procs = procs;
        self.sessions = now;
        self.first = false;
    }
}

/// Runs [`WatchState::step`] every second; `max_steps = None` runs until the process is killed.
pub fn watch<S: AudioSystem + Processes>(
    sys: &mut S,
    out: &mut dyn Sink,
    max_steps: Option<u32>,
    interval: Duration,
) -> i32 {
    let mut state = WatchState::new();
    let mut n = 0;
    loop {
        state.step(sys, out);
        n += 1;
        if max_steps.is_some_and(|m| n >= m) {
            return EXIT_OK;
        }
        std::thread::sleep(interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::VecSink;
    use soundlane_core::mock::MockSystem;

    fn run_route(exe: &str, needle: &str) -> (i32, Vec<String>, MockSystem) {
        let mut sys = MockSystem::demo();
        let mut out = VecSink::default();
        let code = route(&mut sys, exe, needle, &mut out);
        (code, out.0, sys)
    }

    #[test]
    fn route_matches_exe_and_device_case_insensitively() {
        let (code, lines, sys) = run_route("VLC.EXE", "hs80");
        assert_eq!(code, EXIT_OK, "{lines:?}");
        assert_eq!(sys.persisted.get(&200).map(String::as_str), Some("hs80"));
        assert!(lines.iter().any(|l| l.contains("OK (HRESULT 0x00000000)")));
        // Without the extension too.
        let (code, _, _) = run_route("vlc", "hs80");
        assert_eq!(code, EXIT_OK);
    }

    #[test]
    fn ambiguous_or_missing_device_lists_devices_and_fails() {
        let (code, lines, sys) = run_route("vlc.exe", "(");
        assert_eq!(code, EXIT_USAGE);
        assert!(lines.iter().any(|l| l.contains("matches")));
        assert!(lines.iter().any(|l| l.contains("Speakers (Realtek)")));
        assert!(sys.persisted.is_empty());

        let (code, lines, _) = run_route("vlc.exe", "nothing-like-this");
        assert_eq!(code, EXIT_USAGE);
        assert!(lines.iter().any(|l| l.contains("Devices:")));
    }

    #[test]
    fn route_of_a_stopped_app_says_so() {
        let (code, lines, _) = run_route("notepad.exe", "hs80");
        assert_eq!(code, EXIT_NOT_RUNNING);
        assert!(lines.iter().any(|l| l.contains("not running")));
    }

    #[test]
    fn reset_and_reset_all() {
        let mut sys = MockSystem::demo();
        let mut out = VecSink::default();
        route(&mut sys, "vlc.exe", "hs80", &mut out);
        route(&mut sys, "chrome.exe", "bluetooth", &mut out);
        assert_eq!(reset(&mut sys, "VLC.exe", &mut out), EXIT_OK);
        assert!(!sys.persisted.contains_key(&200));
        assert!(sys.persisted.contains_key(&300));
        assert_eq!(reset_all(&mut sys, &mut out), EXIT_OK);
        assert!(sys.persisted.is_empty());
    }

    #[test]
    fn list_prints_devices_sessions_and_routes() {
        let mut sys = MockSystem::demo();
        let mut out = VecSink::default();
        route(&mut sys, "vlc.exe", "hs80", &mut out);
        let mut out = VecSink::default();
        assert_eq!(list(&mut sys, &mut out), EXIT_OK);
        let text = out.0.join("\n");
        assert!(text.contains("Speakers (Realtek)"), "{text}");
        assert!(text.contains("pid 200  vlc.exe"), "{text}");
        assert!(text.contains("-> \"Headset (CORSAIR HS80)\""), "{text}");
    }

    #[test]
    fn selfcheck_verdicts() {
        let ok = PolicyProbe {
            factory: Ok(()),
            get_own_pid: Ok(None),
        };
        assert_eq!(judge_selfcheck(&ok, 0, &mut VecSink::default()), EXIT_OK);

        let no_factory = PolicyProbe {
            factory: Err(BackendError::failed(
                "RoGetActivationFactory",
                Some(E_NOINTERFACE),
            )),
            get_own_pid: Err(BackendError::Unsupported),
        };
        assert_eq!(
            judge_selfcheck(&no_factory, 0, &mut VecSink::default()),
            EXIT_FAIL
        );

        let no_device = PolicyProbe {
            factory: Ok(()),
            get_own_pid: Err(BackendError::failed("Get", Some(0x8007_0490_u32 as i32))),
        };
        assert_eq!(
            judge_selfcheck(&no_device, 0, &mut VecSink::default()),
            EXIT_OK
        );
        assert_eq!(
            judge_selfcheck(&no_device, 2, &mut VecSink::default()),
            EXIT_FAIL
        );

        let bad_iface = PolicyProbe {
            factory: Ok(()),
            get_own_pid: Err(BackendError::failed("Get", Some(E_NOINTERFACE))),
        };
        assert_eq!(
            judge_selfcheck(&bad_iface, 0, &mut VecSink::default()),
            EXIT_FAIL
        );
    }

    #[test]
    fn watch_reports_changes_only() {
        let mut sys = MockSystem::demo();
        let mut out = VecSink::default();
        let mut st = WatchState::new();
        st.step(&mut sys, &mut out);
        assert_eq!(out.0.len(), 1, "{:?}", out.0);
        st.step(&mut sys, &mut out);
        assert_eq!(out.0.len(), 1, "no change, no output");
        sys.sessions[1].volume = 0.2;
        sys.set_app_device(300, Some("bt")).unwrap();
        st.step(&mut sys, &mut out);
        let text = out.0.join("\n");
        assert!(text.contains("~ volume pid 200"), "{text}");
        assert!(text.contains("+ session pid 300"), "{text}");
        assert!(text.contains("- session pid 300"), "{text}");
    }
}
