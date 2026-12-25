//! The probe commands, generic over the audio/process traits so they run against the mock too.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use soundlane_core::{
    AppKey, BackendError, Device, ProcInfo, SessionInfo, merge_sessions, same_device_id,
};
use soundlane_platform::audio::device_path::unpack;
use soundlane_platform::{AudioSystem, PolicyProbe, Processes, Role};

use crate::report::Sink;

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAIL: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NOT_RUNNING: i32 = 3;

/// HRESULTs that mean the interface itself is missing: never acceptable.
const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
const E_POINTER: i32 = 0x8000_4003_u32 as i32;
/// What Get answers for a pid that has no audio session (also for the probe's own pid).
const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;

fn describe(e: &BackendError) -> String {
    e.to_string()
}

fn hresult_of(e: &BackendError) -> Option<i32> {
    match e {
        BackendError::Failed { hresult, .. } => *hresult,
        _ => None,
    }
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

fn find_device<'a>(devices: &'a [Device], id: &str) -> Option<&'a Device> {
    devices.iter().find(|d| same_device_id(&d.id, id))
}

fn device_name<'a>(devices: &'a [Device], id: &str) -> &'a str {
    find_device(devices, id).map_or("(unknown device)", |d| d.name.as_str())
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

/// A device id (as Get returned it, normalised) in words, plus the raw string when there is one.
/// An id that matches no known device says so loudly: that is what G0 needs to see.
fn device_label(devices: &[Device], id: &str, raw: Option<&str>) -> String {
    let who = match find_device(devices, id) {
        Some(d) => format!("\"{}\"", d.name),
        None => format!("UNKNOWN device id {id}"),
    };
    match raw {
        Some(r) => format!("{who} [raw: {r}]"),
        None => format!("{who} [raw: n/a]"),
    }
}

/// The outcome of one Get, for one pid.
enum RouteState {
    Default,
    Device { id: String, raw: Option<String> },
    Error { text: String, hresult: Option<i32> },
}

fn error_state(e: &BackendError) -> RouteState {
    RouteState::Error {
        text: describe(e),
        hresult: hresult_of(e),
    }
}

/// Get for the multimedia role (normalised id) plus its raw string.
fn get_route<S: AudioSystem>(sys: &mut S, pid: u32) -> RouteState {
    match sys.persisted(pid) {
        Err(e) => error_state(&e),
        Ok(None) => RouteState::Default,
        Ok(Some(id)) => {
            let raw = sys.persisted_raw(pid, Role::Multimedia).ok().flatten();
            RouteState::Device { id, raw }
        }
    }
}

/// `default`, `"<device>" [raw: ...]` or `error 0x%08X`.
fn route_label(state: &RouteState, devices: &[Device]) -> String {
    match state {
        RouteState::Default => "default".to_string(),
        RouteState::Device { id, raw } => device_label(devices, id, raw.as_deref()),
        RouteState::Error {
            hresult: Some(h), ..
        } => format!("error 0x{:08X}", *h as u32),
        RouteState::Error { text, .. } => format!("error {text}"),
    }
}

