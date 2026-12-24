//! Navegação visual local à TUI.
use super::highlight::normalized;
use tko::{application::workspace::Workspace, catalog::TreeFormat, styled_text::StyledText};

struct Quest {
    reference: String,
    title: String,
    display: StyledText,
    tasks: Vec<Task>,
    expanded: bool,
}

struct Task {
    title: String,
    display: StyledText,
    display_without_statistics: StyledText,
    reference: String,
}

pub(super) struct Row {
    pub display: StyledText,
    pub quest: bool,
    pub reference: Option<String>,
    pub task_references: Vec<String>,
    pub expanded: bool,
}

pub(super) struct Tree {
    quests: Vec<Quest>,
    cursor: usize,
    search: Option<String>,
    backup: Option<(usize, Vec<bool>)>,
    show_statistics: bool,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub(super) struct TreeState {
    expanded: Vec<String>,
    selected: String,
    selected_index: usize,
    #[serde(alias = "show_history_counts")]
    show_statistics: bool,
}

impl Default for TreeState {
    fn default() -> Self {
        Self {
            expanded: Vec::new(),
            selected: String::new(),
            selected_index: 0,
            show_statistics: true,
        }
    }
}

impl Tree {
    pub fn new(workspace: &Workspace) -> Self {
        let format = TreeFormat {
            width: 100,
            ..TreeFormat::default()
        };
        let mut quests = Vec::new();
        for catalog in &workspace.catalogs {
            let key_pad = catalog
                .quests
                .iter()
                .flat_map(|quest| &quest.tasks)
                .map(|task| task.source.chars().count() + 1 + task.key.chars().count())
                .max()
                .unwrap_or(0);
            let quest_pad = catalog
                .quests
                .iter()
                .map(|quest| quest.key.chars().count())
                .max()
                .unwrap_or(0);
            for quest in &catalog.quests {
                quests.push(Quest {
                    reference: format!("{}@{}", quest.source, quest.key),
                    title: format!("{}: {}", quest.source, quest.title),
                    display: format.quest(quest, true),
                    tasks: quest
                        .tasks
                        .iter()
                        .map(|task| Task {
                            title: format!("{} — {}", task.key, task.title),
                            display: format.task_for_tree(task, key_pad, quest_pad, true),
                            display_without_statistics: format
                                .task_for_tree(task, key_pad, quest_pad, false),
                            reference: format!("{}@{}", task.source, task.key),
                        })
                        .collect(),
                    expanded: true,
                });
            }
        }
        Self {
            quests,
            cursor: 0,
            search: None,
            backup: None,
            show_statistics: true,
        }
    }

    fn reference_at(&self, (quest, task): (usize, Option<usize>)) -> &str {
        let quest = &self.quests[quest];
        task.map_or(quest.reference.as_str(), |index| {
            &quest.tasks[index].reference
        })
    }

    pub fn restore(&mut self, state: TreeState) {
        self.show_statistics = state.show_statistics;
        for quest in &mut self.quests {
            quest.expanded = state.expanded.contains(&quest.reference)
                || quest
                    .tasks
                    .iter()
                    .any(|task| task.reference == state.selected);
        }
        let positions = self.positions();
        self.cursor = positions
            .iter()
            .position(|&position| self.reference_at(position) == state.selected)
            .unwrap_or_else(|| state.selected_index.min(positions.len().saturating_sub(1)));
    }

    pub fn saved_state(&mut self) -> TreeState {
        if self.search.is_some() {
            self.cancel_search();
        }
        TreeState {
            expanded: self
                .quests
                .iter()
                .filter(|quest| quest.expanded)
                .map(|quest| quest.reference.clone())
                .collect(),
            selected: self
                .positions()
                .get(self.cursor)
                .map_or_else(String::new, |&position| {
                    self.reference_at(position).to_owned()
                }),
            selected_index: self.cursor,
            show_statistics: self.show_statistics,
        }
    }

