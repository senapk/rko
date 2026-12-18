use std::fs;
use tko::config::LanguagesSettings;

#[test]
fn defaults_cover_reference_languages() {
    let settings = LanguagesSettings::defaults();
    assert_eq!(settings.get("py").unwrap().run_cmd, ["python3", "{files}"]);
    assert_eq!(settings.get("cpp").unwrap().build_cmd[0], "g++");
    assert_eq!(settings.get("ts").unwrap().run_cmd, ["node", "{entry}"]);
}

#[test]
fn custom_file_overrides_one_language_and_preserves_defaults() {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("tko-languages-{suffix}"));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("programming-languages.toml");
    fs::write(
        &path,
        "[ts]\nbuild_cmd = ['custom-build', '{files}']\nrun_cmd = ['custom-run', '{entry}']\n",
    )
    .unwrap();
    let settings = LanguagesSettings::load(&path);
    assert_eq!(
        settings.get("ts").unwrap().build_cmd,
        ["custom-build", "{files}"]
    );
    assert_eq!(settings.get("py").unwrap().run_cmd, ["python3", "{files}"]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_language_file_overrides_global_file_selectively() {
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("tko-languages-{suffix}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let global = dir.join("global.toml");
    let local = dir.join("local.toml");
    fs::write(
        &global,
        "[py]\nrun_cmd = ['python-global', '{files}']\n[ts]\nrun_cmd = ['node-global', '{entry}']\n",
    )
    .unwrap();
    fs::write(&local, "[py]\nrun_cmd = ['python-local', '{files}']\n").unwrap();
    let settings = LanguagesSettings::load_with_fallback(&global, &local);
    assert_eq!(settings.get("py").unwrap().run_cmd[0], "python-local");
    assert_eq!(settings.get("ts").unwrap().run_cmd[0], "node-global");
    assert_eq!(settings.get("go").unwrap().run_cmd[0], "{output}");
    fs::remove_dir_all(dir).unwrap();
}
