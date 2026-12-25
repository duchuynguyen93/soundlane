//! The pure rule engine (plan section 3). `plan` looks at the world and says what to do. The
//! caller then, in this order (plan section 4, "Việc caller của plan phải làm ở M1"):
//! 1. [`Config::pre_apply`] and save the config, so `owned` is on disk before any Set runs;
//! 2. executes the actions, remembering which succeeded;
//! 3. [`Config::apply_plan`] and [`Runtime::apply_plan`] with the `succeeded` flags (one per
//!    action, same order) and the same sessions slice that was given to `plan`.
//!
//! No I/O in here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::model::{
    Action, AppKey, Config, Device, DeviceRef, Persisted, ProcInfo, Rule, Runtime, SessionInfo,
    TemporaryRoute, normalize_device_id, same_device_id,
};
use crate::resolve::resolve;

/// Volume differences below this are noise (Windows quantises to ~1/65535, UI sliders to 1%).
const VOLUME_EPS: f32 = 0.005;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub actions: Vec<Action>,
    /// Apps that got a route from this plan: [`Config::pre_apply`] adds them to `Config::owned`
    /// before the actions run.
    pub newly_owned: Vec<AppKey>,
    /// Remember these volumes in `Config::volumes` (caller debounces the disk write).
    pub volume_updates: Vec<(AppKey, f32)>,
    /// Apps whose route is fully undone and that have no rule left: remove from `Config::owned`.
    pub released: Vec<AppKey>,
    /// Apps in `Runtime::temporary` whose pids have all exited: remove them.
    pub expired_temporary: Vec<AppKey>,
    /// The system default a scene is about to replace: [`Config::pre_apply`] stores it in
    /// `Config::default_before_scene` before the actions run.
    pub save_default: Option<DeviceRef>,
    /// The `SetSystemDefault` in `actions` gives back `Config::default_before_scene`.
    pub restore_default: bool,
    /// Nothing is left to give back (already the default, or the device is gone): drop
    /// `Config::default_before_scene`.
    pub forget_default: bool,
}

/// What one tick does about the system default device.
#[derive(Debug, PartialEq)]
enum DefaultStep<'a> {
    Nothing,
    /// A scene activation: switch to its device, remembering `save` first.
    Apply {
        device: &'a Device,
        save: Option<DeviceRef>,
    },
    /// No scene wants a default any more: switch back.
    Restore(&'a Device),
    /// Drop the remembered device without switching.
    Forget,
}

/// `applied` is [`Runtime::scene_default_applied`]. An empty `devices` list says nothing about
/// whether the remembered device still exists, so it is kept.
fn default_step<'a>(
    config: &Config,
    applied: Option<&str>,
    devices: &'a [Device],
) -> DefaultStep<'a> {
    let wanted = config
        .active_scene
        .as_deref()
        .and_then(|id| config.scenes.iter().find(|s| s.id == id))
        .and_then(|s| s.system_default.as_ref().map(|want| (s, want)));
    if let Some((scene, want)) = wanted {
        if applied == Some(scene.id.as_str()) {
            return DefaultStep::Nothing;
        }
        let Some(device) = resolve(std::slice::from_ref(want), devices) else {
            return DefaultStep::Nothing;
        };
        // Only the first scene records: a -> b keeps the device from before a.
        let save = devices
            .iter()
            .find(|d| d.is_default)
            .filter(|current| {
                config.default_before_scene.is_none() && !same_device_id(&current.id, &device.id)
            })
            .map(device_ref);
        return DefaultStep::Apply { device, save };
    }
    let Some(saved) = &config.default_before_scene else {
        return DefaultStep::Nothing;
    };
    if devices.is_empty() {
        return DefaultStep::Nothing;
    }
    match resolve(std::slice::from_ref(saved), devices) {
        Some(device) if !device.is_default => DefaultStep::Restore(device),
        _ => DefaultStep::Forget,
    }
}

/// Rules in force: base rules overridden by the active scene, disabled ones dropped. An
/// override replaces the base rule of the same app; a disabled override removes it.
pub fn effective_rules(config: &Config) -> BTreeMap<&AppKey, &Rule> {
    let mut out: BTreeMap<&AppKey, &Rule> = BTreeMap::new();
    for r in config.rules.iter().filter(|r| r.enabled) {
        out.entry(&r.app).or_insert(r);
    }
    let scene = config
        .active_scene
        .as_deref()
        .and_then(|id| config.scenes.iter().find(|s| s.id == id));
    if let Some(scene) = scene {
        let mut seen = BTreeSet::new();
        for o in &scene.overrides {
            if !seen.insert(&o.app) {
                continue; // first override of an app wins
            }
            if o.enabled {
                out.insert(&o.app, o);
            } else {
                out.remove(&o.app);
            }
        }
    }
    out
}

/// Apps with an enabled rule anywhere: base or any scene (active or not).
fn apps_with_any_rule(config: &Config) -> BTreeSet<&AppKey> {
    config
        .rules
        .iter()
        .chain(config.scenes.iter().flat_map(|s| s.overrides.iter()))
        .filter(|r| r.enabled)
        .map(|r| &r.app)
        .collect()
}

/// Merge sessions with the same (pid, device): the maximum volume, muted only if all are muted.
/// Windows can list several sessions for one pid on one device; every consumer (plan, runtime,
/// probe `watch`) must look at this merged view so the sessions do not clobber each other's keys.
pub fn merge_sessions(sessions: &[SessionInfo]) -> Vec<SessionInfo> {
    let mut index: HashMap<(u32, String), usize> = HashMap::new();
    let mut out: Vec<SessionInfo> = Vec::new();
    for s in sessions {
        let key = (s.pid, normalize_device_id(&s.device_id));
        if let Some(&i) = index.get(&key) {
            if let Some(m) = out.get_mut(i) {
                m.volume = m.volume.max(s.volume);
                m.muted &= s.muted;
            }
        } else {
            index.insert(key, out.len());
            out.push(s.clone());
        }
    }
    out
}

