//! One-off authoring utilities ported from the Python TKO tools.
use crate::file_io;
use regex::Regex;
use std::{
    collections::HashSet,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

pub type ToolResult<T> = Result<T, Box<dyn Error>>;

/// Return the path with the newest modification time, recursively considering files in directories.
pub fn newest(paths: &[PathBuf]) -> ToolResult<PathBuf> {
    let mut candidates = Vec::new();
    for path in paths {
        collect_newest(path, &mut candidates)?;
    }
    candidates
        .into_iter()
        .max_by_key(|(time, _)| *time)
        .map(|(_, path)| path)
        .ok_or_else(|| "no files found".into())
}

fn collect_newest(
    path: &Path,
    candidates: &mut Vec<(std::time::SystemTime, PathBuf)>,
) -> ToolResult<()> {
    let metadata = fs::metadata(path)?;
    if metadata.is_dir() {
        let mut entries = fs::read_dir(path)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()?;
        entries.sort();
        if entries.is_empty() {
            candidates.push((metadata.modified()?, path.to_owned()));
        }
        for entry in entries {
            collect_newest(&entry, candidates)?;
        }
    } else {
        candidates.push((metadata.modified()?, path.to_owned()));
    }
    Ok(())
}

/// Compare two text strings with a compact line-oriented diff.
pub fn diff(left: &str, right: &str, side: bool) -> String {
    let a = left.replace("\\n", "\n");
    let b = right.replace("\\n", "\n");
    let al: Vec<_> = a.lines().collect();
    let bl: Vec<_> = b.lines().collect();
    let width = al
        .iter()
        .chain(&bl)
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..al.len().max(bl.len()) {
        let x = al.get(i).copied().unwrap_or("");
        let y = bl.get(i).copied().unwrap_or("");
        if x == y {
            out.push(if side {
                format!("  {x:<width$} | {y}")
            } else {
                format!("  {x}")
            });
        } else if side {
            out.push(format!("- {x:<width$} | + {y}"));
        } else {
            if !x.is_empty() {
                out.push(format!("- {x}"));
            }
            if !y.is_empty() {
                out.push(format!("+ {y}"));
            }
        }
    }
    out.join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilterMode {
    Keep,
    Drop,
    Comment,
    Uncomment,
}

fn marker(token: &str) -> Option<FilterMode> {
    match token {
        "@KEEP" | "ADD!" => Some(FilterMode::Keep),
        "@DROP" | "DEL!" => Some(FilterMode::Drop),
        "@COM" | "COM!" => Some(FilterMode::Comment),
        "@UNC" | "ACT!" => Some(FilterMode::Uncomment),
        _ => None,
    }
}

fn comment_prefix(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "py" | "sh" | "bash" | "toml" | "yaml" | "yml" | "tio" | "r" | "rb" => "#",
        "hs" | "sql" | "lua" => "--",
        "puml" => "'",
        _ => "//",
    }
}

fn in_string_before(line: &str, offset: usize, com: &str) -> bool {
    let mut quote = None;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if i >= offset {
            break;
        }
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
        } else if (com != "'" && matches!(ch, '"' | '\'' | '`')) || (com == "'" && ch == '"') {
            quote = Some(ch);
        } else if line[i..].starts_with(com) {
            return false;
        }
    }
    quote.is_some()
}