    fn positions(&self) -> Vec<(usize, Option<usize>)> {
        let mut positions = Vec::new();
        for (q, quest) in self.quests.iter().enumerate() {
            if let Some(query) = self.search.as_ref().filter(|s| !s.is_empty()) {
                let query = normalized(query);
                let quest_match = normalized(&quest.title).contains(&query);
                let matches: Vec<_> = quest
                    .tasks
                    .iter()
                    .enumerate()
                    .filter(|(_, task)| normalized(&task.title).contains(&query))
                    .map(|(t, _)| (q, Some(t)))
                    .collect();
                if quest_match || !matches.is_empty() {
                    positions.push((q, None));
                    positions.extend(matches);
                }
            } else {
                positions.push((q, None));
                if quest.expanded {
                    positions.extend((0..quest.tasks.len()).map(|t| (q, Some(t))));
                }
            }
        }
        positions
    }

    pub fn search_text(&self) -> Option<&str> {
        self.search.as_deref()
    }

    pub fn start_search(&mut self) {
        if self.search.is_none() {
            self.backup = Some((
                self.cursor,
                self.quests.iter().map(|q| q.expanded).collect(),
            ));
            self.search = Some(String::new());
        }
    }

    pub fn update_search(&mut self, query: String) {
        if self.search.is_some() {
            self.search = Some(query);
            self.cursor = self.backup.as_ref().map_or(0, |(cursor, _)| *cursor);
            // Focus the first matching row, skipping headings shown only for context.
            let positions = self.positions();
            if let Some(query) = self
                .search
                .as_ref()
                .map(|s| normalized(s))
                .filter(|s| !s.is_empty())
            {
                self.cursor = positions
                    .iter()
                    .position(|&(q, task)| {
                        let quest = &self.quests[q];
                        let title = task.map_or(&quest.title, |t| &quest.tasks[t].title);
                        normalized(title).contains(&query)
                    })
                    .unwrap_or(0);
            }
        }
    }

    pub fn cancel_search(&mut self) {
        self.search = None;
        if let Some((cursor, expanded)) = self.backup.take() {
            self.cursor = cursor;
            for (quest, open) in self.quests.iter_mut().zip(expanded) {
                quest.expanded = open;
            }
        }
    }

    pub fn finish_search(&mut self) {
        let chosen = self.positions().get(self.cursor).copied();
        if chosen.is_none() {
            self.cancel_search();
            return;
        }
        self.search = None;
        self.backup = None;
        let (q, task) = chosen.unwrap();
        if task.is_some() {
            self.quests[q].expanded = true;
        }
        self.cursor = self
            .positions()
            .iter()
            .position(|p| *p == (q, task))
            .unwrap_or(0);
    }

    pub fn rows(&self) -> Vec<Row> {
        self.positions()
            .into_iter()
            .map(|(q, t)| {
                let quest = &self.quests[q];
                Row {
                    display: t.map_or_else(
                        || quest.display.clone(),
                        |t| {
                            let task = &quest.tasks[t];
                            if self.show_statistics {
                                task.display.clone()
                            } else {
                                task.display_without_statistics.clone()
                            }
                        },
                    ),
                    reference: t.map(|t| quest.tasks[t].reference.clone()),
                    task_references: if t.is_none() {
                        quest
                            .tasks
                            .iter()
                            .map(|task| task.reference.clone())
                            .collect()
                    } else {
                        Vec::new()
                    },
                    quest: t.is_none(),
                    expanded: quest.expanded
                        || self.search.as_ref().is_some_and(|s| !s.is_empty())
                            && t.is_none()
                            && quest.tasks.iter().any(|task| {
                                normalized(&task.title).contains(&normalized(
                                    self.search.as_deref().unwrap_or_default(),
                                ))
                            }),
                }
            })
            .collect()
    }

    pub fn selected_index(&self) -> Option<usize> {
        (self.cursor < self.positions().len()).then_some(self.cursor)
    }