fn session_key(s: &SessionInfo) -> (u32, String) {
    (s.pid, normalize_device_id(&s.device_id))
}

enum Target {
    /// Not ours to touch.
    Skip,
    /// `None` = system default.
    Device(Option<String>),
}

/// Does what Windows reports already equal what we want?
fn already(want: Option<&str>, current: &Persisted) -> bool {
    match (want, current) {
        (None, Persisted::Default) => true,
        (Some(w), Persisted::Device(c)) => same_device_id(w, c),
        _ => false,
    }
}

/// `current_persisted`: the Get result of each pid. A pid missing from the map is
/// [`Persisted::Unknown`]: nothing is done for it and its app is not released.
pub fn plan(
    config: &Config,
    runtime: &Runtime,
    devices: &[Device],
    procs: &[ProcInfo],
    sessions: &[SessionInfo],
    current_persisted: &HashMap<u32, Persisted>,
) -> Plan {
    let mut out = Plan::default();
    let live: HashMap<u32, &AppKey> = procs.iter().map(|p| (p.pid, &p.app)).collect();

    // A temporary route lives while any of its pids is alive *as a process of the same app*
    // (a reused pid of another exe does not count).
    let mut active_temp: BTreeMap<&AppKey, &TemporaryRoute> = BTreeMap::new();
    for (app, t) in &runtime.temporary {
        if t.pids
            .iter()
            .any(|pid| live.get(pid).is_some_and(|a| *a == app))
        {
            active_temp.insert(app, t);
        } else {
            out.expired_temporary.push(app.clone());
        }
    }

    // System default device: a scene sets it once per activation; it is given back afterwards.
    match default_step(config, runtime.scene_default_applied.as_deref(), devices) {
        DefaultStep::Nothing => {}
        DefaultStep::Apply { device, save } => {
            out.save_default = save;
            out.actions.push(Action::SetSystemDefault {
                device_id: device.id.clone(),
            });
        }
        DefaultStep::Restore(device) => {
            out.restore_default = true;
            out.actions.push(Action::SetSystemDefault {
                device_id: device.id.clone(),
            });
        }
        DefaultStep::Forget => out.forget_default = true,
    }

    let rules = effective_rules(config);
    let any_rule = apps_with_any_rule(config);

    // Per app: do all live pids already sit on the system default?
    let mut all_clear: BTreeMap<&AppKey, bool> = BTreeMap::new();

    for p in procs {
        let owned = config.owned.contains(&p.app);
        let temp = active_temp.get(&p.app);
        let target = if let Some(t) = temp {
            // "Only this time" beats any rule. Absent device => default, but only for apps we own.
            match resolve(std::slice::from_ref(&t.device), devices) {
                Some(d) => Target::Device(Some(d.id.clone())),
                None if owned => Target::Device(None),
                None => Target::Skip,
            }
        } else if let Some(rule) = rules.get(&p.app) {
            Target::Device(resolve(&rule.devices, devices).map(|d| d.id.clone()))
        } else if owned {
            Target::Device(None)
        } else {
            Target::Skip
        };
        let Target::Device(want) = target else {
            continue;
        };
        let current = current_persisted
            .get(&p.pid)
            .cloned()
            .unwrap_or(Persisted::Unknown);
        let clear = all_clear.entry(&p.app).or_insert(true);
        if current != Persisted::Default {
            *clear = false;
        }
        if current == Persisted::Unknown {
            continue; // Get failed: no blind Set, and the app is not released
        }
        if !already(want.as_deref(), &current) {
            if want.is_some() && !owned && !out.newly_owned.contains(&p.app) {
                out.newly_owned.push(p.app.clone());
            }
            out.actions.push(Action::SetAppDevice {
                pid: p.pid,
                device_id: want,
            });
        }
    }

    // An owned app with nothing left to enforce, already back on the default => release.
    for (app, clear) in all_clear {
        if clear
            && config.owned.contains(app)
            && !rules.contains_key(app)
            && !any_rule.contains(app)
            && !active_temp.contains_key(app)
        {
            out.released.push(app.clone());
        }
    }

    plan_volumes(config, runtime, sessions, &mut out);
    out
}

fn plan_volumes(config: &Config, runtime: &Runtime, sessions: &[SessionInfo], out: &mut Plan) {
    if !config.remember_volume {
        return;
    }
    let mut set_pids = HashSet::new();
    let mut updates: BTreeMap<AppKey, f32> = BTreeMap::new();
    for s in &merge_sessions(sessions) {
        let key = session_key(s);
        if runtime.seen_sessions.contains(&key) {
            // Seen before: a changed volume is the user's (or Windows') doing => remember it.
            let last = runtime.last_volume.get(&key).copied().unwrap_or(s.volume);
            if (s.volume - last).abs() > VOLUME_EPS {
                updates.insert(s.app.clone(), s.volume);
            }
        } else if let Some(&v) = config.volumes.get(&s.app) {
            // First sight of this session: apply the remembered volume, record nothing.
            if (s.volume - v).abs() > VOLUME_EPS && set_pids.insert(s.pid) {
                out.actions.push(Action::SetVolume {
                    pid: s.pid,
                    volume: v.clamp(0.0, 1.0),
                });
            }
        }
    }
    out.volume_updates = updates.into_iter().collect();
}

impl Config {
    /// Step 1 of folding a plan, **before** the actions run: mark the apps the plan is about to
    /// route as owned. The caller saves the config to disk right after this and only then runs the
    /// Sets, so a crash between a Set and the save can never leave a route Soundlane does not
    /// know it owns. The same goes for the system default a scene is about to replace.
    /// Returns whether anything changed (=> save).
    pub fn pre_apply(&mut self, plan: &Plan) -> bool {
        let mut changed = false;
        for app in &plan.newly_owned {
            changed |= self.owned.insert(app.clone());
        }
        if self.default_before_scene.is_none() && plan.save_default.is_some() {
            self.default_before_scene.clone_from(&plan.save_default);
            changed = true;
        }
        changed
    }

