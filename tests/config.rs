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
    let dir = std::env::temp_dir().join(format!("tko-languages-{}", std::process::id()));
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
