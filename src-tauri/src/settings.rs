mod repair;
pub(crate) mod storage;

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::ask::domain::AskKeys;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub panel: Panel,
    pub service: Service,
    pub stop_agents_on_quit: bool,
    pub onboarding: Onboarding,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Service {
    pub data_root: Option<PathBuf>,
    pub instance: Option<String>,
    pub port: Option<u16>,
    #[serde(rename = "claude")]
    pub folder_agent: FolderAgentService,
}

pub const FOLDER_AGENT: &str = "claude";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FolderAgentService {
    pub configuration_directory: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Onboarding {
    pub completed: bool,
    pub agent: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Panel {
    pub width: f64,
    pub height: Option<f64>,
    pub min_width: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask_keys: Option<String>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            width: 420.0,
            height: None,
            min_width: 420.0,
            ask_keys: None,
        }
    }
}

impl Panel {
    pub fn asks_with(&self) -> AskKeys {
        self.ask_keys
            .as_deref()
            .and_then(AskKeys::named)
            .unwrap_or_default()
    }
}

pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Settings;

    fn load_service(&self) -> io::Result<Service>;

    fn load_panel(&self) -> io::Result<Panel>;

    fn update(&self, change: &mut dyn FnMut(&mut Settings)) -> io::Result<Settings>;
}

pub struct SettingsFile {
    path: Option<PathBuf>,
    storage: Arc<dyn storage::Storage>,
}

impl SettingsFile {
    pub fn at(config_root: Option<PathBuf>) -> Self {
        Self {
            storage: Arc::new(
                config_root
                    .as_deref()
                    .map(storage::FileStorage::repairing)
                    .unwrap_or_default(),
            ),
            path: config_root.map(|root| root.join("settings.json")),
        }
    }
}

impl SettingsFile {
    fn readable(&self) -> io::Result<Settings> {
        let path = self.path.as_ref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "settings directory unavailable")
        })?;
        match read_from(path, &*self.storage) {
            Found::Settings(settings) => Ok(settings),
            Found::Absent => Ok(Settings::default()),
            Found::Unusable(error) => Err(error),
        }
    }
}

impl SettingsStore for SettingsFile {
    fn load(&self) -> Settings {
        match &self.path {
            Some(path) => load_from(path, &*self.storage),
            None => Settings::default(),
        }
    }

    fn load_service(&self) -> io::Result<Service> {
        self.readable().map(|settings| settings.service)
    }

    fn load_panel(&self) -> io::Result<Panel> {
        self.readable().map(|settings| settings.panel)
    }

    fn update(&self, change: &mut dyn FnMut(&mut Settings)) -> io::Result<Settings> {
        let path = self.path.as_ref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "settings directory unavailable")
        })?;
        update_in(path, &*self.storage, change)
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    pub(crate) struct InMemorySettings {
        pub(crate) store: SettingsFile,
        pub(crate) storage: Arc<storage::MemoryStorage>,
        pub(crate) path: PathBuf,
    }

    pub(crate) fn in_memory() -> InMemorySettings {
        let storage = Arc::new(storage::MemoryStorage::default());
        let path = PathBuf::from("settings.json");
        InMemorySettings {
            store: SettingsFile {
                path: Some(path.clone()),
                storage: storage.clone(),
            },
            storage,
            path,
        }
    }
}

enum Found {
    Settings(Settings),
    Absent,
    Unusable(io::Error),
}

fn read_from(path: &Path, store: &dyn storage::Storage) -> Found {
    match store.read(path) {
        Ok(raw) => match parse(&raw) {
            Ok(settings) => Found::Settings(settings),
            Err(error) => Found::Unusable(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is not valid settings: {error}", path.display()),
            )),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Found::Absent,
        Err(error) => Found::Unusable(io::Error::new(
            error.kind(),
            format!("could not read {}: {error}", path.display()),
        )),
    }
}

fn load_from(path: &Path, store: &dyn storage::Storage) -> Settings {
    match read_from(path, store) {
        Found::Settings(settings) => settings,
        Found::Absent => {
            let settings = Settings::default();
            if let Err(error) = write(path, &settings, store) {
                eprintln!("[nessa] could not write {}: {error}", path.display());
            }
            settings
        }
        Found::Unusable(error) => {
            eprintln!("[nessa] {error}");
            Settings::default()
        }
    }
}