/// Apply TKO's @KEEP/@DROP/@COM/@UNC and legacy inline marker directives.
pub fn filter_code(path: &Path, content: &str) -> String {
    let com = comment_prefix(path);
    let mut scopes = vec![(FilterMode::Keep, 0usize)];
    let mut out: Vec<String> = Vec::new();
    for line in content.lines() {
        if line.trim().is_empty() {
            if scopes.last().unwrap().0 != FilterMode::Drop {
                out.push(line.to_owned());
            }
            continue;
        }
        let indent = line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum::<usize>();
        while scopes.len() > 1 && indent < scopes.last().unwrap().1 {
            scopes.pop();
        }
        let trimmed = line.trim();
        let mut directive = None;
        if let Some(payload) = trimmed.strip_prefix(com).map(str::trim) {
            if let Some(mode) = marker(payload) {
                directive = Some((mode, false, String::new()));
            }
        }
        if directive.is_none() {
            let trimmed_end = line.trim_end();
            for token in [
                "@KEEP", "@DROP", "@COM", "@UNC", "ADD!", "DEL!", "COM!", "ACT!",
            ] {
                if let Some(token_pos) = trimmed_end.rfind(token) {
                    let marker_prefix = &trimmed_end[..token_pos];
                    if let Some(pos) = marker_prefix.rfind(com) {
                        let before = &trimmed_end[..pos];
                        let after_comment = &marker_prefix[pos + com.len()..];
                        if after_comment.trim().is_empty()
                            && (pos == 0 || before.ends_with(' ') || before.ends_with('\t'))
                            && !in_string_before(line, pos, com)
                        {
                            if let Some(mode) = marker(token) {
                                let code = before.trim_end().to_owned();
                                directive = Some((mode, !code.trim().is_empty(), code));
                                break;
                            }
                        }
                    }
                }
            }
        }
        if let Some((mode, inline, code)) = directive {
            if inline {
                apply_filter_line(&mut out, mode, &code, com);
            } else {
                while scopes.len() > 1 && indent <= scopes.last().unwrap().1 {
                    scopes.pop();
                }
                scopes.push((mode, indent));
            }
        } else {
            apply_filter_line(&mut out, scopes.last().unwrap().0, line, com);
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("{}\n", out.join("\n"))
    }
}

fn apply_filter_line(out: &mut Vec<String>, mode: FilterMode, line: &str, com: &str) {
    let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
    let (indent, body) = line.split_at(indent_len);
    match mode {
        FilterMode::Keep => out.push(line.to_owned()),
        FilterMode::Drop => {}
        FilterMode::Comment if !line.trim().is_empty() => out.push(format!("{indent}{com} {body}")),
        FilterMode::Uncomment if !line.trim().is_empty() && body.starts_with(com) => {
            let rest = body[com.len()..]
                .strip_prefix(' ')
                .unwrap_or(&body[com.len()..]);
            out.push(format!("{indent}{rest}"));
        }
        FilterMode::Comment | FilterMode::Uncomment => out.push(line.to_owned()),
    }
}

/// Remove whole-line comments using the same extension-to-comment mapping as Python TKO.
pub fn clean_comments(path: &Path, content: &str) -> String {
    let com = comment_prefix(path);
    content
        .lines()
        .filter(|line| !line.trim_start().starts_with(com))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Build the recursive filtered tree used by Python TKO's `filter --recursive`.
pub fn filter_directory(source: &Path, destination: &Path, cheat: bool) -> ToolResult<()> {
    if !source.is_dir() {
        return Err("target must be a folder in recursive mode".into());
    }
    let mut files = Vec::new();
    collect_filter_files(source, &mut files)?;
    let mut planned = Vec::new();
    let mut changed_parents = HashSet::new();
    for path in files {
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let supported = [
            "c", "cpp", "h", "hpp", "py", "java", "js", "ts", "hs", "go", "mod", "sh", "sql", "rs",
            "exec", "hide", "zig", "md", "txt", "toml", "tio", "json", "puml", "yaml",
        ];
        if !supported.contains(&ext.as_str()) {
            continue;
        }
        let relative = path.strip_prefix(source)?;
        let target = destination.join(relative);
        let content = fs::read_to_string(&path)?;
        let filtered = filter_code(&path, &content);
        let changed = filtered != content;
        let result = if cheat {
            if changed {
                clean_comments(&path, &content)
            } else {
                String::new()
            }
        } else {
            filtered
        };
        if changed {
            changed_parents.insert(target.parent().unwrap_or(destination).to_owned());
        }
        planned.push((target, result, changed, ext));
    }
    for (target, result, changed, ext) in planned {
        let include_file = changed
            || ["md", "txt", "toml", "tio", "json", "puml", "yaml"].contains(&ext.as_str())
            || changed_parents.contains(target.parent().unwrap_or(destination));
        if include_file && (!cheat || changed) {
            if !result.is_empty() {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(target, result)?;
            }
        }
    }
    Ok(())
}

fn collect_filter_files(folder: &Path, out: &mut Vec<PathBuf>) -> ToolResult<()> {
    let mut entries = fs::read_dir(folder)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_filter_files(&path, out)?
        } else if path.is_file() {
            out.push(path)
        }
    }
    Ok(())
}

