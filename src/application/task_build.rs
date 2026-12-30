//! Build derived artifacts for an authored task.

use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

use crate::{application, loader};

#[derive(Debug, Clone, Copy, Default)]
pub struct BuildOptions {
    pub check: bool,
    pub brief: bool,
    pub moodle: bool,
    pub erase: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct BuildReport {
    pub tasks: usize,
    pub rebuilt: usize,
    pub starters: usize,
}

/// Build task artifacts. For each language, authored `starter/<lang>` takes
/// precedence; otherwise a filtered copy of `src/<lang>` is generated.
pub fn build_task(
    targets: &[PathBuf],
    options: BuildOptions,
) -> Result<BuildReport, Box<dyn std::error::Error>> {
    let targets = if targets.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        targets.to_vec()
    };
    let mut report = BuildReport::default();
    for target in targets {
        if !target.is_dir() || ignored_target(&target) {
            continue;
        }
        report.tasks += 1;
        if options.check && is_fresh(&target, options.moodle)? {
            continue;
        }
        build_one(&target, options)?;
        report.rebuilt += 1;
        report.starters += count_languages(&target.join(".cache/starter"))?;
    }
    Ok(report)
}

fn ignored_target(target: &Path) -> bool {
    target
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name != "node_modules"
                && (name.starts_with('.') || name.starts_with('_') || name.starts_with('+'))
        })
}

fn build_one(task: &Path, options: BuildOptions) -> Result<(), Box<dyn std::error::Error>> {
    let cache = task.join(".cache");
    if cache.exists() {
        fs::remove_dir_all(&cache)?;
    }
    fs::create_dir_all(&cache)?;

    run_local_script(task)?;
    build_starters(task, &cache.join("starter"))?;
    application::tools::mdpp_file(&task.join("README.md"), false)?;

    if options.moodle {
        application::activity_view::generate_html(task)?;
        let sources = loader::sources(task)?;
        let test_sources = sources
            .into_iter()
            .filter(|path| {
                path == &task.join("README.md")
                    || (path.file_name().and_then(|name| name.to_str()) != Some("feedback.toml")
                        && matches!(
                            path.extension().and_then(|extension| extension.to_str()),
                            Some("tio" | "vpl" | "cases" | "toml")
                        ))
            })
            .collect::<Vec<_>>();
        if !test_sources.is_empty() {
            application::test_cases::convert(
                &test_sources,
                Some(&cache.join("tests.vpl")),
                &application::test_cases::ConvertOptions::default(),
            )?;
        } else {
            fs::write(cache.join("tests.vpl"), "")?;
        }
        if options.erase {
            for artifact in ["README.html", "tests.vpl"] {
                let path = cache.join(artifact);
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
        }
    }
    Ok(())
}

fn run_local_script(task: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let script = task.join("local.sh");
    if !script.is_file() {
        return Ok(());
    }
    let status = Command::new("bash")
        .arg("local.sh")
        .current_dir(task)
        .status()?;
    if !status.success() {
        return Err(format!("local.sh failed in {} with {status}", task.display()).into());
    }
    Ok(())
}

fn build_starters(task: &Path, destination: &Path) -> io::Result<()> {
    let authored = task.join("starter");
    let solutions = task.join("src");
    let mut languages = Vec::new();
    for root in [&authored, &solutions] {
        if root.is_dir() {
            for entry in fs::read_dir(root)? {
                let path = entry?.path();
                if path.is_dir()
                    && !languages.iter().any(|(name, _): &(String, PathBuf)| {
                        path.file_name()
                            .is_some_and(|file| file.to_string_lossy() == *name)
                    })
                {
                    languages.push((
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        path,
                    ));
                }
            }
        }
    }
    languages.sort_by(|a, b| a.0.cmp(&b.0));
    for (language, solution_dir) in languages {
        let manual_source = authored.join(&language);
        let is_manual = manual_source.is_dir();
        let source = if is_manual {
            manual_source
        } else {
            solution_dir
        };
        let target = destination.join(language);
        if is_manual {
            copy_tree(&source, &target)?;
        } else {
            crate::application::tools::filter_directory(&source, &target, false)
                .map_err(|error| io::Error::other(error.to_string()))?;
        }
    }
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else if from.is_file() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

fn count_languages(path: &Path) -> io::Result<usize> {
    if !path.is_dir() {
        return Ok(0);
    }
    Ok(fs::read_dir(path)?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .count())
}

fn is_fresh(task: &Path, moodle: bool) -> io::Result<bool> {
    let cache = task.join(".cache");
    let mut outputs = vec![cache.join("starter")];
    if moodle {
        outputs.extend([cache.join("README.html"), cache.join("tests.vpl")]);
    }
    if outputs.iter().any(|path| !path.exists()) {
        return Ok(false);
    }
    let source_latest = newest_modified(task, Some(&cache))?;
    for output in outputs {
        if newest_modified(&output, None)? < source_latest {
            return Ok(false);
        }
    }
    Ok(true)
}

fn newest_modified(path: &Path, excluded: Option<&Path>) -> io::Result<SystemTime> {
    let metadata = fs::metadata(path)?;
    if metadata.is_file() {
        return metadata.modified();
    }
    let mut newest = metadata.modified()?;
    for entry in fs::read_dir(path)? {
        let child = entry?.path();
        if excluded.is_some_and(|excluded| child == excluded) {
            continue;
        }
        newest = newest.max(newest_modified(&child, excluded)?);
    }
    Ok(newest)
}
