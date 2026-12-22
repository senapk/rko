//! Catálogo de fontes do repositório, compartilhado pelos adaptadores.
use crate::{
    application::source::SourceService,
    catalog::{Catalog, CatalogTask},
    error::{ErrorKind, TkoError},
    remote::{GitClient, SystemGit},
    repository::Repository,
};

#[derive(Debug, Clone)]
pub struct Workspace {
    pub catalogs: Vec<Catalog>,
}

impl Workspace {
    pub fn task(&self, reference: &str) -> Result<&CatalogTask, TkoError> {
        self.catalogs
            .iter()
            .flat_map(|catalog| &catalog.quests)
            .flat_map(|quest| &quest.tasks)
            .find(|task| format!("{}@{}", task.source, task.key) == reference)
            .ok_or_else(|| {
                TkoError::new(ErrorKind::NotFound, format!("task not found: {reference}"))
            })
    }
}

pub struct WorkspaceService<C = SystemGit> {
    pub sources: SourceService<C>,
}

impl WorkspaceService<SystemGit> {
    pub fn new(repository: Repository) -> Self {
        Self {
            sources: SourceService::new(repository),
        }
    }
}

impl<C: GitClient> WorkspaceService<C> {
    pub fn with_sources(sources: SourceService<C>) -> Self {
        Self { sources }
    }

    pub fn load(&self, refresh: bool) -> Result<Workspace, TkoError> {
        let language = super::language::current(&self.sources.repository)?;
        self.load_for_language(refresh, &language)
    }

    pub(super) fn load_for_language(
        &self,
        refresh: bool,
        language: &str,
    ) -> Result<Workspace, TkoError> {
        let config = self.sources.repository.load_config()?;
        let catalogs = config
            .profile
            .sources
            .keys()
            .map(|label| self.sources.catalog_with_language(label, refresh, language))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Workspace { catalogs })
    }
}