/// Rebase relative Markdown links and images to a new common relative base.
pub fn rebase_links(content: &str, base: &str, preserve_assets: bool) -> String {
    let base = if base.ends_with('/') {
        base.to_owned()
    } else {
        format!("{base}/")
    };
    let link = Regex::new(r"\[(.+?)\]\((\s*?)([^#:\s]+?)(\s*?)\)").unwrap();
    let asset = |p: &str| {
        p.replace('\\', "/")
            .trim_start_matches("./")
            .starts_with("assets/")
    };
    link.replace_all(content, |c: &regex::Captures<'_>| {
        if preserve_assets && asset(&c[3]) {
            c[0].to_owned()
        } else {
            format!("[{}]({}{}{}{})", &c[1], &c[2], base, &c[3], &c[4])
        }
    })
    .into_owned()
}

/// Normalize a GitHub Markdown URL to the `blob` form accepted by SourceResolver.
pub fn normalize_github_markdown_url(url: &str) -> ToolResult<String> {
    let clean = url.split(['?', '#']).next().unwrap_or_default();
    if let Some(rest) = clean.strip_prefix("https://github.com/") {
        let parts = rest.trim_end_matches('/').split('/').collect::<Vec<_>>();
        if parts.len() >= 5
            && !parts[0].is_empty()
            && !parts[1].is_empty()
            && parts[2] == "blob"
            && parts[3..]
                .iter()
                .all(|part| !part.is_empty() && *part != "." && *part != "..")
        {
            return Ok(format!("https://github.com/{}", parts.join("/")));
        }
    }
    if let Some(rest) = clean.strip_prefix("https://raw.githubusercontent.com/") {
        let parts = rest.trim_end_matches('/').split('/').collect::<Vec<_>>();
        if parts.len() >= 4 && !parts[0].is_empty() && !parts[1].is_empty() {
            let (branch, path) = if parts.get(2) == Some(&"refs")
                && parts.get(3) == Some(&"heads")
                && parts.len() >= 6
            {
                (parts[4], &parts[5..])
            } else {
                (parts[2], &parts[3..])
            };
            if !branch.is_empty()
                && !path.is_empty()
                && path
                    .iter()
                    .all(|part| !part.is_empty() && *part != "." && *part != "..")
            {
                return Ok(format!(
                    "https://github.com/{}/{}/blob/{}/{}",
                    parts[0],
                    parts[1],
                    branch,
                    path.join("/")
                ));
            }
        }
    }
    Err("expected an HTTPS GitHub blob URL to a Markdown file".into())
}

