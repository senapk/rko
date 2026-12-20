use std::{fs, io, path::PathBuf};

use serde_json::{Value, json};

use crate::{
    application::{task::TaskService, workspace::WorkspaceService},
    catalog::{CatalogTask, EvalMode},
    repository::Repository,
};

pub const FIELDS: [&str; 4] = ["what", "how", "tools", "learned"];

pub struct Assessment {
    pub reference: String,
    pub rate: u8,
    pub study: u32,
    pub boss: bool,
    pub editable_rate: bool,
    pub answers: [String; 4],
    path: PathBuf,
}

impl Assessment {
    pub fn load(repository: &Repository, reference: &str, task: &CatalogTask) -> io::Result<Self> {
        if task.evaluation == EvalMode::None {
            return Err(io::Error::other("Esta tarefa não tem autoavaliação."));
        }
        let folder = TaskService::new(WorkspaceService::new(repository.clone()))
            .resolve_folder(task)
            .map_err(io::Error::other)?;
        if !folder.is_dir() {
            return Err(io::Error::other(
                "A tarefa precisa estar disponível localmente.",
            ));
        }
        let path = folder.join("src/feedback.toml");
        let feedback: toml::Table = match fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(io::Error::other)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => toml::Table::new(),
            Err(error) => return Err(error),
        };
        let mut answers = [const { String::new() }; 4];
        for (answer, field) in answers.iter_mut().zip(FIELDS) {
            if let Some(value) = feedback.get(field) {
                *answer = value
                    .as_str()
                    .ok_or_else(|| io::Error::other(format!("Campo inválido: {field}")))?
                    .to_owned();
            }
        }
        let events = repository
            .load_legacy_log_events()?
            .into_iter()
            .filter(|event| {
                event.reference == reference
                    && event.payload.get("log_type").and_then(Value::as_str) == Some("SELF")
            })
            .chain(
                repository
                    .load_history_events(reference)?
                    .into_iter()
                    .filter(|event| event.kind().eq_ignore_ascii_case("self")),
            );
        let latest =
            events.max_by_key(|event| chrono::DateTime::parse_from_rfc3339(&event.timestamp).ok());
        let info = latest.as_ref().and_then(|event| {
            event
                .payload
                .get("info")
                .or_else(|| event.payload.get("fields"))
        });
        let study = info
            .and_then(|value| value.get("study"))
            .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()))
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or(0);
        let boss = info
            .and_then(|value| value.get("boss"))
            .is_some_and(|value| {
                value.as_bool() == Some(true)
                    || value.as_str() == Some("1")
                    || value.as_u64() == Some(1)
            });
        Ok(Self {
            reference: reference.to_owned(),
            rate: task.percent.round().clamp(0.0, 100.0) as u8,
            study,
            boss,
            answers,
            path,
            editable_rate: task.evaluation == EvalMode::SelfAssessment,
        })
    }

    pub fn enabled(&self, index: usize) -> bool {
        match index {
            0 => self.rate < 100,
            1 | 2 => !self.boss,
            _ => true,
        }
    }

    pub fn save(&self, repository: &Repository) -> io::Result<()> {
        if self.rate > 100
            || self
                .answers
                .iter()
                .enumerate()
                .any(|(i, answer)| self.enabled(i) && answer.trim().is_empty())
        {
            return Err(io::Error::other(
                "Preencha todos os campos de feedback disponíveis.",
            ));
        }
        let mut feedback = toml::Table::new();
        for (index, field) in FIELDS.into_iter().enumerate() {
            feedback.insert(
                field.to_owned(),
                if self.enabled(index) {
                    self.answers[index].as_str()
                } else {
                    ""
                }
                .into(),
            );
        }
        let text = toml::to_string(&feedback).map_err(io::Error::other)?;
        let previous = match fs::read(&self.path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        fs::create_dir_all(self.path.parent().expect("feedback parent"))?;
        let temporary = self.path.with_extension("toml.tmp");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &self.path)?;
        if let Err(error) = repository.append_history(
            &self.reference,
            &json!({
                "schema_version": 1,
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "self",
                "reference": self.reference,
                "info": {"rate": self.rate, "study": self.study, "boss": self.boss, "self": true}
            }),
        ) {
            let rollback = match previous {
                Some(bytes) => {
                    fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, &self.path))
                }
                None => fs::remove_file(&self.path),
            };
            if let Err(rollback) = rollback {
                return Err(io::Error::other(format!(
                    "{error}. Falha ao restaurar feedback: {rollback}"
                )));
            }
            return Err(error);
        }
        Ok(())
    }
}