    /// Step 2, **after** the actions ran. `succeeded[i]` tells whether `plan.actions[i]` worked
    /// (a missing flag counts as failed). Returns whether anything changed (=> save).
    pub fn apply_plan(&mut self, plan: &Plan, succeeded: &[bool]) -> bool {
        let mut changed = false;
        for app in &plan.released {
            changed |= self.owned.remove(app);
        }
        // A failed restore keeps the record and is retried next tick.
        if plan.forget_default || (plan.restore_default && default_succeeded(plan, succeeded)) {
            changed |= self.default_before_scene.take().is_some();
        }
        // A failed SetVolume leaves its session unseen (retried next tick); volume changes seen
        // in the same tick wait with it, see `Runtime::apply_plan`.
        if !volume_failed(plan, succeeded) {
            for (app, v) in &plan.volume_updates {
                if self.volumes.insert(app.clone(), *v) != Some(*v) {
                    changed = true;
                }
            }
        }
        changed
    }
}

fn did_succeed(succeeded: &[bool], i: usize) -> bool {
    succeeded.get(i).copied().unwrap_or(false)
}

fn default_succeeded(plan: &Plan, succeeded: &[bool]) -> bool {
    plan.actions
        .iter()
        .enumerate()
        .any(|(i, a)| matches!(a, Action::SetSystemDefault { .. }) && did_succeed(succeeded, i))
}

fn volume_failed(plan: &Plan, succeeded: &[bool]) -> bool {
    plan.actions
        .iter()
        .enumerate()
        .any(|(i, a)| matches!(a, Action::SetVolume { .. }) && !did_succeed(succeeded, i))
}

impl Runtime {
    /// Fold a plan into the runtime state. `succeeded` is as in [`Config::apply_plan`]; `sessions`
    /// must be the very slice that was given to [`plan`].
    pub fn apply_plan(
        &mut self,
        config: &Config,
        plan: &Plan,
        succeeded: &[bool],
        sessions: &[SessionInfo],
    ) {
        for app in &plan.expired_temporary {
            self.temporary.remove(app);
        }
        // A scene's system default is applied once per activation: forget it as soon as another
        // scene (or none) is active, so A -> B -> A applies A's default again.
        if self.scene_default_applied != config.active_scene {
            self.scene_default_applied = None;
        }
        if plan.restore_default {
            // Given back: the next scene that wants a default applies it again.
            self.scene_default_applied = None;
        } else if default_succeeded(plan, succeeded) {
            self.scene_default_applied.clone_from(&config.active_scene);
        }

        let mut applied: HashMap<u32, f32> = HashMap::new();
        let mut failed_pids: HashSet<u32> = HashSet::new();
        for (i, a) in plan.actions.iter().enumerate() {
            if let Action::SetVolume { pid, volume } = a {
                if did_succeed(succeeded, i) {
                    applied.insert(*pid, *volume);
                } else {
                    failed_pids.insert(*pid);
                }
            }
        }
        let defer_changes = !failed_pids.is_empty();

        let mut seen = HashSet::new();
        let mut last = HashMap::new();
        for s in &merge_sessions(sessions) {
            let key = session_key(s);
            let first = !self.seen_sessions.contains(&key);
            if first && failed_pids.contains(&s.pid) {
                continue; // stays unseen: the SetVolume is retried next tick
            }
            let v = if first {
                applied.get(&s.pid).copied().unwrap_or(s.volume)
            } else if defer_changes {
                // A failed SetVolume elsewhere holds the config back; re-detect the change later.
                self.last_volume.get(&key).copied().unwrap_or(s.volume)
            } else {
                s.volume
            };
            last.insert(key.clone(), v);
            seen.insert(key);
        }
        self.seen_sessions = seen;
        self.last_volume = last;
    }
}

