//! Configuração de comandos de compilação e execução por extensão.
use crate::file_io;
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageSetup {
    pub build_cmd: Vec<String>,
    pub run_cmd: Vec<String>,
    pub draft: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguagesSettings {
    languages: BTreeMap<String, LanguageSetup>,
}

impl LanguageSetup {
    fn new(build_cmd: &[&str], run_cmd: &[&str]) -> Self {
        Self {
            build_cmd: build_cmd.iter().map(|value| (*value).into()).collect(),
            run_cmd: run_cmd.iter().map(|value| (*value).into()).collect(),
            draft: String::new(),
        }
    }
}

impl LanguagesSettings {
    pub fn defaults() -> Self {
        let entries = [
            (
                "rust",
                LanguageSetup::new(&["rustc", "{files}", "-o", "{output}"], &["{output}"]),
            ),
            (
                "go",
                LanguageSetup::new(&["go", "build", "-o", "{output}", "{files}"], &["{output}"]),
            ),
            ("py", LanguageSetup::new(&[], &["python3", "{files}"])),
            ("js", LanguageSetup::new(&[], &["node", "{files}"])),
            (
                "hs",
                LanguageSetup::new(&["ghc", "{files}", "-o", "{output}"], &["{output}"]),
            ),
            (
                "c",
                LanguageSetup::new(
                    &[
                        "gcc",
                        "-Wall",
                        "-Werror",
                        "-Wshadow",
                        "-fsanitize=address,undefined",
                        "{files}",
                        "-o",
                        "{output}",
                        "-lm",
                    ],
                    &["{output}"],
                ),
            ),
            (
                "cpp",
                LanguageSetup::new(
                    &[
                        "g++",
                        "-std=c++17",
                        "-Wall",
                        "-Wextra",
                        "-Werror",
                        "-Wno-deprecated",
                        "{files}",
                        "-o",
                        "{output}",
                    ],
                    &["{output}"],
                ),
            ),
            (
                "java",
                LanguageSetup::new(
                    &["javac", "{files}", "-d", "{cache}"],
                    &["java", "-cp", "{cache}", "{main}"],
                ),
            ),
            (
                "kt",
                LanguageSetup::new(
                    &[
                        "kotlinc",
                        "{files}",
                        "-include-runtime",
                        "-d",
                        "{cache}/main.jar",
                    ],
                    &["java", "-jar", "{cache}/main.jar"],
                ),
            ),
            (
                "ts",
                LanguageSetup::new(
                    &[
                        "npx",
                        "esbuild",
                        "{files}",
                        "--outdir={cache}",
                        "--format=cjs",
                        "--log-level=error",
                    ],
                    &["node", "{entry}"],
                ),
            ),
        ];
        Self {
            languages: entries
                .into_iter()
                .map(|(name, setup)| (name.into(), setup))
                .collect(),
        }
    }

    pub fn load(path: &Path) -> Self {
        let mut result = Self::defaults();
        result.merge_file(path);
        result
    }

    /// Loads defaults, then global settings, then project settings.
    /// Project entries therefore override global entries selectively.
    pub fn load_with_fallback(global: &Path, local: &Path) -> Self {
        let mut result = Self::defaults();
        result.merge_file(global);
        result.merge_file(local);
        result
    }

    fn merge_file(&mut self, path: &Path) {
        let Ok(content) = file_io::read_utf8(path) else {
            return;
        };
        let Ok(document) = content.parse::<toml::Table>() else {
            return;
        };
        for (extension, value) in document {
            let Some(table) = value.as_table() else {
                continue;
            };
            let mut setup = self
                .languages
                .get(&extension)
                .cloned()
                .unwrap_or_else(|| LanguageSetup::new(&[], &[]));
            if table.contains_key("build_cmd") {
                setup.build_cmd = command_list(table.get("build_cmd"));
            }
            if table.contains_key("run_cmd") {
                setup.run_cmd = command_list(table.get("run_cmd"));
            }
            if let Some(draft) = table.get("draft").and_then(toml::Value::as_str) {
                setup.draft = draft.to_owned();
            }
            self.languages.insert(extension, setup);
        }
    }

    pub fn get(&self, extension: &str) -> Option<&LanguageSetup> {
        self.languages.get(extension)
    }
    pub fn languages(&self) -> &BTreeMap<String, LanguageSetup> {
        &self.languages
    }
}

fn command_list(value: Option<&toml::Value>) -> Vec<String> {
    value
        .and_then(toml::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(toml::Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}
