//! Dados do índice e apresentação compartilhada da árvore de atividades.
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use regex::Regex;

use crate::styled_text::{StyledText, TextStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalMode {
    None,
    SelfAssessment,
    Diff,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogTask {
    pub source: String,
    pub key: String,
    pub title: String,
    pub quest: String,
    pub evaluation: EvalMode,
    pub external: bool,
    pub origin_url: Option<String>,
    pub downloaded: bool,
    pub available_locally: bool,
    pub xp: f64,
    pub percent: f64,
    pub feedback: bool,
    pub assessment_solo: bool,
    pub minutes: u64,
    pub execution_versions: u64,
    pub audit_versions: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogQuest {
    pub source: String,
    pub key: String,
    pub title: String,
    pub skill: Option<String>,
    pub xp_goal: f64,
    pub active: bool,
    pub languages: Vec<String>,
    pub tasks: Vec<CatalogTask>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Catalog {
    pub quests: Vec<CatalogQuest>,
}

fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' | '-' => Some('-'),
            '_' => Some('_'),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

fn field<'a>(words: &'a [&str], name: &str) -> Option<&'a str> {
    words.iter().find_map(|word| word.strip_prefix(name))
}

fn quest_heading(source: &str, line: &str) -> Option<CatalogQuest> {
    let heading = line
        .strip_prefix("## ")
        .or_else(|| line.strip_prefix("### "))?
        .replace("<!--", " ")
        .replace("-->", " ")
        .replace('`', " ");
    let words: Vec<_> = heading.split_whitespace().collect();
    let key = field(&words, "key=").or_else(|| words.iter().find_map(|w| w.strip_prefix('@')));
    let title = words
        .iter()
        .copied()
        .filter(|w| {
            ![
                "key=", "tag=", "lang=", "active=", "xpgoal=", "min=", "factor=", "@", "%", "=",
                "+",
            ]
            .iter()
            .any(|prefix| w.starts_with(prefix))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let key = key.map(str::to_owned).unwrap_or_else(|| slug(&title));
    let skill = field(&words, "tag=").map(str::to_owned).or_else(|| {
        field(&words, "key=")
            .or_else(|| words.iter().find_map(|w| w.strip_prefix('@')))
            .map(str::to_owned)
    });
    Some(CatalogQuest {
        source: source.to_owned(),
        key,
        title,
        skill,
        xp_goal: field(&words, "xpgoal=")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0.0),
        active: !matches!(field(&words, "active="), Some("0" | "false")),
        languages: {
            let explicit: Vec<_> = words
                .iter()
                .filter_map(|w| w.strip_prefix("lang="))
                .collect();
            let values = if explicit.is_empty() {
                words.iter().filter_map(|w| w.strip_prefix('=')).collect()
            } else {
                explicit
            };
            values.into_iter().map(str::to_owned).collect()
        },
        tasks: Vec::new(),
    })
}

fn parse_catalog_task(
    source: &str,
    line: &str,
    external: bool,
    xp: &crate::xp::XpConfig,
) -> Option<CatalogTask> {
    let rest = line
        .strip_prefix("- [ ]")
        .or_else(|| line.strip_prefix("- [x]"))
        .or_else(|| line.strip_prefix("- [X]"))?;
    static LINK_PATTERN: OnceLock<Regex> = OnceLock::new();
    let link_pattern = LINK_PATTERN
        .get_or_init(|| Regex::new(r"\[(.*?)\]\(([^()]+)\)").expect("valid link pattern"));
    let captures = link_pattern.captures(rest)?;
    let matched = captures.get(0)?;
    let title = captures.get(1)?.as_str();
    let link = captures.get(2)?.as_str().replace('\\', "/");
    let remote = link.starts_with("https://") || link.starts_with("http://");
    let key = if remote {
        rest[..matched.start()]
            .split_whitespace()
            .find_map(|w| w.trim_matches('`').strip_prefix('@'))?
            .to_owned()
    } else {
        let path = Path::new(&link);
        if path.is_absolute() || path.file_name()?.to_str()? != "README.md" {
            return None;
        }
        let parent = path.parent()?;
        if parent.as_os_str().is_empty()
            || parent
                .components()
                .any(|c| c == std::path::Component::ParentDir)
        {
            return None;
        }
        parent.to_string_lossy().into_owned()
    };
    let fields = format!(
        "{} {} {}",
        &rest[..matched.start()],
        title,
        &rest[matched.end()..]
    );
    let fields = fields
        .split("<!-- source")
        .next()
        .unwrap_or("")
        .replace('`', " ")
        .replace("<!--", " ")
        .replace("-->", " ");
    let words: Vec<_> = fields.split_whitespace().collect();
    let evaluation = match field(&words, "eval=").unwrap_or("diff") {
        "none" => EvalMode::None,
        "self" => EvalMode::SelfAssessment,
        "diff" | "test" => EvalMode::Diff,
        _ => return None,
    };
    Some(CatalogTask {
        source: source.to_owned(),
        key,
        title: title
            .split_whitespace()
            .filter(|w| !w.contains('=') && !w.starts_with(':'))
            .collect::<Vec<_>>()
            .join(" "),
        quest: String::new(),
        evaluation,
        external: external || remote,
        origin_url: remote.then_some(link),
        downloaded: false,
        available_locally: false,
        xp: if evaluation == EvalMode::None {
            0.0
        } else {
            xp.calculate(&words).unwrap_or(0.0)
        },
        percent: 0.0,
        feedback: false,
        assessment_solo: false,
        minutes: 0,
        execution_versions: 0,
        audit_versions: 0,
    })
}

impl Catalog {
    /// Quests without language restrictions are visible for every language.
    pub fn filter_language(&mut self, language: &str) {
        self.quests.retain(|quest| {
            quest.languages.is_empty() || quest.languages.iter().any(|value| value == language)
        });
    }

    /// Parse the index in document order. Tasks before a heading get an implicit quest.
    pub fn parse(source: &str, content: &str, external: bool) -> Self {
        Self::try_parse(source, content, external).unwrap_or_default()
    }

    pub fn try_parse(source: &str, content: &str, external: bool) -> Result<Self, String> {
        let xp = crate::xp::XpConfig::parse(content)?;
        let mut catalog = Self::default();
        for line in content.lines() {
            if let Some(quest) = quest_heading(source, line) {
                catalog.quests.push(quest);
            } else if let Some(mut task) = parse_catalog_task(source, line, external, &xp) {
                if catalog.quests.is_empty() {
                    catalog.quests.push(CatalogQuest {
                        source: source.to_owned(),
                        key: "_sem_quest".to_owned(),
                        title: "Without quest".to_owned(),
                        skill: None,
                        xp_goal: 0.0,
                        active: true,
                        languages: Vec::new(),
                        tasks: Vec::new(),
                    });
                }
                let quest = catalog.quests.last_mut().expect("quest was created");
                task.quest = quest.key.clone();
                quest.tasks.push(task);
            }
        }
        catalog.quests.retain(|q| q.active && !q.tasks.is_empty());
        Ok(catalog)
    }
}

#[derive(Debug, Clone)]
pub struct TreeFormat {
    pub width: usize,
    pub show_time: bool,
    pub full_key: bool,
    pub quest_keys: bool,
}

impl Default for TreeFormat {
    fn default() -> Self {
        Self {
            width: 100,
            show_time: true,
            full_key: false,
            quest_keys: false,
        }
    }
}

fn style(tag: &str) -> TextStyle {
    TextStyle::parse(tag)
}

fn time(minutes: u64) -> String {
    if minutes == 0 {
        "----- ".to_owned()
    } else {
        format!("{:02}h{:02} ", minutes / 60, minutes % 60)
    }
}

pub fn xp_text(xp: f64) -> String {
    if xp < 10.0 {
        format!("{:.1}", (xp * 10.0).trunc() / 10.0)
    } else {
        format!("{}", xp.trunc() as i64)
    }
}

impl TreeFormat {
    fn fit(&self, mut text: StyledText, prefix_width: usize) -> StyledText {
        let limit = self.width.saturating_sub(prefix_width).max(1);
        let length = text.plain_text().chars().count();
        if length <= limit {
            text.push(style(""), " ".repeat(limit - length));
            return text;
        }
        let mut result = StyledText::default();
        let mut remaining = limit - 1;
        for run in text.runs {
            let part: String = run.text.chars().take(remaining).collect();
            remaining -= part.chars().count();
            result.push(run.style, part);
            if remaining == 0 {
                break;
            }
        }
        result.push(style(""), "…");
        result
    }

    pub fn task(&self, task: &CatalogTask, key_pad: usize, quest_pad: usize) -> StyledText {
        self.render_task(task, key_pad, quest_pad, false, false)
    }

    pub fn task_for_tree(
        &self,
        task: &CatalogTask,
        key_pad: usize,
        quest_pad: usize,
        show_statistics: bool,
    ) -> StyledText {
        self.render_task(task, key_pad, quest_pad, true, show_statistics)
    }

    fn render_task(
        &self,
        task: &CatalogTask,
        key_pad: usize,
        quest_pad: usize,
        full_mode: bool,
        show_statistics: bool,
    ) -> StyledText {
        let mut line = StyledText::default();
        line.push(style("y"), format!("{:>3}", xp_text(task.xp)));
        line.push(style(""), "   ");
        if self.show_time && (!full_mode || show_statistics) {
            line.push(
                style(if full_mode {
                    "b"
                } else if task.minutes > 0 {
                    "g"
                } else {
                    ""
                }),
                time(task.minutes),
            );
            if full_mode && show_statistics {
                let executions = if task.execution_versions == 0 {
                    "---".to_owned()
                } else {
                    format!("{:03}", task.execution_versions)
                };
                let audits = if task.audit_versions == 0 {
                    "---".to_owned()
                } else {
                    format!("{:03}", task.audit_versions)
                };
                line.push(style("b"), format!("E{executions} A{audits} "));
            }
        }
        if task.percent < 1.0 {
            line.push(style(""), "---- ");
        } else {
            let color = if task.percent > 99.0 {
                "g"
            } else if task.percent > 49.0 {
                "y"
            } else {
                "r"
            };
            line.push(style(color), format!("{:>3.0}% ", task.percent));
        }
        let source = if !task.external {
            "G"
        } else if task.downloaded {
            "●"
        } else {
            "○"
        };
        if !full_mode {
            line.push(style("c"), source);
            line.push(style(""), " ");
        }
        let mode = match task.evaluation {
            EvalMode::None => {
                if full_mode {
                    "Read"
                } else {
                    "None"
                }
            }
            EvalMode::SelfAssessment => "Self",
            EvalMode::Diff => {
                if full_mode {
                    "Leet"
                } else {
                    "Diff"
                }
            }
        };
        line.push(style("m"), if full_mode { mode } else { &mode[..1] });
        line.push(style(""), " ");
        if full_mode {
            let (label, color) = match (task.evaluation, task.feedback, task.assessment_solo) {
                (EvalMode::None, _, _) => ("---- ", ""),
                (_, false, _) => {
                    let color = if task.minutes <= 10 {
                        "w"
                    } else if task.percent >= 100.0 {
                        "r"
                    } else {
                        "y"
                    };
                    ("Pend ", color)
                }
                (_, true, false) => ("Farm ", "g"),
                (_, true, true) => ("Solo ", "b"),
            };
            line.push(style(color), label);
            line.push(style("c"), source);
            line.push(style(""), " ");
        } else {
            line.push(
                style(if task.feedback { "g" } else { "" }),
                if task.feedback { "✓ " } else { "✗ " },
            );
        }
        if self.quest_keys {
            line.push(style("b"), format!(" #{:<quest_pad$} ", task.quest));
        }
        let key = if self.full_key {
            format!("{}@{}", task.source, task.key)
        } else {
            format!("@{}", task.key)
        };
        let key = if task.title.contains(&format!("@{}", task.key)) {
            String::new()
        } else {
            let padded_width = key_pad + usize::from(self.full_key);
            format!("{key:<padded_width$} ")
        };
        let mut body = StyledText::new(key, style("g"));
        for (i, word) in task.title.split(' ').enumerate() {
            if i > 0 {
                body.push(style(""), " ");
            }
            let color = if word.starts_with(['@', '#', '!']) {
                "g"
            } else if word.starts_with(':') {
                "y"
            } else if word.starts_with(['*', '+']) {
                "c"
            } else {
                ""
            };
            body.push(style(color), word);
        }
        let head_width = line.plain_text().chars().count().saturating_sub(17);
        line.concat(&self.fit(body, head_width))
    }

    pub fn quest(&self, quest: &CatalogQuest, show_skills: bool) -> StyledText {
        let done = quest.tasks.iter().filter(|t| t.percent >= 70.0).count();
        let mut line = StyledText::plain(format!("{done:02}/{:02} ", quest.tasks.len()));
        if self.show_time {
            let minutes = quest.tasks.iter().map(|t| t.minutes).sum();
            line.push(style(if minutes > 0 { "g" } else { "" }), time(minutes));
        }
        let mut body = StyledText::new(&quest.source, style("c"));
        body.push(style(""), format!(":{}", quest.title));
        if show_skills && let Some(skill) = &quest.skill {
            body.push(style("g"), format!(" +{skill}"));
        }
        let prefix = line.plain_text().chars().count().saturating_sub(17);
        line.concat(&self.fit(body, prefix))
    }

    pub fn list(&self, catalogs: &[Catalog], quests: bool, downloaded: bool) -> Vec<StyledText> {
        let mut output = Vec::new();
        for catalog in catalogs {
            let key_pad = catalog
                .quests
                .iter()
                .flat_map(|q| &q.tasks)
                .map(|t| {
                    if self.full_key {
                        t.source.chars().count() + 1 + t.key.chars().count()
                    } else {
                        1 + t.key.chars().count()
                    }
                })
                .max()
                .unwrap_or(0);
            let quest_pad = catalog
                .quests
                .iter()
                .map(|q| q.key.chars().count())
                .max()
                .unwrap_or(0);
            for quest in &catalog.quests {
                if quests {
                    output.push(self.quest(quest, true));
                }
                for task in &quest.tasks {
                    if !downloaded || task.downloaded {
                        output.push(self.task(task, key_pad, quest_pad));
                    }
                }
            }
        }
        output
    }
}

/// Resolve the working copy without treating arbitrary files as activities.
pub fn task_folder(root: &Path, index: &Path, task: &CatalogTask) -> PathBuf {
    if task.external {
        root.join(&task.source).join(&task.key)
    } else {
        index.parent().unwrap_or(root).join(&task.key)
    }
}

/// Match the Python draft search order for a selected language.
pub fn has_draft(folder: &Path, language: &str) -> bool {
    if language.is_empty() || language.contains(['/', '\\']) {
        return false;
    }
    [
        folder.to_owned(),
        folder.join(language),
        folder.join("src").join(language),
    ]
    .iter()
    .any(|directory| {
        std::fs::read_dir(directory).is_ok_and(|entries| {
            entries.filter_map(Result::ok).any(|entry| {
                entry.path().extension().and_then(|value| value.to_str()) == Some(language)
            })
        })
    })
}