/// Rebase an index's local Markdown links to the remote tree that contains it.
pub fn rebase_remote_index(
    content: &str,
    source_url: &str,
    preserve_assets: bool,
) -> ToolResult<String> {
    let normalized = normalize_github_markdown_url(source_url)?;
    let rest = normalized
        .strip_prefix("https://github.com/")
        .ok_or("invalid GitHub Markdown URL")?;
    let parts = rest.split('/').collect::<Vec<_>>();
    if parts.len() < 5 || parts[2] != "blob" {
        return Err("expected a GitHub blob URL to a Markdown file".into());
    }
    let owner = parts[0];
    let repo = parts[1];
    let branch = parts[3];
    let file_path = parts[4..].join("/");
    let parent = Path::new(&file_path)
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| format!("{}/", path.to_string_lossy().replace('\\', "/")))
        .unwrap_or_default();
    let raw_base = format!("https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{parent}");
    let blob_base = format!("https://github.com/{owner}/{repo}/blob/{branch}/{parent}");
    let tree_base = format!("https://github.com/{owner}/{repo}/tree/{branch}/{parent}");
    let is_asset = |path: &str| {
        path.replace('\\', "/")
            .trim_start_matches("./")
            .starts_with("assets/")
    };

    let image = Regex::new(r"!\[(.*?)\]\((\s*?)([^#:\s]+?)(\s*?)\)")?;
    let rebased = image.replace_all(content, |captures: &regex::Captures<'_>| {
        let path = &captures[3];
        if preserve_assets && is_asset(path) {
            captures[0].to_owned()
        } else {
            format!(
                "![{}]({}{})",
                &captures[1],
                &captures[2],
                format!("{raw_base}{path}")
            )
        }
    });
    let folders = Regex::new(r"\[(.+?)\]\((\s*?)([^#:\s]+?/)(\s*?)\)")?;
    let rebased = folders.replace_all(&rebased, |captures: &regex::Captures<'_>| {
        let path = &captures[3];
        if preserve_assets && is_asset(path) {
            captures[0].to_owned()
        } else {
            format!("[{}]({}{}{})", &captures[1], &captures[2], tree_base, path)
        }
    });
    let links = Regex::new(r"\[(.+?)\]\((\s*?)([^#:\s]+?)(\s*?)\)")?;
    let mut rebased = links
        .replace_all(&rebased, |captures: &regex::Captures<'_>| {
            let path = &captures[3];
            if preserve_assets && is_asset(path) {
                captures[0].to_owned()
            } else {
                format!("[{}]({}{}{})", &captures[1], &captures[2], blob_base, path)
            }
        })
        .into_owned();

    let mut lines = rebased.lines().map(str::to_owned).collect::<Vec<_>>();
    for line in &mut lines {
        let Some(task) = crate::index::parse_task(line) else {
            continue;
        };
        let remote = task.link.to_string_lossy();
        let remote_url = remote.split(['?', '#']).next().unwrap_or_default();
        let Some(rest) = remote_url.strip_prefix("https://github.com/") else {
            continue;
        };
        let parts = rest.split('/').collect::<Vec<_>>();
        if parts.len() < 6 || parts[2] != "blob" || parts[3].is_empty() {
            continue;
        }
        let path = &parts[4..];
        if path.last() != Some(&"README.md") {
            continue;
        }
        let folder = path[..path.len() - 1].join("/");
        if folder.is_empty()
            || Path::new(&folder).components().any(|part| {
                matches!(
                    part,
                    std::path::Component::ParentDir | std::path::Component::RootDir
                )
            })
        {
            continue;
        }
        let local_link = format!("{folder}/README.md");
        *line = line.replace(&format!("({remote})"), &format!("({local_link})"));
        let source_comment = Regex::new(r"<!--\s*source\s*[=:]\s*\S+?\s*-->")?;
        if source_comment.is_match(line) {
            *line = source_comment
                .replace(line, format!("<!-- source={remote} -->"))
                .into_owned();
        } else {
            line.push_str(&format!(" <!-- source={remote} -->"));
        }
    }
    rebased = lines.join("\n");
    if content.ends_with('\n') && !rebased.ends_with('\n') {
        rebased.push('\n');
    }
    Ok(rebased)
}

/// Compute the relative path from a destination directory to the source directory.
pub fn relative_folder(destination: &Path, source: &Path) -> ToolResult<String> {
    let absolute = |path: &Path| -> ToolResult<PathBuf> {
        let joined = if path.is_absolute() {
            path.to_owned()
        } else {
            std::env::current_dir()?.join(path)
        };
        let mut normalized = PathBuf::new();
        for component in joined.components() {
            match component {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    normalized.pop();
                }
                other => normalized.push(other.as_os_str()),
            }
        }
        Ok(normalized)
    };
    let from = absolute(destination)?;
    let to = absolute(source)?;
    let a = from.components().collect::<Vec<_>>();
    let b = to.components().collect::<Vec<_>>();
    let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if shared == 0 {
        return Err("source and output are on different filesystem roots".into());
    }
    let mut result = PathBuf::new();
    for _ in shared..a.len() {
        result.push("..");
    }
    for component in &b[shared..] {
        result.push(component.as_os_str());
    }
    let text = result.to_string_lossy().replace('\\', "/");
    Ok(if text.is_empty() {
        ".".to_owned()
    } else {
        text
    })
}

/// Run the supported mdpp directives in a README and write only when content changes.
pub fn mdpp_file(target: &Path, clean: bool) -> ToolResult<bool> {
    let path = if target.is_dir() {
        target.join("README.md")
    } else {
        target.to_owned()
    };
    if path.extension().and_then(|x| x.to_str()) != Some("md") {
        return Err(format!("{} is not a Markdown file", path.display()).into());
    }
    let original = file_io::read_utf8(&path)?;
    let parent = path.parent().unwrap_or(Path::new("."));
    let updated = mdpp(&original, parent, clean)?;
    if original != updated {
        fs::write(&path, &updated)?;
        return Ok(true);
    }
    Ok(false)
}

pub fn mdpp(content: &str, folder: &Path, clean: bool) -> ToolResult<String> {
    let mut result = content.to_owned();
    for name in ["toc", "toc-table", "toch", "tests", "load", "links"] {
        result = replace_mdpp_blocks(&result, name, folder, clean)?;
    }
    Ok(result)
}