/// One line saying how many Gets failed, with up to 5 example HRESULTs.
fn print_get_summary(states: &[(u32, RouteState)], out: &mut dyn Sink) {
    let failed: Vec<String> = states
        .iter()
        .filter_map(|(pid, s)| match s {
            RouteState::Error {
                hresult: Some(h), ..
            } => Some(format!("pid {pid}: 0x{:08X}", *h as u32)),
            RouteState::Error { text, .. } => Some(format!("pid {pid}: {text}")),
            _ => None,
        })
        .collect();
    if failed.is_empty() {
        out.line(&format!("Get summary: 0 of {} pids failed.", states.len()));
    } else {
        out.line(&format!(
            "Get summary: {} of {} pids failed. Examples: {}",
            failed.len(),
            states.len(),
            failed
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
}

/// Get for every pid, in order.
fn get_routes<S: AudioSystem>(sys: &mut S, pids: &[u32]) -> Vec<(u32, RouteState)> {
    pids.iter().map(|&p| (p, get_route(sys, p))).collect()
}

/// Distinct pids that have an audio session, in order of appearance.
fn session_pids(sessions: &[SessionInfo]) -> Vec<u32> {
    let mut pids: Vec<u32> = Vec::new();
    for s in sessions {
        if !pids.contains(&s.pid) {
            pids.push(s.pid);
        }
    }
    pids
}

/// Get of one role, from the raw string, in words.
fn raw_role_label(r: &Result<Option<String>, BackendError>, devices: &[Device]) -> String {
    match r {
        Err(e) => route_label(&error_state(e), devices),
        Ok(None) => "default".to_string(),
        Ok(Some(raw)) => match unpack(raw) {
            Some(id) => device_label(devices, &id, Some(raw)),
            None => format!("default [raw: {raw}]"),
        },
    }
}

/// Get for both roles of one pid. Returns the text and whether it equals `expect`
/// (`None` = system default).
fn roles_line<S: AudioSystem>(
    sys: &mut S,
    devices: &[Device],
    pid: u32,
    expect: Option<&str>,
) -> (String, bool) {
    let mut parts = Vec::new();
    let mut all_match = true;
    for role in Role::ALL {
        let r = sys.persisted_raw(pid, role);
        parts.push(format!("{}: {}", role.name(), raw_role_label(&r, devices)));
        let got = r.as_ref().ok().map(|v| v.as_deref().and_then(unpack));
        let ok = match (got, expect) {
            (Some(None), None) => true,
            (Some(Some(g)), Some(e)) => same_device_id(&g, e),
            _ => false,
        };
        all_match &= ok;
    }
    (parts.join(" | "), all_match)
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
    let pids = session_pids(&sessions);
    let routes: BTreeMap<u32, RouteState> = get_routes(sys, &pids).into_iter().collect();
    for s in &sessions {
        let route = routes
            .get(&s.pid)
            .map_or_else(|| "?".to_string(), |r| route_label(r, &devices));
        out.line(&format!(
            "  pid {}  {}  on \"{}\"  vol {:.0}%{}  -> {route}",
            s.pid,
            s.app,
            device_name(&devices, &s.device_id),
            s.volume * 100.0,
            if s.muted { " muted" } else { "" },
        ));
    }
    let states: Vec<(u32, RouteState)> = routes.into_iter().collect();
    print_get_summary(&states, out);

    // Routes of processes without a session right now: only those that have one.
    match sys.snapshot() {
        Ok(procs) => {
            let mut extra = Vec::new();
            let mut ignored = 0usize;
            for p in procs.iter().filter(|p| !pids.contains(&p.pid)) {
                match get_route(sys, p.pid) {
                    RouteState::Default => {}
                    RouteState::Error { .. } => ignored += 1,
                    state @ RouteState::Device { .. } => {
                        extra.push(format!(
                            "  pid {}  {}  -> {}",
                            p.pid,
                            p.app,
                            route_label(&state, &devices)
                        ));
                    }
                }
            }
            out.line("Other processes with a route:");
            if extra.is_empty() {
                out.line("  (none)");
            }
            for l in extra {
                out.line(&l);
            }
            out.line(&format!(
                "({ignored} processes without a session returned a Get error; ignored)"
            ));
        }
        Err(e) => {
            out.line(&format!("processes: {}", describe(&e)));
            code = EXIT_FAIL;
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

/// A device given as an exact id (case-insensitive) or as a case-insensitive name substring.
/// `Err` carries the candidates when it is not exactly one present device.
fn pick_device<'a>(devices: &'a [Device], needle: &str) -> Result<&'a Device, Vec<&'a Device>> {
    if let Some(d) = devices
        .iter()
        .find(|d| d.present && same_device_id(&d.id, needle))
    {
        return Ok(d);
    }
    let needle_lc = needle.to_lowercase();
    let hits: Vec<&Device> = devices
        .iter()
        .filter(|d| d.present && d.name.to_lowercase().contains(&needle_lc))
        .collect();
    match hits.as_slice() {
        [one] => Ok(one),
        _ => Err(hits),
    }
}

fn print_pid_gets<S: AudioSystem>(
    sys: &mut S,
    devices: &[Device],
    pids: &[u32],
    expect: Option<&str>,
    out: &mut dyn Sink,
) -> bool {
    let mut all_ok = true;
    for &pid in pids {
        let (text, ok) = roles_line(sys, devices, pid, expect);
        all_ok &= ok;
        out.line(&format!(
            "    pid {pid}: get {text}{}",
            if ok {
                ""
            } else {
                "   <-- differs from what was set"
            }
        ));
    }
    all_ok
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
    let device = match pick_device(&devices, needle) {
        Ok(d) => d,
        Err(hits) if hits.is_empty() => {
            out.line(&format!(
                "No present device has the id or a name containing \"{needle}\"."
            ));
            print_devices(&devices, out);
            return EXIT_USAGE;
        }
        Err(hits) => {
            out.line(&format!(
                "\"{needle}\" matches {} devices, be more specific (or pass an exact device id):",
                hits.len()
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
    out.line("  before:");
    let before = get_routes(sys, &pids);
    for (pid, s) in &before {
        out.line(&format!("    pid {pid}: {}", route_label(s, &devices)));
    }
    print_get_summary(&before, out);

    // Set the first pid and Get every pid, then the rest: whether the other pids already show the
    // route after the very first Set tells per-exe storage from per-pid storage (gate G0).
    let (first, rest) = pids.split_at(1);
    let steps: Vec<&[u32]> = if rest.is_empty() {
        vec![first]
    } else {
        vec![first, rest]
    };
    for (i, step) in steps.iter().enumerate() {
        for &pid in *step {
            let r = sys.set_app_device(pid, Some(&device.id));
            out.line(&format!("  pid {pid}: set {}", hresult_text(&r)));
            if r.is_err() {
                code = EXIT_FAIL;
            }
        }
        let label = if steps.len() == 1 {
            "after set, get every pid:"
        } else if i == 0 {
            "after the FIRST pid was set, get every pid:"
        } else {
            "after ALL pids were set, get every pid:"
        };
        out.line(&format!("  {label}"));
        if !print_pid_gets(sys, &devices, &pids, Some(&device.id), out) && i + 1 == steps.len() {
            code = EXIT_FAIL;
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
    let devices = sys.devices().unwrap_or_default();
    let mut code = EXIT_OK;
    out.line("  before:");
    let before = get_routes(sys, &pids);
    for (pid, s) in &before {
        out.line(&format!("    pid {pid}: {}", route_label(s, &devices)));
    }
    print_get_summary(&before, out);
    for &pid in &pids {
        let r = sys.set_app_device(pid, None);
        out.line(&format!("  pid {pid}: reset {}", hresult_text(&r)));
        if r.is_err() {
            code = EXIT_FAIL;
        }
    }
    out.line("  after, get every pid:");
    if !print_pid_gets(sys, &devices, &pids, None, out) {
        code = EXIT_FAIL;
    }
    code
}

/// Route of every pid that has an audio session.
fn print_session_routes<S: AudioSystem>(sys: &mut S, out: &mut dyn Sink) {
    let devices = sys.devices().unwrap_or_default();
    let sessions = match sys.sessions() {
        Ok(s) => s,
        Err(e) => {
            out.line(&format!("  sessions: {}", describe(&e)));
            return;
        }
    };
    if sessions.is_empty() {
        out.line("  (no audio sessions)");
    }
    let pids = session_pids(&sessions);
    let states = get_routes(sys, &pids);
    for (pid, s) in &states {
        let app = sessions
            .iter()
            .find(|x| x.pid == *pid)
            .map_or_else(String::new, |x| x.app.to_string());
        out.line(&format!(
            "  pid {pid}  {app}  -> {}",
            route_label(s, &devices)
        ));
    }
    print_get_summary(&states, out);
}

/// `yes` skips the question; `confirm` answers `false` unless the user says yes.
pub fn reset_all<S: AudioSystem>(
    sys: &mut S,
    yes: bool,
    confirm: &mut dyn FnMut(&str) -> bool,
    out: &mut dyn Sink,
) -> i32 {
    out.line("WARNING: reset-all clears EVERY per-app route on this PC, including the ones you set yourself in Windows Settings > Volume mixer, not only Soundlane's.");
    out.line("Routes before:");
    print_session_routes(sys, out);
    if !yes && !confirm("Clear every per-app route on this PC? This cannot be undone.") {
        out.line("not cleared");
        return EXIT_OK;
    }
    let r = sys.clear_all_app_devices();
    out.line(&format!("clear all per-app routes: {}", hresult_text(&r)));
    out.line("Routes after:");
    print_session_routes(sys, out);
    if r.is_ok() { EXIT_OK } else { EXIT_FAIL }
}

/// Verdict on a [`PolicyProbe`]. `active_devices == 0` makes a failing `Get` acceptable (the CI
/// runner has no sound card), unless the HRESULT says the interface is missing. `E_INVALIDARG`
/// on the probe's own pid only means it has no audio session: inconclusive, not a failure.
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
        Err(BackendError::Failed {
            hresult: Some(E_INVALIDARG),
            ..
        }) if active_devices > 0 => {
            out.line(
                "GetPersistedDefaultAudioEndpoint(own pid): INCONCLUSIVE (own pid has no audio session)",
            );
            EXIT_OK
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
    let mut code = judge_selfcheck(probe, active, out);
    if probe.factory.is_err() || active == 0 {
        return code;
    }
    // Get on pids that do have an audio session: a conclusive answer where the own pid is not.
    let devices = sys.devices().unwrap_or_default();
    let sessions = sys.sessions().unwrap_or_default();
    let pids: Vec<u32> = session_pids(&sessions).into_iter().take(3).collect();
    if pids.is_empty() {
        out.line("Get on session pids: no process has an audio session right now (play something and rerun for a conclusive check)");
    }
    for pid in pids {
        let state = get_route(sys, pid);
        let app = sessions
            .iter()
            .find(|s| s.pid == pid)
            .map_or_else(String::new, |s| s.app.to_string());
        out.line(&format!(
            "Get on session pid {pid} {app}: {}",
            route_label(&state, &devices)
        ));
        if let RouteState::Error {
            hresult: Some(h), ..
        } = state
            && [E_NOTIMPL, E_NOINTERFACE, E_POINTER].contains(&h)
        {
            out.line("  FAIL (interface problem)");
            code = EXIT_FAIL;
        }
    }
    code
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
    devices: Vec<Device>,
    /// Last error text printed per source, so a persistent failure is not repeated every second.
    last_error: HashMap<&'static str, String>,
    first: bool,
}

impl WatchState {
    pub fn new() -> Self {
        Self {
            first: true,
            ..Self::default()
        }
    }

    /// `Some` on success; on error prints it (once per distinct text) and returns `None` so the
    /// caller skips that step for this tick instead of treating the world as empty.
    fn take<T>(
        &mut self,
        what: &'static str,
        r: Result<T, BackendError>,
        out: &mut dyn Sink,
    ) -> Option<T> {
        match r {
            Ok(v) => {
                self.last_error.remove(what);
                Some(v)
            }
            Err(e) => {
                let text = describe(&e);
                if self.last_error.get(what) != Some(&text) {
                    out.line(&format!("! {what}: {text} (step skipped)"));
                    self.last_error.insert(what, text);
                }
                None
            }
        }
    }

    pub fn step<S: AudioSystem + Processes>(&mut self, sys: &mut S, out: &mut dyn Sink) {
        let devices = sys.devices();
        if let Some(d) = self.take("devices", devices, out) {
            self.devices = d;
        }
        let procs = sys.snapshot();
        let procs = self.take("processes", procs, out).map(|v| {
            v.into_iter()
                .map(|ProcInfo { pid, app }| (pid, app))
                .collect::<HashMap<u32, AppKey>>()
        });
        let sessions = sys.sessions();
        let sessions = self
            .take("sessions", sessions, out)
            .map(|v| merge_sessions(&v));

        if let Some(procs) = &procs
            && !self.first
        {
            for (pid, app) in procs {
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
        let mut now = None;
        if let Some(sessions) = &sessions {
            let mut map = BTreeMap::new();
            for s in sessions {
                let key = (s.pid, soundlane_core::normalize_device_id(&s.device_id));
                match self.sessions.get(&key) {
                    None if !self.first => {
                        out.line(&format!("+ session {}", session_line(s, &self.devices)))
                    }
                    Some(v) if (v - s.volume).abs() > 0.005 => out.line(&format!(
                        "~ volume {}  ({:.0}% -> {:.0}%)",
                        session_line(s, &self.devices),
                        v * 100.0,
                        s.volume * 100.0
                    )),
                    _ => {}
                }
                map.insert(key, s.volume);
            }
            if !self.first {
                for (pid, dev) in self.sessions.keys() {
                    if !map.contains_key(&(*pid, dev.clone())) {
                        out.line(&format!(
                            "- session pid {pid} on \"{}\"",
                            device_name(&self.devices, dev)
                        ));
                    }
                }
            }
            now = Some(map);
        }
        if self.first && procs.is_some() && sessions.is_some() {
            out.line(&format!(
                "watching: {} processes, {} sessions (Ctrl+C to stop)",
                procs.as_ref().map_or(0, HashMap::len),
                sessions.as_ref().map_or(0, Vec::len)
            ));
            self.first = false;
        }
        if let Some(p) = procs {
            self.procs = p;
        }
        if let Some(n) = now {
            self.sessions = n;
        }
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
        assert_eq!(reset_all(&mut sys, false, &mut |_| true, &mut out), EXIT_OK);
        assert!(sys.persisted.is_empty());
    }

    #[test]
    fn reset_all_does_nothing_without_a_yes() {
        let mut sys = MockSystem::demo();
        route(&mut sys, "vlc.exe", "hs80", &mut VecSink::default());
        let mut out = VecSink::default();
        assert_eq!(
            reset_all(&mut sys, false, &mut |_| false, &mut out),
            EXIT_OK
        );
        assert!(sys.persisted.contains_key(&200));
        assert!(!sys.log.iter().any(|l| l == "clear_all_app_devices"));
        assert!(text(&out).contains("not cleared"), "{}", text(&out));
    }

    #[test]
    fn reset_all_with_yes_does_not_ask() {
        let mut sys = MockSystem::demo();
        let mut asked = false;
        let mut confirm = |_: &str| {
            asked = true;
            false
        };
        let code = reset_all(&mut sys, true, &mut confirm, &mut VecSink::default());
        assert_eq!(code, EXIT_OK);
        assert!(!asked);
        assert!(sys.log.iter().any(|l| l == "clear_all_app_devices"));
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

        // The probe's own pid has no audio session: inconclusive, not a failure.
        let own_pid = PolicyProbe {
            factory: Ok(()),
            get_own_pid: Err(BackendError::failed("Get", Some(E_INVALIDARG))),
        };
        let mut out = VecSink::default();
        assert_eq!(judge_selfcheck(&own_pid, 2, &mut out), EXIT_OK);
        assert!(
            out.0
                .iter()
                .any(|l| l.contains("INCONCLUSIVE (own pid has no audio session)")),
            "{:?}",
            out.0
        );
        assert_eq!(
            judge_selfcheck(&own_pid, 0, &mut VecSink::default()),
            EXIT_OK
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

    use soundlane_core::Device as Dev;

    fn text(out: &VecSink) -> String {
        out.0.join("\n")
    }

    #[test]
    fn route_accepts_an_exact_device_id_and_reports_gets_per_pid_and_role() {
        let mut sys = MockSystem::demo();
        sys.procs.push(ProcInfo {
            pid: 201,
            app: AppKey::new("vlc.exe"),
        });
        let mut out = VecSink::default();
        // "hs80" is both the id and a substring of nothing else; an id of another case works too.
        assert_eq!(
            route(&mut sys, "vlc", "HS80", &mut out),
            EXIT_OK,
            "{}",
            text(&out)
        );
        assert_eq!(sys.persisted.get(&200).map(String::as_str), Some("hs80"));
        assert_eq!(sys.persisted.get(&201).map(String::as_str), Some("hs80"));
        let t = text(&out);
        assert!(t.contains("after the FIRST pid was set"), "{t}");
        assert!(t.contains("after ALL pids were set"), "{t}");
        assert!(t.contains("pid 201: get eMultimedia:"), "{t}");
        assert!(t.contains("eConsole:"), "{t}");
        assert!(t.contains("[raw: \\\\?\\SWD#MMDEVAPI#hs80#"), "{t}");
        assert!(t.contains("before:"), "{t}");
    }

    #[test]
    fn route_exact_id_wins_over_a_name_substring() {
        let mut sys = MockSystem::demo();
        sys.devices.push(Dev {
            id: "x".into(),
            name: "spk clone".into(),
            nickname: None,
            present: true,
            is_default: false,
        });
        // "spk" is the id of the first device and a substring of the clone's name.
        let mut out = VecSink::default();
        assert_eq!(
            route(&mut sys, "vlc.exe", "SPK", &mut out),
            EXIT_OK,
            "{}",
            text(&out)
        );
        assert_eq!(sys.persisted.get(&200).map(String::as_str), Some("spk"));
    }

    #[test]
    fn a_failed_set_is_reported_and_fails_the_command() {
        let mut sys = MockSystem::demo();
        sys.fail_set.insert(200);
        let mut out = VecSink::default();
        assert_eq!(route(&mut sys, "vlc.exe", "hs80", &mut out), EXIT_FAIL);
        assert!(text(&out).contains("FAILED"), "{}", text(&out));
    }

    #[test]
    fn list_reports_get_failures_unknown_ids_and_raw_strings() {
        let mut sys = MockSystem::demo();
        sys.persisted.insert(200, "hs80".into());
        sys.persisted.insert(300, "{ghost}".into());
        sys.fail_get.insert(400);
        sys.fail_get.insert(500);
        let mut out = VecSink::default();
        assert_eq!(list(&mut sys, &mut out), EXIT_OK);
        let t = text(&out);
        assert!(
            t.contains("-> \"Headset (CORSAIR HS80)\" [raw: \\\\?\\SWD#MMDEVAPI#hs80#"),
            "{t}"
        );
        assert!(t.contains("UNKNOWN device id {ghost} [raw:"), "{t}");
        assert!(t.contains("-> default"), "{t}");
        assert!(t.contains("-> error 0x80004005"), "{t}");
        assert!(
            t.contains("Get summary: 2 of 5 pids failed. Examples: pid 400: 0x80004005, pid 500: 0x80004005"),
            "{t}"
        );
    }

    #[test]
    fn reset_prints_before_and_after_and_reset_all_warns() {
        let mut sys = MockSystem::demo();
        let mut out = VecSink::default();
        route(&mut sys, "vlc.exe", "hs80", &mut out);
        let mut out = VecSink::default();
        assert_eq!(reset(&mut sys, "vlc.exe", &mut out), EXIT_OK);
        let t = text(&out);
        assert!(
            t.contains("before:") && t.contains("after, get every pid"),
            "{t}"
        );
        assert!(t.contains("eMultimedia: default"), "{t}");

        route(&mut sys, "vlc.exe", "hs80", &mut VecSink::default());
        let mut out = VecSink::default();
        assert_eq!(reset_all(&mut sys, true, &mut |_| false, &mut out), EXIT_OK);
        let t = text(&out);
        let warn = t.find("WARNING").expect("warning");
        let before = t.find("Routes before:").expect("before");
        let after = t.find("Routes after:").expect("after");
        assert!(warn < before && before < after, "{t}");
        assert!(t.contains("Volume mixer"), "{t}");
        assert!(
            t[before..after].contains("pid 200  vlc.exe  -> \"Headset (CORSAIR HS80)\""),
            "{t}"
        );
        assert!(t[after..].contains("pid 200  vlc.exe  -> default"), "{t}");
    }

    #[test]
    fn selfcheck_also_gets_session_pids() {
        let mut sys = MockSystem::demo();
        let probe = PolicyProbe {
            factory: Ok(()),
            get_own_pid: Err(BackendError::failed("Get", Some(E_INVALIDARG))),
        };
        let mut out = VecSink::default();
        assert_eq!(selfcheck(&mut sys, &probe, &mut out), EXIT_OK);
        let t = text(&out);
        assert!(t.contains("INCONCLUSIVE"), "{t}");
        assert_eq!(t.matches("Get on session pid").count(), 3, "{t}");
    }

    /// A system whose enumerations can be made to fail.
    struct Flaky {
        inner: MockSystem,
        fail_procs: bool,
    }

    impl AudioSystem for Flaky {
        fn devices(&mut self) -> Result<Vec<Device>, BackendError> {
            AudioSystem::devices(&mut self.inner)
        }
        fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError> {
            AudioSystem::sessions(&mut self.inner)
        }
        fn persisted(&mut self, pid: u32) -> Result<Option<String>, BackendError> {
            AudioSystem::persisted(&mut self.inner, pid)
        }
        fn persisted_raw(&mut self, pid: u32, role: Role) -> Result<Option<String>, BackendError> {
            AudioSystem::persisted_raw(&mut self.inner, pid, role)
        }
        fn set_app_device(&mut self, pid: u32, d: Option<&str>) -> Result<(), BackendError> {
            AudioSystem::set_app_device(&mut self.inner, pid, d)
        }
        fn set_volume(&mut self, pid: u32, v: f32) -> Result<(), BackendError> {
            AudioSystem::set_volume(&mut self.inner, pid, v)
        }
        fn set_mute(&mut self, pid: u32, m: bool) -> Result<(), BackendError> {
            AudioSystem::set_mute(&mut self.inner, pid, m)
        }
        fn set_system_default(&mut self, id: &str) -> Result<(), BackendError> {
            AudioSystem::set_system_default(&mut self.inner, id)
        }
        fn clear_all_app_devices(&mut self) -> Result<(), BackendError> {
            AudioSystem::clear_all_app_devices(&mut self.inner)
        }
    }

    impl Processes for Flaky {
        fn snapshot(&mut self) -> Result<Vec<ProcInfo>, BackendError> {
            if self.fail_procs {
                return Err(BackendError::failed("CreateToolhelp32Snapshot", Some(5)));
            }
            Processes::snapshot(&mut self.inner)
        }
    }

    #[test]
    fn watch_does_not_report_everything_as_exited_when_a_step_fails() {
        let mut sys = Flaky {
            inner: MockSystem::demo(),
            fail_procs: false,
        };
        let mut out = VecSink::default();
        let mut st = WatchState::new();
        st.step(&mut sys, &mut out);
        sys.fail_procs = true;
        st.step(&mut sys, &mut out);
        st.step(&mut sys, &mut out);
        let t = text(&out);
        assert!(!t.contains("- process"), "{t}");
        assert_eq!(t.matches("! processes:").count(), 1, "printed once: {t}");
        sys.fail_procs = false;
        st.step(&mut sys, &mut out);
        assert!(!text(&out).contains("- process") && !text(&out).contains("+ process"));
    }

    #[test]
    fn watch_merges_sessions_of_the_same_pid_and_device() {
        let mut sys = MockSystem::demo();
        let mut second = sys.sessions[1].clone();
        second.volume = 0.9;
        sys.sessions.push(second);
        let mut out = VecSink::default();
        let mut st = WatchState::new();
        for _ in 0..4 {
            st.step(&mut sys, &mut out);
        }
        assert_eq!(out.0.len(), 1, "no volume flapping: {:?}", out.0);
    }
}
