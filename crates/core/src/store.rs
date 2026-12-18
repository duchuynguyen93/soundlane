//! JSON config store. Writes go to a temp file in the same directory, then a rename over the
//! target, so a crash never leaves half a file.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::model::Config;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("io error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("config file {path} is not valid: {source}")]
    Corrupt {
        path: PathBuf,
        source: serde_json::Error,
    },
}

#[derive(Clone, Debug)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Missing file => default config. Unreadable or invalid file => error.
    pub fn load(&self) -> Result<Config, StoreError> {
        let bytes = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
            Err(source) => {
                return Err(StoreError::Io {
                    path: self.path.clone(),
                    source,
                });
            }
        };
        serde_json::from_slice(&bytes).map_err(|source| StoreError::Corrupt {
            path: self.path.clone(),
            source,
        })
    }

    /// Like [`Store::load`], but an invalid file is moved to `<name>.bad` and the default config
    /// is returned, so the app always starts.
    pub fn load_or_default(&self) -> Config {
        match self.load() {
            Ok(c) => c,
            Err(StoreError::Corrupt { .. }) => {
                let mut bad = self.path.as_os_str().to_owned();
                bad.push(".bad");
                let _ = std::fs::rename(&self.path, PathBuf::from(bad));
                Config::default()
            }
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self, config: &Config) -> Result<(), StoreError> {
        let io = |source| StoreError::Io {
            path: self.path.clone(),
            source,
        };
        let bytes = serde_json::to_vec_pretty(config).map_err(|e| io(e.into()))?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let mut tmp = self.path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let result = (|| {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            std::fs::rename(&tmp, &self.path)
        })();
        result.map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            io(e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppKey, DeviceRef, Rule};

    #[test]
    fn missing_file_is_default_and_roundtrip_works() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("sub").join("config.json"));
        assert_eq!(store.load().unwrap(), Config::default());

        let mut c = Config::default();
        c.rules.push(Rule {
            app: AppKey::new("VLC.exe"),
            label: "VLC".into(),
            devices: vec![DeviceRef {
                id: "{0.0.0}.{a}".into(),
                name: "Headphones".into(),
            }],
            enabled: true,
        });
        c.volumes.insert(AppKey::new("vlc.exe"), 0.3);
        c.owned.insert(AppKey::new("vlc.exe"));
        store.save(&c).unwrap();
        assert_eq!(store.load().unwrap(), c);
        assert!(!dir.path().join("sub").join("config.json.tmp").exists());
        // AppKey is normalised on the way in and out.
        let text = std::fs::read_to_string(store.path()).unwrap();
        assert!(text.contains("\"vlc.exe\""), "{text}");
    }

    #[test]
    fn corrupt_file_is_reported_and_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, b"{ not json").unwrap();
        let store = Store::new(&path);
        assert!(matches!(store.load(), Err(StoreError::Corrupt { .. })));
        assert_eq!(store.load_or_default(), Config::default());
        assert!(dir.path().join("config.json.bad").exists());
        assert!(!path.exists());
    }

    #[test]
    fn overwrite_replaces_previous_content() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("config.json"));
        let mut c = Config::default();
        store.save(&c).unwrap();
        c.remember_volume = false;
        store.save(&c).unwrap();
        assert!(!store.load().unwrap().remember_volume);
    }
}