fn replace_mdpp_blocks(
    content: &str,
    name: &str,
    folder: &Path,
    clean: bool,
) -> ToolResult<String> {
    let lines = content.split_inclusive('\n').collect::<Vec<_>>();
    let mut output = String::new();
    let mut index = 0;
    let mut fence: Option<(char, usize)> = None;
    while index < lines.len() {
        let line = lines[index];
        if let Some(next) = update_fence(line, fence) {
            fence = next;
            output.push_str(line);
            index += 1;
            continue;
        }
        let Some(command) = mdpp_opening(line, name) else {
            output.push_str(line);
            index += 1;
            continue;
        };
        let start = index;
        let mut scan = index + 1;
        let mut block_fence = fence;
        let mut close = None;
        while scan < lines.len() {
            let candidate = lines[scan];
            if let Some(next) = update_fence(candidate, block_fence) {
                block_fence = next;
                scan += 1;
                continue;
            }
            let payload = candidate
                .trim()
                .strip_prefix("<!--")
                .and_then(|s| s.strip_suffix("-->"))
                .map(str::trim);
            if payload == Some("end")
                || payload == Some(name)
                || (name == "toc-table" && payload == Some("toch"))
            {
                close = Some(scan);
                fence = block_fence;
                break;
            }
            if payload.is_some_and(|value| {
                value.starts_with("toc")
                    || value.starts_with("load ")
                    || value.starts_with("links ")
                    || value.starts_with("tests ")
            }) {
                break;
            }
            scan += 1;
        }
        let Some(end) = close else {
            output.push_str(lines[start]);
            index += 1;
            continue;
        };
        let newline = if lines[start].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let body = if clean {
            String::new()
        } else {
            render_mdpp(name, command, folder, content)?
        };
        let normalized = body.replace("\r\n", "\n").replace('\n', newline);
        let separator = if normalized.is_empty() || normalized.ends_with(newline) {
            ""
        } else {
            newline
        };
        output.push_str(&format!(
            "<!-- {name}{space}{command} -->{newline}{normalized}{separator}<!-- end -->{newline}",
            space = if command.is_empty() { "" } else { " " }
        ));
        index = end + 1;
    }
    Ok(output)
}

fn mdpp_opening<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let payload = line
        .trim()
        .strip_prefix("<!--")?
        .strip_suffix("-->")?
        .trim();
    if payload == name {
        return Some("");
    }
    payload.strip_prefix(name)?.strip_prefix(' ')
}

fn update_fence(line: &str, current: Option<(char, usize)>) -> Option<Option<(char, usize)>> {
    let text = line.trim_end_matches(['\r', '\n']);
    if let Some((ch, size)) = current {
        let trimmed = text.trim_start_matches(' ');
        let count = trimmed.chars().take_while(|c| *c == ch).count();
        if count >= size && trimmed[count..].trim().is_empty() {
            return Some(None);
        }
        return Some(current);
    }
    let trimmed = text.trim_start_matches(' ');
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|c| *c == ch).count();
    if count < 3 || (ch == '`' && trimmed[count..].contains('`')) {
        None
    } else {
        Some(Some((ch, count)))
    }
}

