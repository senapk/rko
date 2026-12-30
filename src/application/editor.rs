//! Build the editor invocation for a task without passing paths through a shell.
use std::{fs, io, path::Path, process::Command};

pub fn task_files(
    editor: &str,
    folder: &Path,
    language: &str,
    solution: Option<&Path>,
) -> io::Result<Command> {
    let command =
        shlex::split(editor).ok_or_else(|| io::Error::other("Invalid editor command."))?;
    let (program, args) = command
        .split_first()
        .ok_or_else(|| io::Error::other("No editor is configured."))?;
    let mut files = Vec::new();
    if let Some(solution) = solution {
        files.push(solution.to_owned());
        let language = solution
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("");
        let source_dir = solution.parent().unwrap_or(folder);
        for entry in fs::read_dir(source_dir)? {
            let path = entry?.path();
            let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
            let relevant = extension == language
                || extension == "md"
                || matches!((language, extension), ("c" | "cpp", "h") | ("cpp", "hpp"));
            if relevant
                && path.is_file()
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('_'))
            {
                files.push(path);
            }
        }
    }
    if !language.is_empty() {
        let language_docs = folder.join("src").join(language);
        if language_docs.is_dir() {
            for entry in fs::read_dir(language_docs)? {
                let path = entry?.path();
                if path.is_file()
                    && path.extension().and_then(|ext| ext.to_str()) == Some("md")
                    && !path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with('_'))
                {
                    files.push(path);
                }
            }
        }
    }
    let readme = folder.join("README.md");
    if readme.is_file() {
        files.push(readme);
    }
    if files.is_empty() {
        return Err(io::Error::other("The task has no local files to open."));
    }
    files.sort();
    files.dedup();
    let mut editor = Command::new(program);
    editor.args(args).args(files).current_dir(folder);
    Ok(editor)
}
