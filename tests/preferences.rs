use std::{fs, path::PathBuf};
use tko::preferences::{GlobalDiffMode, Preferences, PreferencesStore};

fn directory() -> PathBuf {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tko-preferences-{suffix}"));
    let _ = fs::remove_dir_all(&path);
    path
}

#[test]
fn missing_preferences_use_explicit_defaults() {
    let store = PreferencesStore::new(directory());
    let preferences = store.load().unwrap();
    assert_eq!(preferences, Preferences::default());
}

#[test]
fn preferences_roundtrip_as_utf8_toml() {
    let directory = directory();
    let store = PreferencesStore::new(&directory);
    let preferences = Preferences {
        diff_mode: GlobalDiffMode::Side,
        timeout: 7,
        editor: "zed --wait".to_owned(),
        images: false,
        update_check_at: None,
        update_latest_version: None,
        update_skipped_version: None,
    };
    store.save(&preferences).unwrap();
    assert!(
        fs::read_to_string(store.path())
            .unwrap()
            .contains("diff_mode")
    );
    assert_eq!(store.load().unwrap(), preferences);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn reset_restores_defaults_and_creates_directory() {
    let directory = directory();
    let store = PreferencesStore::new(&directory);
    let reset = store.reset().unwrap();
    assert_eq!(reset, Preferences::default());
    assert!(store.path().is_file());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn reset_languages_and_cache_remove_only_global_artifacts() {
    let directory = directory();
    let store = PreferencesStore::new(&directory);
    fs::create_dir_all(store.cache_dir().join("repo")).unwrap();
    fs::write(store.languages_path(), "[rust]\n").unwrap();
    fs::write(directory.join("keep.txt"), "keep\n").unwrap();
    store.reset_languages().unwrap();
    store.reset_cache().unwrap();
    assert!(!store.languages_path().exists());
    assert!(!store.cache_dir().exists());
    assert!(directory.join("keep.txt").is_file());
    fs::remove_dir_all(directory).unwrap();
}