fn render_mdpp(
    name: &str,
    command: &str,
    folder: &Path,
    markdown_source: &str,
) -> ToolResult<String> {
    match name {
        "toc" | "toc-table" | "toch" => {
            let headings = markdown_source
                .lines()
                .filter_map(|line| {
                    let n = line.bytes().take_while(|b| *b == b'#').count();
                    (n >= 2 && n <= 6 && line.as_bytes().get(n) == Some(&b' ')).then(|| {
                        let title = line[n + 1..].split("<!--").next().unwrap_or("").trim();
                        let slug = title
                            .to_lowercase()
                            .replace(' ', "-")
                            .chars()
                            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
                            .collect::<String>();
                        (n, format!("[{}](#{slug})", title.replace('\\', "\\\\")))
                    })
                })
                .collect::<Vec<_>>();
            if name == "toc" {
                Ok(headings
                    .iter()
                    .map(|(n, t)| format!("{}- {t}", "  ".repeat(n.saturating_sub(2))))
                    .collect::<Vec<_>>()
                    .join("\n"))
            } else {
                let rows = headings
                    .iter()
                    .filter(|(n, _)| *n == 2)
                    .map(|(_, t)| t.clone())
                    .collect::<Vec<_>>();
                Ok(format!(
                    "{}\n{}",
                    rows.join(" | "),
                    vec!["--"; rows.len()].join(" | ")
                ))
            }
        }
        "links" => {
            let path = folder.join(command);
            let mut lines = Vec::new();
            list_md_links(&path, folder, 0, &mut lines)?;
            Ok(lines.join("\n"))
        }
        "load" => {
            let mut parts = command.split_whitespace();
            let rel = parts.next().unwrap_or("");
            let path = folder.join(rel);
            if rel.is_empty() || !path.is_file() {
                return Ok(String::new());
            }
            let mut text = fs::read_to_string(&path)?;
            let options = parts.collect::<Vec<_>>();
            let flags = options.iter().copied().collect::<HashSet<_>>();
            if flags.contains("--filter") {
                text = filter_code(Path::new(rel), &text);
            }
            if flags.contains("--rm-comments") || flags.contains("--rmcom") {
                text = clean_comments(&path, &text);
            }
            if let Some(i) = options.iter().position(|option| *option == "--fenced") {
                let lang = options
                    .get(i + 1)
                    .copied()
                    .filter(|value| !value.starts_with("--"))
                    .unwrap_or_else(|| path.extension().and_then(|x| x.to_str()).unwrap_or(""));
                text = format!("```{lang}\n{}\n```", text.trim_end());
            }
            Ok(text.trim_end().to_owned())
        }
        "tests" => {
            let mut parts = command.split_whitespace();
            let rel = parts.next().unwrap_or("");
            let test_path = folder.join(rel);
            if rel.is_empty() || !test_path.is_file() {
                return Ok(String::new());
            }
            let text = fs::read_to_string(test_path)?;
            let document = crate::parser::toml::document(&text)
                .ok_or_else(|| format!("invalid TOML in {rel}"))?;
            let units = crate::parser::toml::units(&document, &mut Vec::new())
                .map_err(|index| format!("invalid test case {index} in {rel}"))?;
            let limit = parts
                .collect::<Vec<_>>()
                .windows(2)
                .find(|x| x[0] == "--limit")
                .and_then(|x| x[1].parse::<usize>().ok())
                .filter(|x| *x > 0);
            let units = units
                .iter()
                .take(limit.unwrap_or(usize::MAX))
                .collect::<Vec<_>>();
            if units.is_empty() {
                return Ok(String::new());
            }
            let mut rows = vec![
                "<table><tr><th><code>Entrada</code></th><th><code>Saída</code></th></tr>"
                    .to_owned(),
            ];
            for unit in units {
                rows.push(format!("<!-- INPUT --><tr><td valign=\"top\"><pre>{}</pre></td><!-- OUTPUT --><td valign=\"top\"><pre>{}</pre></td></tr>",unit.input.trim_end_matches('\n'),unit.expected.trim_end_matches('\n')))
            }
            rows.push("</table>".to_owned());
            Ok(rows.join("\n"))
        }
        _ => Ok(String::new()),
    }
}