    pub fn move_by(&mut self, delta: isize) {
        self.cursor = self
            .cursor
            .saturating_add_signed(delta)
            .min(self.positions().len().saturating_sub(1));
    }
    pub fn home(&mut self) {
        self.cursor = 0;
    }
    pub fn end(&mut self) {
        self.cursor = self.positions().len().saturating_sub(1);
    }

    pub fn move_left(&mut self) {
        let positions = self.positions();
        let Some(&(quest, task)) = positions.get(self.cursor) else {
            return;
        };
        if task.is_some() {
            self.cursor = positions
                .iter()
                .position(|position| *position == (quest, None))
                .unwrap_or(self.cursor);
        } else if self.quests[quest].expanded {
            self.quests[quest].expanded = false;
        } else if let Some(previous) = positions[..self.cursor]
            .iter()
            .rposition(|(_, task)| task.is_none())
        {
            self.cursor = previous;
        }
    }

    pub fn move_right(&mut self) {
        let positions = self.positions();
        let Some(&(quest, task)) = positions.get(self.cursor) else {
            return;
        };
        if task.is_none() && !self.quests[quest].expanded {
            self.quests[quest].expanded = true;
        } else if let Some(next) = positions
            .iter()
            .enumerate()
            .skip(self.cursor + 1)
            .find(|(_, (candidate, task))| *candidate != quest && task.is_none())
            .map(|(index, _)| index)
        {
            self.cursor = next;
        }
    }
    pub fn set_all_expanded(&mut self, expanded: bool) {
        let selected = self.positions().get(self.cursor).copied();
        for quest in &mut self.quests {
            quest.expanded = expanded;
        }
        self.cursor = selected
            .and_then(|(quest, task)| {
                let target = (quest, if expanded { task } else { None });
                self.positions()
                    .iter()
                    .position(|&position| position == target)
            })
            .unwrap_or_default();
    }

    pub fn toggle_statistics(&mut self) -> bool {
        self.show_statistics = !self.show_statistics;
        self.show_statistics
    }