/// Convenience for callers/tests: `DeviceRef` pointing at a device.
pub fn device_ref(d: &Device) -> DeviceRef {
    DeviceRef {
        id: d.id.clone(),
        name: d.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockSystem;
    use crate::model::Scene;

    fn dref(id: &str, name: &str) -> DeviceRef {
        DeviceRef {
            id: id.into(),
            name: name.into(),
        }
    }

    fn rule(app: &str, devs: &[(&str, &str)]) -> Rule {
        Rule {
            app: AppKey::new(app),
            label: app.into(),
            devices: devs.iter().map(|(i, n)| dref(i, n)).collect(),
            enabled: true,
        }
    }

    fn scene(id: &str, overrides: Vec<Rule>) -> Scene {
        Scene {
            id: id.into(),
            name: id.into(),
            hotkey: None,
            overrides,
            system_default: None,
        }
    }

    struct Sim {
        cfg: Config,
        rt: Runtime,
        sys: MockSystem,
    }

    impl Sim {
        fn new() -> Self {
            let mut sys = MockSystem::demo();
            sys.sessions.clear();
            sys.procs.clear();
            Self {
                cfg: Config::default(),
                rt: Runtime::default(),
                sys,
            }
        }

        /// Like `new`, but routes are stored per exe (what Windows is believed to do).
        fn per_exe() -> Self {
            let mut s = Self::new();
            s.sys.per_exe = true;
            s
        }

        fn spawn(&mut self, pid: u32, exe: &str, volume: f32) {
            let app = AppKey::new(exe);
            // A new process of an exe with a persisted route starts on that device.
            let device = self
                .sys
                .per_exe
                .then(|| self.sys.persisted_exe.get(&app).cloned())
                .flatten()
                .unwrap_or_else(|| "spk".into());
            self.sys.procs.push(ProcInfo {
                pid,
                app: app.clone(),
            });
            self.sys.sessions.push(SessionInfo {
                pid,
                app,
                label: exe.into(),
                device_id: device,
                volume,
                muted: false,
            });
        }

        fn kill(&mut self, pid: u32) {
            self.sys.procs.retain(|p| p.pid != pid);
            self.sys.sessions.retain(|s| s.pid != pid);
            // Per pid the route dies with the pid; per exe it stays.
            self.sys.persisted.remove(&pid);
        }

        fn set_present(&mut self, id: &str, present: bool) {
            for d in &mut self.sys.devices {
                if d.id == id {
                    d.present = present;
                }
            }
        }

        /// "Only this time" for an app, made for the given live pids.
        fn temp(&mut self, exe: &str, device: DeviceRef, pids: &[u32]) {
            self.rt.temporary.insert(
                AppKey::new(exe),
                TemporaryRoute {
                    device,
                    pids: pids.iter().copied().collect(),
                },
            );
        }

        /// One engine tick, the way the M1 caller does it: Get everything, plan, `pre_apply`, run
        /// the actions on the mock, fold only what succeeded. Returns the plan.
        fn tick(&mut self) -> Plan {
            let devices = self.sys.devices().unwrap();
            let procs = self.sys.snapshot().unwrap();
            let sessions = self.sys.sessions().unwrap();
            let persisted: HashMap<u32, Persisted> = procs
                .iter()
                .map(|p| {
                    let v = match self.sys.persisted(p.pid) {
                        Ok(Some(id)) => Persisted::Device(id),
                        Ok(None) => Persisted::Default,
                        Err(_) => Persisted::Unknown,
                    };
                    (p.pid, v)
                })
                .collect();
            let p = plan(&self.cfg, &self.rt, &devices, &procs, &sessions, &persisted);
            self.cfg.pre_apply(&p);
            let succeeded: Vec<bool> = p
                .actions
                .iter()
                .map(|a| match a {
                    Action::SetAppDevice { pid, device_id } => {
                        self.sys.set_app_device(*pid, device_id.as_deref()).is_ok()
                    }
                    Action::SetVolume { pid, volume } => self.sys.set_volume(*pid, *volume).is_ok(),
                    Action::SetSystemDefault { device_id } => {
                        self.sys.set_system_default(device_id).is_ok()
                    }
                })
                .collect();
            self.cfg.apply_plan(&p, &succeeded);
            self.rt.apply_plan(&self.cfg, &p, &succeeded, &sessions);
            p
        }

        /// The fixpoint check: the plan must become completely empty within 3 ticks and stay so.
        fn settle(&mut self) -> usize {
            let mut n = None;
            for i in 0..3 {
                if self.tick() == Plan::default() {
                    n = Some(i);
                    break;
                }
            }
            let n = n.expect("the plan did not become empty within 3 ticks");
            for _ in 0..2 {
                assert_eq!(self.tick(), Plan::default(), "plan is not stable");
            }
            n
        }

        fn set(pid: u32, id: Option<&str>) -> Action {
            Action::SetAppDevice {
                pid,
                device_id: id.map(str::to_string),
            }
        }
    }

    #[test]
    fn priority_falls_down_on_unplug_and_returns_on_replug() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg
            .rules
            .push(rule("vlc.exe", &[("hs80", "HS80"), ("bt", "BT")]));
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("hs80"))]);
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));

        s.set_present("hs80", false);
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("bt"))]);

        s.set_present("hs80", true);
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("hs80"))]);
    }

    #[test]
    fn matches_by_name_when_id_changes() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg
            .rules
            .push(rule("vlc.exe", &[("old-id", "Headset (CORSAIR HS80)")]));
        // The headset was re-paired: same name, new id "hs80".
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("hs80"))]);
        // A name match is only for present devices.
        let devices = s.sys.devices.clone();
        let refs = [dref("old-id", "Gone Device")];
        assert!(resolve(&refs, &devices).is_none());
    }

    #[test]
    fn resolve_none_sets_none() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        s.tick();
        s.set_present("hs80", false);
        assert_eq!(s.tick().actions, vec![Sim::set(200, None)]);
        assert!(s.tick().actions.is_empty());
    }

    #[test]
    fn scene_overrides_base_rule_and_off_clears_scene_only_apps() {
        let mut s = Sim::new();
        s.spawn(100, "genshinimpact.exe", 1.0);
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        s.cfg.scenes.push(scene(
            "game",
            vec![
                rule("vlc.exe", &[("bt", "BT")]),
                rule("genshinimpact.exe", &[("spk", "Speakers")]),
            ],
        ));
        let p = s.tick();
        assert_eq!(p.actions, vec![Sim::set(200, Some("hs80"))]);

        s.cfg.active_scene = Some("game".into());
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![Sim::set(100, Some("spk")), Sim::set(200, Some("bt"))]
        );

        // Scene off: VLC back to its base rule, Genshin (only in the scene) back to default.
        s.cfg.active_scene = None;
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![Sim::set(100, None), Sim::set(200, Some("hs80"))]
        );
        assert!(s.tick().actions.is_empty());
    }

    #[test]
    fn removing_or_disabling_a_rule_sets_none() {
        for disable in [true, false] {
            let mut s = Sim::new();
            s.spawn(200, "vlc.exe", 1.0);
            s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
            s.tick();
            if disable {
                s.cfg.rules[0].enabled = false;
            } else {
                s.cfg.rules.clear();
            }
            assert_eq!(
                s.tick().actions,
                vec![Sim::set(200, None)],
                "disable={disable}"
            );
        }
    }

    #[test]
    fn temporary_beats_rule_and_expires_with_the_pid() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        s.tick();
        s.temp("vlc.exe", dref("bt", "BT"), &[200]);
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("bt"))]);
        assert!(s.tick().actions.is_empty());

        // The pid exits: the temporary entry is dropped, the new pid follows the rule.
        s.kill(200);
        let p = s.tick();
        assert_eq!(p.expired_temporary, vec![AppKey::new("vlc.exe")]);
        assert!(s.rt.temporary.is_empty());
        s.spawn(201, "vlc.exe", 1.0);
        assert_eq!(s.tick().actions, vec![Sim::set(201, Some("hs80"))]);
    }

    #[test]
    fn temporary_without_rule_leaves_owned_app_on_default_next_time() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.temp("vlc.exe", dref("bt", "BT"), &[200]);
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("bt"))]);
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));
        s.kill(200);
        s.tick();
        s.spawn(201, "vlc.exe", 1.0);
        // Windows remembers the route by exe: pretend it carried over to the new pid.
        s.sys.persisted.insert(201, "bt".into());
        assert_eq!(s.tick().actions, vec![Sim::set(201, None)]);
    }

    #[test]
    fn idempotent() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        assert!(!s.tick().actions.is_empty());
        assert!(s.tick().actions.is_empty());
        assert!(s.tick().actions.is_empty());
    }

    #[test]
    fn every_pid_of_an_exe_is_routed() {
        let mut s = Sim::new();
        s.spawn(10, "chrome.exe", 1.0);
        s.spawn(11, "chrome.exe", 1.0);
        s.spawn(12, "chrome.exe", 1.0);
        s.cfg.rules.push(rule("chrome.exe", &[("bt", "BT")]));
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![
                Sim::set(10, Some("bt")),
                Sim::set(11, Some("bt")),
                Sim::set(12, Some("bt"))
            ]
        );
        assert_eq!(p.newly_owned, vec![AppKey::new("chrome.exe")]);
    }

    #[test]
    fn untouched_apps_are_never_touched() {
        let mut s = Sim::new();
        s.spawn(300, "chrome.exe", 1.0);
        // Windows Settings (or the user) routed chrome; Soundlane has no rule and never owned it.
        s.sys.persisted.insert(300, "mon".into());
        for _ in 0..3 {
            assert!(s.tick().actions.is_empty());
        }
        assert_eq!(s.sys.persisted.get(&300).map(String::as_str), Some("mon"));
        assert!(s.cfg.owned.is_empty());
    }

    #[test]
    fn owned_is_released_after_set_none_is_done() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        s.tick();
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));
        s.cfg.rules.clear();
        let p = s.tick();
        assert_eq!(p.actions, vec![Sim::set(200, None)]);
        assert!(
            p.released.is_empty(),
            "not before the Set None is confirmed"
        );
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));
        let p = s.tick();
        assert!(p.actions.is_empty());
        assert_eq!(p.released, vec![AppKey::new("vlc.exe")]);
        assert!(s.cfg.owned.is_empty());
    }

    #[test]
    fn owned_is_kept_while_a_scene_still_has_a_rule() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg
            .scenes
            .push(scene("movie", vec![rule("vlc.exe", &[("bt", "BT")])]));
        s.cfg.active_scene = Some("movie".into());
        s.tick();
        s.cfg.active_scene = None;
        s.tick();
        let p = s.tick();
        assert!(p.released.is_empty());
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));
    }

    #[test]
    fn volume_is_applied_once_per_session_and_again_for_a_new_one() {
        let mut s = Sim::new();
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.spawn(200, "vlc.exe", 1.0);
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![Action::SetVolume {
                pid: 200,
                volume: 0.3
            }]
        );
        assert!(p.volume_updates.is_empty(), "first sight records nothing");
        // Applied exactly once.
        for _ in 0..3 {
            let p = s.tick();
            assert!(p.actions.is_empty());
            assert!(
                p.volume_updates.is_empty(),
                "our own apply is not a user change"
            );
        }
        // Routing to another device creates a new session (pid, device): applied again.
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        let p = s.tick();
        assert_eq!(p.actions, vec![Sim::set(200, Some("hs80"))]);
        // The mock moved the session to hs80 and kept 0.3, so nothing differs. Make Windows reset it.
        s.sys.sessions[0].volume = 1.0;
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![Action::SetVolume {
                pid: 200,
                volume: 0.3
            }]
        );
        assert!(p.volume_updates.is_empty());
    }

    #[test]
    fn volume_changes_after_first_sight_are_remembered() {
        let mut s = Sim::new();
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.spawn(200, "vlc.exe", 0.3);
        s.tick();
        s.sys.sessions[0].volume = 0.6; // user drags the Windows mixer
        let p = s.tick();
        assert_eq!(p.volume_updates, vec![(AppKey::new("vlc.exe"), 0.6)]);
        assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.6);
        assert!(s.tick().volume_updates.is_empty());
    }

    #[test]
    fn volume_memory_can_be_turned_off() {
        let mut s = Sim::new();
        s.cfg.remember_volume = false;
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.spawn(200, "vlc.exe", 1.0);
        assert!(s.tick().actions.is_empty());
    }

    #[test]
    fn scene_system_default_is_applied_once_per_activation() {
        let mut s = Sim::new();
        let mut sc = scene("movie", vec![]);
        sc.system_default = Some(dref("bt", "BT"));
        s.cfg.scenes.push(sc);
        s.cfg.active_scene = Some("movie".into());
        assert_eq!(
            s.tick().actions,
            vec![Action::SetSystemDefault {
                device_id: "bt".into()
            }]
        );
        // The user picks something else by hand: we do not fight it.
        s.sys.set_system_default("spk").unwrap();
        assert!(s.tick().actions.is_empty());
        // Deactivate and reactivate: applied again.
        s.cfg.active_scene = None;
        s.tick();
        s.cfg.active_scene = Some("movie".into());
        assert_eq!(s.tick().actions.len(), 1);
    }

    fn default_id(s: &Sim) -> Option<String> {
        s.sys
            .devices
            .iter()
            .find(|d| d.is_default)
            .map(|d| d.id.clone())
    }

    /// A sim with the given scenes, each setting one system default. The mock starts on `spk`.
    fn with_default_scenes(scenes: &[(&str, &str)]) -> Sim {
        let mut s = Sim::new();
        for (id, device) in scenes {
            let mut sc = scene(id, vec![]);
            sc.system_default = Some(dref(device, device));
            s.cfg.scenes.push(sc);
        }
        s
    }

    fn activate(s: &mut Sim, id: Option<&str>) {
        s.cfg.active_scene = id.map(str::to_string);
        s.settle();
    }

    #[test]
    fn turning_a_scene_off_gives_the_old_default_back() {
        let mut s = with_default_scenes(&[("game", "bt")]);
        s.cfg.active_scene = Some("game".into());
        let p = s.tick();
        assert_eq!(p.save_default.map(|d| d.id), Some("spk".into()));
        s.settle();
        assert_eq!(default_id(&s).as_deref(), Some("bt"));
        s.cfg.active_scene = None;
        let p = s.tick();
        assert!(p.restore_default);
        assert_eq!(
            p.actions,
            vec![Action::SetSystemDefault {
                device_id: "spk".into()
            }]
        );
        s.settle();
        assert_eq!(default_id(&s).as_deref(), Some("spk"));
        assert_eq!(s.cfg.default_before_scene, None);
    }

    #[test]
    fn switching_scenes_and_restarting_keep_the_original_default() {
        let mut s = with_default_scenes(&[("a", "bt"), ("b", "hs80")]);
        activate(&mut s, Some("a"));
        activate(&mut s, Some("b"));
        // Restart: the runtime is gone, the config is not.
        s.rt = Runtime::default();
        s.settle();
        assert_eq!(
            s.cfg.default_before_scene.as_ref().map(|d| d.id.as_str()),
            Some("spk")
        );
        // A scene without a system default also gives it back.
        s.cfg.scenes.push(scene("plain", vec![]));
        activate(&mut s, Some("plain"));
        assert_eq!(default_id(&s).as_deref(), Some("spk"));
        // And the next activation applies again.
        activate(&mut s, Some("a"));
        assert_eq!(default_id(&s).as_deref(), Some("bt"));
    }

    #[test]
    fn a_vanished_old_default_is_forgotten() {
        let mut s = with_default_scenes(&[("game", "bt")]);
        activate(&mut s, Some("game"));
        s.set_present("spk", false);
        s.cfg.active_scene = None;
        let p = s.tick();
        assert!(p.forget_default && p.actions.is_empty(), "{p:?}");
        assert_eq!(s.cfg.default_before_scene, None);
        s.set_present("spk", true);
        s.settle();
        assert_eq!(default_id(&s).as_deref(), Some("bt"), "not switched later");
    }

    #[test]
    fn a_failed_restore_is_retried() {
        let mut s = with_default_scenes(&[("game", "bt")]);
        activate(&mut s, Some("game"));
        s.sys.fail_system_default = true;
        s.cfg.active_scene = None;
        for _ in 0..3 {
            assert!(s.tick().restore_default);
            assert!(s.cfg.default_before_scene.is_some());
        }
        s.sys.fail_system_default = false;
        s.settle();
        assert_eq!(default_id(&s).as_deref(), Some("spk"));
        assert_eq!(s.cfg.default_before_scene, None);
    }

    #[test]
    fn the_remembered_default_is_kept_when_no_device_is_listed() {
        let cfg = Config {
            default_before_scene: Some(dref("spk", "Speakers")),
            ..Config::default()
        };
        assert_eq!(default_step(&cfg, None, &[]), DefaultStep::Nothing);
    }

    #[test]
    fn disabled_override_removes_the_base_rule_in_that_scene() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        let mut off = rule("vlc.exe", &[("bt", "BT")]);
        off.enabled = false;
        s.cfg.scenes.push(scene("quiet", vec![off]));
        s.tick();
        s.cfg.active_scene = Some("quiet".into());
        assert_eq!(s.tick().actions, vec![Sim::set(200, None)]);
    }

    // ---- fixpoint harness: plan -> execute on the mock -> fold -> the plan must run dry ----

    fn both_modes() -> [Sim; 2] {
        [Sim::new(), Sim::per_exe()]
    }

    fn route_of(s: &mut Sim, pid: u32) -> Option<String> {
        s.sys.persisted(pid).unwrap()
    }

    #[test]
    fn fixpoint_multi_pid_app_with_a_rule() {
        for mut s in both_modes() {
            s.spawn(10, "chrome.exe", 1.0);
            s.spawn(11, "chrome.exe", 1.0);
            s.cfg.rules.push(rule("chrome.exe", &[("bt", "BT")]));
            let p = s.tick();
            assert_eq!(p.actions.len(), 2, "per_exe={}", s.sys.per_exe);
            s.settle();
            assert_eq!(route_of(&mut s, 10).as_deref(), Some("bt"));
            assert_eq!(route_of(&mut s, 11).as_deref(), Some("bt"));
            // A new process of the exe joins later.
            s.spawn(12, "chrome.exe", 1.0);
            s.settle();
            assert_eq!(route_of(&mut s, 12).as_deref(), Some("bt"));
        }
    }

    #[test]
    fn fixpoint_multi_pid_app_with_a_temporary_route() {
        for mut s in both_modes() {
            s.spawn(10, "chrome.exe", 1.0);
            s.spawn(11, "chrome.exe", 1.0);
            s.spawn(20, "vlc.exe", 1.0);
            s.cfg.rules.push(rule("chrome.exe", &[("hs80", "HS80")]));
            s.settle();
            s.temp("chrome.exe", dref("bt", "BT"), &[10]);
            let p = s.tick();
            assert_eq!(
                p.actions,
                vec![Sim::set(10, Some("bt")), Sim::set(11, Some("bt"))]
            );
            s.settle();

            // A pid that joins while the route is active follows it (pid 10 is still alive).
            s.spawn(12, "chrome.exe", 1.0);
            s.settle();
            assert_eq!(route_of(&mut s, 12).as_deref(), Some("bt"));

            // Pid 10 exits: the route expires although 11 and 12 live on; they go back to the rule.
            s.kill(10);
            let p = s.tick();
            assert_eq!(p.expired_temporary, vec![AppKey::new("chrome.exe")]);
            assert!(s.rt.temporary.is_empty());
            s.settle();
            assert_eq!(route_of(&mut s, 11).as_deref(), Some("hs80"));
            assert_eq!(route_of(&mut s, 12).as_deref(), Some("hs80"));
            assert!(route_of(&mut s, 20).is_none(), "other apps untouched");
        }
    }

    #[test]
    fn temporary_lives_while_any_of_its_pids_is_alive() {
        let mut s = Sim::new();
        s.spawn(10, "chrome.exe", 1.0);
        s.spawn(11, "chrome.exe", 1.0);
        s.temp("chrome.exe", dref("bt", "BT"), &[10, 11]);
        s.settle();
        s.kill(10);
        // Pid 11 is still one of the route's pids.
        let p = s.tick();
        assert!(p.expired_temporary.is_empty());
        assert_eq!(s.rt.temporary.len(), 1);
        s.kill(11);
        assert_eq!(s.tick().expired_temporary.len(), 1);
    }

    #[test]
    fn temporary_is_not_revived_by_a_reused_pid() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.temp("vlc.exe", dref("bt", "BT"), &[200]);
        s.settle();
        s.kill(200);
        // The OS hands pid 200 to another exe before the next tick.
        s.spawn(200, "notepad.exe", 1.0);
        let p = s.tick();
        assert_eq!(p.expired_temporary, vec![AppKey::new("vlc.exe")]);
        assert!(p.actions.is_empty(), "{p:?}");
        s.spawn(201, "vlc.exe", 1.0);
        s.settle();
        assert!(route_of(&mut s, 201).is_none() || s.sys.per_exe);
    }

    #[test]
    fn fixpoint_owned_app_whose_rule_was_deleted() {
        for mut s in both_modes() {
            s.spawn(10, "chrome.exe", 1.0);
            s.spawn(11, "chrome.exe", 1.0);
            s.cfg.rules.push(rule("chrome.exe", &[("bt", "BT")]));
            s.settle();
            assert!(s.cfg.owned.contains(&AppKey::new("chrome.exe")));
            s.cfg.rules.clear();
            s.settle();
            assert!(s.cfg.owned.is_empty(), "released");
            assert!(route_of(&mut s, 10).is_none());
            assert!(route_of(&mut s, 11).is_none());
        }
    }

    #[test]
    fn per_exe_route_outlives_the_process_and_is_undone_for_the_new_pid() {
        let mut s = Sim::per_exe();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        s.settle();
        s.cfg.rules.clear();
        s.kill(200);
        s.settle(); // nothing alive: nothing to do, still owned
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));
        // VLC starts again: Windows still routes it to hs80, we undo it.
        s.spawn(201, "vlc.exe", 1.0);
        assert_eq!(s.tick().actions, vec![Sim::set(201, None)]);
        s.settle();
        assert!(s.cfg.owned.is_empty());
    }

    #[test]
    fn a_failed_get_means_no_action_and_no_release() {
        let mut s = Sim::new();
        s.spawn(10, "chrome.exe", 1.0);
        s.spawn(11, "chrome.exe", 1.0);
        s.cfg.owned.insert(AppKey::new("chrome.exe"));
        s.sys.persisted.insert(10, "bt".into());
        s.sys.persisted.insert(11, "bt".into());
        s.sys.fail_get.insert(11);
        // Pid 10 is undone; pid 11 is unknown: untouched, and the app is not released.
        assert_eq!(s.tick().actions, vec![Sim::set(10, None)]);
        for _ in 0..2 {
            let p = s.tick();
            assert!(p.actions.is_empty(), "{p:?}");
            assert!(p.released.is_empty());
        }
        assert!(s.cfg.owned.contains(&AppKey::new("chrome.exe")));
        assert_eq!(s.sys.persisted.get(&11).map(String::as_str), Some("bt"));
        // Get works again: pid 11 is undone and the app released.
        s.sys.fail_get.clear();
        assert_eq!(s.tick().actions, vec![Sim::set(11, None)]);
        s.settle();
        assert!(s.cfg.owned.is_empty());
    }

    #[test]
    fn a_failed_get_with_a_rule_sets_nothing_blind() {
        let mut s = Sim::new();
        s.spawn(10, "chrome.exe", 1.0);
        s.spawn(11, "chrome.exe", 1.0);
        s.cfg.rules.push(rule("chrome.exe", &[("bt", "BT")]));
        s.sys.fail_get.insert(11);
        assert_eq!(s.tick().actions, vec![Sim::set(10, Some("bt"))]);
        assert!(s.tick().actions.is_empty());
        s.sys.fail_get.clear();
        assert_eq!(s.tick().actions, vec![Sim::set(11, Some("bt"))]);
        s.settle();
    }

    #[test]
    fn a_missing_pid_in_the_map_is_unknown() {
        let mut s = Sim::new();
        s.spawn(10, "chrome.exe", 1.0);
        s.cfg.rules.push(rule("chrome.exe", &[("bt", "BT")]));
        let devices = s.sys.devices().unwrap();
        let procs = s.sys.snapshot().unwrap();
        let p = plan(&s.cfg, &s.rt, &devices, &procs, &[], &HashMap::new());
        assert!(p.actions.is_empty() && p.newly_owned.is_empty());
    }

    #[test]
    fn a_failed_set_is_retried_and_corrupts_nothing() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.cfg.rules.push(rule("vlc.exe", &[("hs80", "HS80")]));
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.sys.fail_set.insert(200);
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![
                Sim::set(200, Some("hs80")),
                Action::SetVolume {
                    pid: 200,
                    volume: 0.3
                }
            ]
        );
        // Owned up front (crash safety), even though the Set failed.
        assert!(s.cfg.owned.contains(&AppKey::new("vlc.exe")));
        for _ in 0..3 {
            // Exactly the retry, nothing else; the volume is applied once and not recorded.
            assert_eq!(s.tick().actions, vec![Sim::set(200, Some("hs80"))]);
            assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.3);
        }
        assert!(route_of(&mut s, 200).is_none());
        s.sys.fail_set.clear();
        s.settle();
        assert_eq!(route_of(&mut s, 200).as_deref(), Some("hs80"));
        assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.3);
        assert_eq!(s.sys.sessions[0].volume, 0.3);
    }

    #[test]
    fn a_failed_set_volume_is_retried_and_not_recorded() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.spawn(201, "vlc.exe", 0.9);
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.sys.fail_set_volume.insert(200);
        let want = vec![Action::SetVolume {
            pid: 200,
            volume: 0.3,
        }];
        let first = s.tick();
        assert!(first.actions.contains(&want[0]));
        for _ in 0..3 {
            let p = s.tick();
            assert_eq!(p.actions, want);
            assert!(p.volume_updates.is_empty());
            assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.3);
        }
        s.sys.fail_set_volume.clear();
        assert_eq!(s.tick().actions, want);
        s.settle();
        assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.3);
    }

    #[test]
    fn a_failed_set_volume_holds_back_other_volume_changes_until_it_works() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 0.3);
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.tick();
        s.spawn(300, "chrome.exe", 1.0);
        s.cfg.volumes.insert(AppKey::new("chrome.exe"), 0.5);
        s.sys.fail_set_volume.insert(300);
        s.sys.sessions[0].volume = 0.6; // the user drags VLC meanwhile
        let p = s.tick();
        assert_eq!(p.volume_updates.len(), 1);
        assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.3, "held back");
        s.sys.fail_set_volume.clear();
        let p = s.tick();
        assert_eq!(p.volume_updates, vec![(AppKey::new("vlc.exe"), 0.6)]);
        assert_eq!(s.cfg.volumes[&AppKey::new("vlc.exe")], 0.6);
        s.settle();
    }

    #[test]
    fn two_sessions_of_the_same_pid_and_device_are_merged() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 0.5);
        let mut second = s.sys.sessions[0].clone();
        second.volume = 1.0;
        s.sys.sessions.push(second);

        // Without a remembered volume: no flapping volume updates.
        s.settle();

        // With one: a single SetVolume for the pid, then quiet.
        s.cfg.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        s.rt = Runtime::default();
        let p = s.tick();
        assert_eq!(
            p.actions,
            vec![Action::SetVolume {
                pid: 200,
                volume: 0.3
            }]
        );
        s.settle();
        assert!(s.sys.sessions.iter().all(|x| x.volume == 0.3));
    }

    #[test]
    fn merge_takes_the_max_volume_and_mutes_only_if_all_are_muted() {
        let base = SessionInfo {
            pid: 1,
            app: AppKey::new("a.exe"),
            label: "a".into(),
            device_id: "Dev".into(),
            volume: 0.2,
            muted: true,
        };
        let mut b = base.clone();
        b.volume = 0.7;
        b.device_id = "dev".into(); // same device, other spelling
        let mut c = base.clone();
        c.device_id = "other".into();
        let merged = merge_sessions(&[base.clone(), b.clone(), c]);
        assert_eq!(merged.len(), 2);
        assert_eq!((merged[0].volume, merged[0].muted), (0.7, true));
        b.muted = false;
        let merged = merge_sessions(&[base, b]);
        assert_eq!((merged.len(), merged[0].muted), (1, false));
    }

    #[test]
    fn fixpoint_scenes_a_b_a_reapply_the_system_default() {
        let mut s = Sim::new();
        let mut a = scene("a", vec![]);
        a.system_default = Some(dref("bt", "BT"));
        let mut b = scene("b", vec![]);
        b.system_default = Some(dref("hs80", "HS80"));
        s.cfg.scenes = vec![a, b];
        let default_id = |s: &Sim| {
            s.sys
                .devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.id.clone())
        };
        let sd = |id: &str| Action::SetSystemDefault {
            device_id: id.into(),
        };
        for (scene_id, dev) in [("a", "bt"), ("b", "hs80"), ("a", "bt")] {
            s.cfg.active_scene = Some(scene_id.into());
            assert_eq!(s.tick().actions, vec![sd(dev)], "scene {scene_id}");
            s.settle();
            assert_eq!(default_id(&s).as_deref(), Some(dev));
        }
    }

    #[test]
    fn a_failed_system_default_is_retried() {
        let mut s = Sim::new();
        let mut a = scene("a", vec![]);
        a.system_default = Some(dref("bt", "BT"));
        s.cfg.scenes.push(a);
        s.cfg.active_scene = Some("a".into());
        s.sys.fail_system_default = true;
        for _ in 0..3 {
            assert_eq!(s.tick().actions.len(), 1);
            assert_eq!(s.rt.scene_default_applied, None);
        }
        s.sys.fail_system_default = false;
        assert_eq!(s.tick().actions.len(), 1);
        assert_eq!(s.rt.scene_default_applied.as_deref(), Some("a"));
        s.settle();
    }

    #[test]
    fn missing_succeeded_flags_count_as_failed() {
        let mut cfg = Config::default();
        let mut sc = scene("a", vec![]);
        sc.system_default = Some(dref("bt", "BT"));
        cfg.scenes.push(sc);
        cfg.active_scene = Some("a".into());
        let p = Plan {
            actions: vec![Action::SetSystemDefault {
                device_id: "bt".into(),
            }],
            ..Plan::default()
        };
        let mut rt = Runtime::default();
        rt.apply_plan(&cfg, &p, &[], &[]);
        assert_eq!(rt.scene_default_applied, None);
        rt.apply_plan(&cfg, &p, &[true], &[]);
        assert_eq!(rt.scene_default_applied.as_deref(), Some("a"));
    }

    #[test]
    fn device_ids_match_case_insensitively_everywhere() {
        for mut s in both_modes() {
            s.spawn(200, "vlc.exe", 1.0);
            // The rule was saved in one spelling, the enumerator uses another.
            s.cfg.rules.push(rule("vlc.exe", &[("HS80", "x")]));
            assert_eq!(s.tick().actions, vec![Sim::set(200, Some("hs80"))]);
            // Windows reports the route in yet another spelling: still no action.
            if s.sys.per_exe {
                s.sys
                    .persisted_exe
                    .insert(AppKey::new("vlc.exe"), "Hs80".into());
            } else {
                s.sys.persisted.insert(200, "HS80".into());
            }
            s.settle();
        }
    }
}