fn list_md_links(path: &Path, root: &Path, depth: usize, out: &mut Vec<String>) -> ToolResult<()> {
    // Python TKO treats a missing links target as an empty section. This is
    // common for generated folders such as `.cache/starter` when filtering
    // produces no distributable files.
    if !path.is_dir() {
        return Ok(());
    }
    let mut entries = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap().to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            out.push(format!("{}- {name}", "  ".repeat(depth)));
            list_md_links(&p, root, depth + 1, out)?
        } else {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(format!("{}- [{name}]({rel})", "  ".repeat(depth)))
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_block_and_inline_directives() {
        let p = Path::new("x.py");
        let got = filter_code(
            p,
            "visible\n# @DROP\nhidden\n# @KEEP\nback\nsecret # @DROP\n",
        );
        assert_eq!(got, "visible\nback\n");
    }
    #[test]
    fn filter_supports_comment_uncomment_and_nested_scope_restore() {
        let source = "fn demo() {\n    // @DROP\n    let hidden = 1;\n        // @KEEP\n        let shown = 2;\n    // @COM\n    let commented = 3;\n}\n// @UNC\n// let active = 4;\n";
        assert_eq!(
            filter_code(Path::new("x.rs"), source),
            "fn demo() {\n        let shown = 2;\n    // let commented = 3;\n}\nlet active = 4;\n"
        );
    }
    #[test]
    fn filter_does_not_treat_marker_inside_string_as_directive() {
        assert_eq!(
            filter_code(Path::new("x.py"), "x = '# @DROP'\n"),
            "x = '# @DROP'\n"
        );
    }
    #[test]
    fn comments_clean_only_whole_comment_lines() {
        assert_eq!(
            clean_comments(Path::new("x.py"), "# hi\nx = 1 # keep\n"),
            "x = 1 # keep"
        );
    }
    #[test]
    fn rebase_preserves_assets_when_requested() {
        assert_eq!(
            rebase_links("![a](assets/a.png) [b](docs/x.md)", "../base", true),
            "![a](assets/a.png) [b](../base/docs/x.md)"
        );
    }
    #[test]
    fn rebase_preserves_link_spacing() {
        assert_eq!(
            rebase_links("[x](  doc.md  )", "../base", false),
            "[x](  ../base/doc.md  )"
        );
    }
    #[test]
    fn relative_folder_uses_output_parent_as_its_base() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join("course/tasks/a");
        let dst = root.path().join("student/tasks/a");
        assert_eq!(
            relative_folder(&dst, &src).unwrap(),
            "../../../course/tasks/a"
        );
    }
    #[test]
    fn mdpp_expands_and_cleans_toc() {
        let input = "# Title\n## One\n<!-- toc -->\nold\n<!-- end -->\n";
        let run = mdpp(input, Path::new("."), false).unwrap();
        assert!(run.contains("- [One](#one)"));
        let clean = mdpp(&run, Path::new("."), true).unwrap();
        assert!(clean.contains("<!-- toc -->\n<!-- end -->"));
    }

    #[test]
    fn mdpp_toc_and_html_share_underscore_heading_slugs() {
        let input = "## Under_score\n<!-- toc -->\n<!-- end -->\n";
        let expanded = mdpp(input, Path::new("."), false).unwrap();
        let html = crate::markdown_html::render_fragment(&expanded);

        assert!(expanded.contains("[Under_score](#under_score)"));
        assert!(html.contains("<h2 id=\"under_score\">Under_score</h2>"));
    }

    #[test]
    fn mdpp_links_missing_directory_is_an_empty_section() {
        let folder = tempfile::tempdir().unwrap();
        let source = "## Draft\n\n<!-- links .cache/starter -->\n<!-- end -->\n";

        let rendered = mdpp(source, folder.path(), false).unwrap();

        assert_eq!(
            rendered,
            "## Draft\n\n<!-- links .cache/starter -->\n<!-- end -->\n"
        );
    }
    #[test]
    fn mdpp_ignores_markers_inside_fenced_code() {
        let input = "```md\n<!-- toc -->\nnot generated\n<!-- end -->\n```\n<!-- toc -->\nold\n<!-- end -->\n## Visible\n";
        let output = mdpp(input, Path::new("."), false).unwrap();
        assert!(output.contains("```md\n<!-- toc -->\nnot generated\n<!-- end -->\n```"));
        assert!(output.contains("- [Visible](#visible)"));
    }
    #[test]
    fn mdpp_expands_load_and_tests_directives() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("sample.py"), "print('hi')\n").unwrap();
        fs::write(
            dir.path().join("tests.toml"),
            "[[tests]]\ninput = '''\nA\n'''\noutput = '''\nB\n'''\n",
        )
        .unwrap();
        let input = "<!-- load sample.py --fenced -->\n<!-- end -->\n<!-- tests tests.toml -->\n<!-- end -->\n";
        let output = mdpp(input, dir.path(), false).unwrap();
        assert!(output.contains("```py\nprint('hi')\n```"), "{output:?}");
        assert!(output.contains("<table>"));
        assert!(output.contains("<!-- INPUT -->"));
        assert!(output.contains("<pre>A</pre>"));
    }
    #[test]
    fn newest_searches_nested_files() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("sub");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("new"), "new").unwrap();
        assert_eq!(
            newest(&[dir.path().to_owned()]).unwrap(),
            nested.join("new")
        );
    }
    #[test]
    fn diff_compares_text_and_side_by_side() {
        assert_eq!(diff("a\\nb", "a\\nc", false), "  a\n- b\n+ c");
        assert!(diff("a", "b", true).contains("| + b"));
    }
}
