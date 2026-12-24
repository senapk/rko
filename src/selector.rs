//! Filtragem de candidatos da CLI.

pub fn filter(candidates: &[String], query: &str) -> Vec<String> {
    let query = query.to_lowercase();
    candidates
        .iter()
        .filter(|item| item.to_lowercase().contains(&query))
        .cloned()
        .collect()
}
