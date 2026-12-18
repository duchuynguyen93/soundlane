//! The pure rule engine (plan section 3). `plan` looks at the world and says what to do; the
//! caller executes the actions, then feeds the result back with [`Config::apply_plan`] and
//! [`Runtime::apply_plan`]. No I/O in here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::model::{
    Action, AppKey, Config, Device, DeviceRef, ProcInfo, Rule, Runtime, SessionInfo,
};
use crate::resolve::resolve;

/// Volume differences below this are noise (Windows quantises to ~1/65535, UI sliders to 1%).
const VOLUME_EPS: f32 = 0.005;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub actions: Vec<Action>,
    /// Apps that got a route from this plan: add to `Config::owned`.
    pub newly_owned: Vec<AppKey>,
    /// Remember these volumes in `Config::volumes` (caller debounces the disk write).
    pub volume_updates: Vec<(AppKey, f32)>,
    /// Apps whose route is fully undone and that have no rule left: remove from `Config::owned`.
    pub released: Vec<AppKey>,
    /// Pids in `Runtime::temporary` that no longer exist: remove them.
    pub expired_temporary: Vec<u32>,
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

enum Target {
    /// Not ours to touch.
    Skip,
    /// `None` = system default.
    Device(Option<String>),
}

pub fn plan(
    config: &Config,
    runtime: &Runtime,
    devices: &[Device],
    procs: &[ProcInfo],
    sessions: &[SessionInfo],
    current_persisted: &HashMap<u32, Option<String>>,
) -> Plan {
    let mut out = Plan::default();
    let live: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
    out.expired_temporary = runtime
        .temporary
        .keys()
        .copied()
        .filter(|pid| !live.contains(pid))
        .collect();

    // Scene change of the system default device: once per activation.
    if let Some(scene) = config
        .active_scene
        .as_deref()
        .and_then(|id| config.scenes.iter().find(|s| s.id == id))
        && let Some(want) = &scene.system_default
        && runtime.scene_default_applied.as_deref() != Some(scene.id.as_str())
        && let Some(d) = resolve(std::slice::from_ref(want), devices)
    {
        out.actions.push(Action::SetSystemDefault {
            device_id: d.id.clone(),
        });
    }

    let rules = effective_rules(config);
    let any_rule = apps_with_any_rule(config);

    // Per app: do all live pids already sit on the system default?
    let mut all_clear: BTreeMap<&AppKey, bool> = BTreeMap::new();
    let mut has_temp: BTreeSet<&AppKey> = BTreeSet::new();

    for p in procs {
        let owned = config.owned.contains(&p.app);
        let current = current_persisted.get(&p.pid).cloned().flatten();
        let temp = runtime.temporary.get(&p.pid);
        if temp.is_some() {
            has_temp.insert(&p.app);
        }
        let target = if let Some(t) = temp {
            // "Only this time" beats any rule. Absent device => default, but only for apps we own.
            match resolve(std::slice::from_ref(t), devices) {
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
        let clear = all_clear.entry(&p.app).or_insert(true);
        if current.is_some() {
            *clear = false;
        }
        if want != current {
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
            && !has_temp.contains(app)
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
    for s in sessions {
        let key = (s.pid, s.device_id.clone());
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
    /// Fold a plan into the config. Returns whether anything changed (=> save).
    pub fn apply_plan(&mut self, plan: &Plan) -> bool {
        let mut changed = false;
        for app in &plan.newly_owned {
            changed |= self.owned.insert(app.clone());
        }
        for app in &plan.released {
            changed |= self.owned.remove(app);
        }
        for (app, v) in &plan.volume_updates {
            if self.volumes.insert(app.clone(), *v) != Some(*v) {
                changed = true;
            }
        }
        changed
    }
}

impl Runtime {
    /// Fold a plan and the sessions it was made from into the runtime state.
    pub fn apply_plan(&mut self, config: &Config, plan: &Plan, sessions: &[SessionInfo]) {
        for pid in &plan.expired_temporary {
            self.temporary.remove(pid);
        }
        if plan
            .actions
            .iter()
            .any(|a| matches!(a, Action::SetSystemDefault { .. }))
        {
            self.scene_default_applied = config.active_scene.clone();
        } else if config.active_scene.is_none() {
            self.scene_default_applied = None;
        }
        let applied: HashMap<u32, f32> = plan
            .actions
            .iter()
            .filter_map(|a| match a {
                Action::SetVolume { pid, volume } => Some((*pid, *volume)),
                _ => None,
            })
            .collect();
        let mut seen = HashSet::new();
        let mut last = HashMap::new();
        for s in sessions {
            let key = (s.pid, s.device_id.clone());
            let first = !self.seen_sessions.contains(&key);
            let v = match applied.get(&s.pid) {
                Some(v) if first => *v,
                _ => s.volume,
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

        fn spawn(&mut self, pid: u32, exe: &str, volume: f32) {
            self.sys.procs.push(ProcInfo {
                pid,
                app: AppKey::new(exe),
            });
            self.sys.sessions.push(SessionInfo {
                pid,
                app: AppKey::new(exe),
                label: exe.into(),
                device_id: "spk".into(),
                volume,
                muted: false,
            });
        }

        fn kill(&mut self, pid: u32) {
            self.sys.procs.retain(|p| p.pid != pid);
            self.sys.sessions.retain(|s| s.pid != pid);
            self.sys.persisted.remove(&pid);
        }

        fn set_present(&mut self, id: &str, present: bool) {
            for d in &mut self.sys.devices {
                if d.id == id {
                    d.present = present;
                }
            }
        }

        fn plan(&mut self) -> Plan {
            let devices = self.sys.devices().unwrap();
            let procs = self.sys.snapshot().unwrap();
            let sessions = self.sys.sessions().unwrap();
            let persisted: HashMap<u32, Option<String>> = procs
                .iter()
                .map(|p| (p.pid, self.sys.persisted(p.pid).unwrap()))
                .collect();
            plan(&self.cfg, &self.rt, &devices, &procs, &sessions, &persisted)
        }

        /// One engine tick: plan, execute on the mock, fold back. Returns the plan.
        fn tick(&mut self) -> Plan {
            let p = self.plan();
            let sessions = self.sys.sessions().unwrap();
            for a in &p.actions {
                match a {
                    Action::SetAppDevice { pid, device_id } => {
                        self.sys.set_app_device(*pid, device_id.as_deref()).unwrap();
                    }
                    Action::SetVolume { pid, volume } => {
                        self.sys.set_volume(*pid, *volume).unwrap();
                    }
                    Action::SetSystemDefault { device_id } => {
                        self.sys.set_system_default(device_id).unwrap();
                    }
                }
            }
            self.cfg.apply_plan(&p);
            self.rt.apply_plan(&self.cfg, &p, &sessions);
            p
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
        s.rt.temporary.insert(200, dref("bt", "BT"));
        assert_eq!(s.tick().actions, vec![Sim::set(200, Some("bt"))]);
        assert!(s.tick().actions.is_empty());

        // The pid exits: the temporary entry is dropped, the new pid follows the rule.
        s.kill(200);
        let p = s.tick();
        assert_eq!(p.expired_temporary, vec![200]);
        assert!(s.rt.temporary.is_empty());
        s.spawn(201, "vlc.exe", 1.0);
        assert_eq!(s.tick().actions, vec![Sim::set(201, Some("hs80"))]);
    }

    #[test]
    fn temporary_without_rule_leaves_owned_app_on_default_next_time() {
        let mut s = Sim::new();
        s.spawn(200, "vlc.exe", 1.0);
        s.rt.temporary.insert(200, dref("bt", "BT"));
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
}