fn update_in(
    path: &Path,
    store: &dyn storage::Storage,
    change: impl FnOnce(&mut Settings),
) -> io::Result<Settings> {
    let _turn = store.exclusive(path)?;
    let mut settings = match read_from(path, store) {
        Found::Settings(settings) => settings,
        Found::Absent => Settings::default(),
        Found::Unusable(error) => return Err(error),
    };
    change(&mut settings);
    write(path, &settings, store)?;
    Ok(settings)
}

fn parse(raw: &str) -> Result<Settings, serde_json::Error> {
    serde_json::from_str(raw)
}

fn write(path: &Path, settings: &Settings, store: &dyn storage::Storage) -> io::Result<()> {
    let raw = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    store.write(path, format!("{raw}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage::MemoryStorage as FakeStorage;

    #[test]
    fn missing_keys_take_their_defaults() {
        let settings = parse("{}").unwrap();
        assert_eq!(settings.panel.width, 420.0);
        assert!(!settings.stop_agents_on_quit);
        assert!(settings.panel.height.is_none());
        assert!(!settings.onboarding.completed);
        assert_eq!(settings.onboarding.agent, None);
    }

    #[test]
    fn the_agent_setup_chose_survives_a_reload() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        let mut settings = load_from(&path, &store);
        settings.onboarding = Onboarding {
            completed: true,
            agent: Some("codex".into()),
        };
        write(&path, &settings, &store).unwrap();

        assert_eq!(
            load_from(&path, &store).onboarding.agent.as_deref(),
            Some("codex")
        );
        let written = store.files.lock().unwrap().get(&path).unwrap().clone();
        let raw = String::from_utf8(written).unwrap();
        assert!(raw.contains(r#""agent": "codex""#), "{raw}");
    }

    #[test]
    fn an_agent_name_this_build_does_not_know_is_kept_as_written() {
        let settings = parse(r#"{ "onboarding": { "agent": "gemini" } }"#).unwrap();
        assert_eq!(settings.onboarding.agent.as_deref(), Some("gemini"));
    }

    #[test]
    fn spec_holdask_006_settings_that_cannot_be_read_do_not_choose_keys() {
        let store = FakeStorage::default();
        store
            .files
            .lock()
            .unwrap()
            .insert(PathBuf::from("settings.json"), "{ broken".into());
        let file = SettingsFile {
            path: Some(PathBuf::from("settings.json")),
            storage: Arc::new(store),
        };
        assert!(file.load_panel().is_err());
    }

    #[test]
    fn spec_holdask_006_the_chosen_ask_keys_survive_a_reload() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        assert_eq!(
            load_from(&path, &store).panel.asks_with(),
            AskKeys::ControlOption
        );
        update_in(&path, &store, |settings| {
            settings.panel.ask_keys = Some(AskKeys::OptionCommand.name().into());
        })
        .unwrap();
        assert_eq!(
            load_from(&path, &store).panel.asks_with(),
            AskKeys::OptionCommand
        );
        let unknown = parse(r#"{ "panel": { "askKeys": "fn-space" } }"#).unwrap();
        assert_eq!(unknown.panel.asks_with(), AskKeys::ControlOption);
        assert_eq!(unknown.panel.ask_keys.as_deref(), Some("fn-space"));
    }

    #[test]
    fn a_completed_first_run_survives_a_reload() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        assert!(!load_from(&path, &store).onboarding.completed);

        let mut settings = load_from(&path, &store);
        settings.onboarding.completed = true;
        write(&path, &settings, &store).unwrap();

        assert!(load_from(&path, &store).onboarding.completed);
        let written = store.files.lock().unwrap().get(&path).unwrap().clone();
        let raw = String::from_utf8(written).unwrap();
        assert!(raw.contains(r#""completed": true"#), "{raw}");
        assert!(raw.contains(r#""onboarding""#), "{raw}");
    }

    #[test]
    fn camel_case_keys_round_trip() {
        let settings = parse(r#"{ "panel": { "width": 480, "minWidth": 400 } }"#).unwrap();
        assert_eq!(settings.panel.width, 480.0);
        assert_eq!(settings.panel.min_width, 400.0);
        assert!(settings.panel.height.is_none());
    }

    #[test]
    fn legacy_toggle_shortcut_is_ignored() {
        let settings =
            parse(r#"{ "toggleShortcut": "Alt+Space", "panel": { "width": 480 } }"#).unwrap();
        assert_eq!(settings.panel.width, 480.0);
    }

    #[test]
    fn a_malformed_file_is_an_error_not_a_default() {
        assert!(parse("{").is_err());
    }

    #[test]
    fn unreadable_or_invalid_settings_are_never_replaced() {
        let path = PathBuf::from("settings.json");
        for bytes in [b"not utf8 \xff".to_vec(), b"{".to_vec()] {
            let store = FakeStorage::default();
            store
                .files
                .lock()
                .unwrap()
                .insert(path.clone(), bytes.clone());
            assert_eq!(load_from(&path, &store).panel.width, 420.0);
            assert_eq!(store.files.lock().unwrap().get(&path), Some(&bytes));
        }
        let store = FakeStorage::default();
        store
            .files
            .lock()
            .unwrap()
            .insert(path.clone(), b"original".to_vec());
        *store.read_error.lock().unwrap() = Some(io::ErrorKind::PermissionDenied);
        load_from(&path, &store);
        assert_eq!(store.files.lock().unwrap().get(&path).unwrap(), b"original");
    }

    #[test]
    fn service_identity_defaults_only_when_settings_are_absent() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        let settings = SettingsFile {
            path: Some(path.clone()),
            storage: Arc::new(store),
        };

        assert_eq!(settings.load_service().unwrap().port, None);

        settings
            .storage
            .write(&path, br#"{"service":{"instance":"one","port":7443}}"#)
            .unwrap();
        let service = settings.load_service().unwrap();
        assert_eq!(service.instance.as_deref(), Some("one"));
        assert_eq!(service.port, Some(7443));
    }

    #[test]
    fn unreadable_or_malformed_settings_cannot_authorize_a_service_identity() {
        let path = PathBuf::from("settings.json");
        let malformed = Arc::new(FakeStorage::default());
        malformed.put(&path, b"{");
        let settings = SettingsFile {
            path: Some(path.clone()),
            storage: malformed.clone(),
        };
        assert_eq!(
            settings
                .load_service()
                .expect_err("malformed authority must stop service composition")
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(malformed.get(&path).as_deref(), Some(b"{".as_slice()));

        let unreadable = Arc::new(FakeStorage::default());
        let original = br#"{"service":{"instance":"one"}}"#;
        unreadable.put(&path, original);
        *unreadable.read_error.lock().unwrap() = Some(io::ErrorKind::PermissionDenied);
        let settings = SettingsFile {
            path: Some(path.clone()),
            storage: unreadable.clone(),
        };
        assert_eq!(
            settings
                .load_service()
                .expect_err("unreadable authority must stop service composition")
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(unreadable.get(&path).as_deref(), Some(original.as_slice()));
    }

    #[test]
    fn missing_settings_initialize_but_failed_replacement_preserves_prior_file() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        load_from(&path, &store);
        assert!(store.files.lock().unwrap().contains_key(&path));
        let original = store.files.lock().unwrap().get(&path).unwrap().clone();
        *store.write_error.lock().unwrap() = Some(io::ErrorKind::Interrupted);
        let changed = Settings {
            stop_agents_on_quit: true,
            ..Settings::default()
        };
        assert!(write(&path, &changed, &store).is_err());
        assert_eq!(store.files.lock().unwrap().get(&path), Some(&original));
        assert!(!load_from(&path, &store).stop_agents_on_quit);
    }

    #[test]
    fn an_update_refuses_a_malformed_file_and_leaves_its_bytes_alone() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        let original = br#"{ "panel": { "width": 640 }, "#.to_vec();
        store
            .files
            .lock()
            .unwrap()
            .insert(path.clone(), original.clone());

        let error = update_in(&path, &store, |settings| {
            settings.onboarding.completed = true;
        })
        .expect_err("defaults are not a basis for replacing a file that failed to parse");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(store.files.lock().unwrap().get(&path), Some(&original));
    }

    #[test]
    fn an_update_refuses_an_unreadable_file_even_when_the_write_would_succeed() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        let original = br#"{"stopAgentsOnQuit":true}"#.to_vec();
        store
            .files
            .lock()
            .unwrap()
            .insert(path.clone(), original.clone());
        *store.read_error.lock().unwrap() = Some(io::ErrorKind::PermissionDenied);

        let error = update_in(&path, &store, |settings| {
            settings.onboarding.completed = true;
        })
        .expect_err("a read that failed is not permission to write defaults");

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(store.files.lock().unwrap().get(&path), Some(&original));
    }

    #[test]
    fn every_update_reads_and_writes_inside_one_exclusive_turn() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        update_in(&path, &store, |settings| {
            settings.stop_agents_on_quit = true
        })
        .unwrap();
        assert_eq!(
            store
                .exclusive_turns
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn an_update_keeps_the_keys_it_did_not_change() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        write(
            &path,
            &Settings {
                panel: Panel {
                    width: 640.0,
                    height: Some(800.0),
                    min_width: 500.0,
                    ask_keys: None,
                },
                service: Service::default(),
                stop_agents_on_quit: true,
                onboarding: Onboarding::default(),
            },
            &store,
        )
        .unwrap();

        update_in(&path, &store, |settings| {
            settings.onboarding.completed = true;
        })
        .expect("a readable file takes the change");

        let saved = load_from(&path, &store);
        assert!(saved.onboarding.completed);
        assert_eq!(saved.panel.width, 640.0);
        assert_eq!(saved.panel.height, Some(800.0));
        assert_eq!(saved.panel.min_width, 500.0);
        assert!(saved.stop_agents_on_quit);
    }

    #[test]
    fn an_update_reports_the_value_it_wrote() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        write(
            &path,
            &Settings {
                stop_agents_on_quit: true,
                ..Settings::default()
            },
            &store,
        )
        .unwrap();

        let written = update_in(&path, &store, |settings| {
            settings.stop_agents_on_quit = !settings.stop_agents_on_quit;
        })
        .expect("a readable file takes the change");

        assert!(!written.stop_agents_on_quit);
        assert!(!load_from(&path, &store).stop_agents_on_quit);
    }

    #[test]
    fn an_update_writes_over_an_absent_file() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();

        update_in(&path, &store, |settings| {
            settings.onboarding.completed = true;
        })
        .expect("defaults are a legitimate basis when there is nothing on disk");

        assert!(load_from(&path, &store).onboarding.completed);
    }

    #[test]
    fn loading_valid_settings_does_not_rewrite_unchanged_content() {
        let path = PathBuf::from("settings.json");
        let store = FakeStorage::default();
        let original = br#"{"stopAgentsOnQuit":true}"#.to_vec();
        store
            .files
            .lock()
            .unwrap()
            .insert(path.clone(), original.clone());
        *store.write_error.lock().unwrap() = Some(io::ErrorKind::Other);
        assert!(load_from(&path, &store).stop_agents_on_quit);
        assert_eq!(store.files.lock().unwrap().get(&path), Some(&original));
        assert_eq!(
            *store.write_error.lock().unwrap(),
            Some(io::ErrorKind::Other)
        );
    }

    #[test]
    fn the_store_loads_and_updates_the_file_under_its_root() {
        let settings = testing::in_memory();

        assert!(!settings.store.load().stop_agents_on_quit);
        let written = settings
            .store
            .update(&mut |chosen| chosen.stop_agents_on_quit = true)
            .expect("an absent file takes the change");

        assert!(written.stop_agents_on_quit);
        assert!(settings.store.load().stop_agents_on_quit);
    }

    #[test]
    fn a_launch_with_no_config_root_gets_the_defaults_and_refuses_to_write() {
        let store = SettingsFile::at(None);

        assert_eq!(store.load().panel.width, Panel::default().width);
        assert_eq!(
            store
                .load_service()
                .expect_err("there is no durable service authority")
                .kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(
            store
                .update(&mut |chosen| chosen.onboarding.completed = true)
                .expect_err("there is nowhere to write")
                .kind(),
            io::ErrorKind::NotFound
        );
    }
}