    pub fn toggle(&mut self) {
        if let Some(&(q, None)) = self.positions().get(self.cursor) {
            self.quests[q].expanded = !self.quests[q].expanded;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tko::catalog::Catalog;

    #[test]
    fn navigation_expands_and_collapses_quests() {
        let workspace = Workspace {
            catalogs: vec![Catalog::parse(
                "labs",
                "## First <!-- @first -->\n- [ ] [A](a/README.md)\n## Second <!-- @second -->\n- [ ] [B](b/README.md)\n",
                false,
            )],
        };
        let mut tree = Tree::new(&workspace);
        assert_eq!(tree.rows().len(), 4);
        tree.move_by(1);
        tree.move_left();
        assert_eq!(tree.selected_index(), Some(0));
        tree.move_left();
        assert_eq!(tree.rows().len(), 3);
        tree.move_right();
        assert_eq!(tree.selected_index(), Some(0));
        tree.end();
        assert_eq!(tree.selected_index(), Some(3));
        tree.move_by(10);
        assert_eq!(tree.selected_index(), Some(3));
    }

    #[test]
    fn horizontal_arrows_follow_tko_quest_and_parent_jumps() {
        let workspace = Workspace {
            catalogs: vec![Catalog::parse(
                "labs",
                "## First <!-- @first -->\n- [ ] [A](a/README.md)\n- [ ] [B](b/README.md)\n## Second <!-- @second -->\n- [ ] [C](c/README.md)\n## Third <!-- @third -->\n- [ ] [D](d/README.md)\n",
                false,
            )],
        };
        let mut tree = Tree::new(&workspace);

        tree.move_right();
        assert_eq!(tree.selected_index(), Some(3)); // next quest
        tree.move_left();
        assert_eq!(tree.selected_index(), Some(3)); // collapse, stay on quest
        tree.move_left();
        assert_eq!(tree.selected_index(), Some(0)); // previous quest
        tree.move_left();
        assert_eq!(tree.selected_index(), Some(0)); // collapse first quest
        tree.move_right();
        assert_eq!(tree.selected_index(), Some(0)); // expand, stay on quest
        tree.move_by(2);
        tree.move_left();
        assert_eq!(tree.selected_index(), Some(0)); // task to its parent
        tree.move_by(2);
        tree.move_right();
        assert_eq!(tree.selected_index(), Some(3)); // task to next quest
    }

    #[test]
    fn rows_use_catalog_metrics_and_list_colors() {
        let mut catalog = Catalog::parse(
            "labs",
            "## First <!-- @first -->\n- [ ] `eval=diff` [A](a/README.md)\n",
            true,
        );
        let task = &mut catalog.quests[0].tasks[0];
        task.xp = 2.0;
        task.minutes = 31;
        task.percent = 75.0;
        task.feedback = true;
        task.downloaded = true;
        let tree = Tree::new(&Workspace {
            catalogs: vec![catalog],
        });
        let row = tree.rows().into_iter().find(|row| !row.quest).unwrap();
        let text = row.display.plain_text();
        assert!(text.contains("00h31"));
        assert!(text.contains("75%"));
        assert!(text.contains("@a"));
        assert!(
            row.display
                .runs
                .iter()
                .any(|run| run.style.foreground == Some('g'))
        );
        assert!(
            row.display
                .runs
                .iter()
                .any(|run| run.style.foreground == Some('y'))
        );
        assert!(
            row.display
                .runs
                .iter()
                .any(|run| run.style.foreground == Some('c'))
        );
        assert!(
            row.display
                .runs
                .iter()
                .any(|run| run.style.foreground == Some('m'))
        );
    }

    #[test]
    fn search_filters_accents_and_focuses_chosen_task() {
        let workspace = Workspace {
            catalogs: vec![Catalog::parse(
                "labs",
                "## Basics <!-- @basics -->\n- [ ] [Árvore](tree/README.md)\n- [ ] [Árvore binária](binary/README.md)\n## Other <!-- @other -->\n- [ ] [Sort](sort/README.md)\n",
                false,
            )],
        };
        let mut tree = Tree::new(&workspace);
        tree.start_search();
        tree.update_search("arvore".into());
        assert_eq!(tree.rows().len(), 3);
        tree.move_by(1);
        tree.finish_search();
        assert!(tree.search_text().is_none());
        assert!(
            tree.rows()[tree.selected_index().unwrap()]
                .display
                .plain_text()
                .contains("Árvore binária")
        );
    }

    #[test]
    fn search_can_focus_a_quest_and_restore_selection_when_cleared() {
        let workspace = Workspace {
            catalogs: vec![Catalog::parse(
                "labs",
                "## Basics <!-- @basics -->\n- [ ] [A](a/README.md)\n## Sorting <!-- @sorting -->\n- [ ] [B](b/README.md)\n",
                false,
            )],
        };
        let mut tree = Tree::new(&workspace);
        tree.end();
        tree.start_search();
        tree.update_search("Sorting".into());
        assert_eq!(tree.selected_index(), Some(0));
        assert!(tree.rows()[0].quest);
        tree.update_search(String::new());
        assert_eq!(tree.selected_index(), Some(3));
        tree.cancel_search();
        assert_eq!(tree.selected_index(), Some(3));
    }

    #[test]
    fn cancel_and_empty_results_restore_previous_selection() {
        let workspace = Workspace {
            catalogs: vec![Catalog::parse(
                "labs",
                "## Basics\n- [ ] [A](a/README.md)\n- [ ] [B](b/README.md)\n",
                false,
            )],
        };
        let mut tree = Tree::new(&workspace);
        tree.end();
        tree.start_search();
        tree.update_search("missing".into());
        assert!(tree.rows().is_empty());
        tree.finish_search();
        assert_eq!(tree.selected_index(), Some(2));
    }
}
