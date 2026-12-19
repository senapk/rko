use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(super) fn normalized(text: &str) -> String {
    text.to_lowercase()
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// Split the original text without losing its spelling or combining marks.
pub(super) fn parts(text: &str, query: &str) -> Vec<(String, bool)> {
    let query = normalized(query);
    if query.is_empty() {
        return vec![(text.to_owned(), false)];
    }
    let chars: Vec<char> = text.chars().collect();
    let mut folded = String::new();
    let mut source = Vec::new();
    for (index, ch) in chars.iter().enumerate() {
        let piece = normalized(&ch.to_string());
        source.extend(std::iter::repeat_n(index, piece.len()));
        folded.push_str(&piece);
    }
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (start, matched) in folded.match_indices(&query) {
        let from = source[start];
        let mut end = source[start + matched.len() - 1] + 1;
        while end < chars.len() && is_combining_mark(chars[end]) {
            end += 1;
        }
        if let Some(last) = ranges.last_mut()
            && from <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            ranges.push((from, end));
        }
    }
    let mut result = Vec::new();
    let mut cursor = 0;
    for (start, end) in ranges {
        if cursor < start {
            result.push((chars[cursor..start].iter().collect(), false));
        }
        result.push((chars[start..end].iter().collect(), true));
        cursor = end;
    }
    if cursor < chars.len() {
        result.push((chars[cursor..].iter().collect(), false));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_original_spelling_and_combining_marks() {
        assert_eq!(
            parts("Árvore e a\u{301}rvore", "ARVORE"),
            vec![
                ("Árvore".into(), true),
                (" e ".into(), false),
                ("a\u{301}rvore".into(), true)
            ]
        );
    }

    #[test]
    fn handles_compatibility_characters_and_empty_queries() {
        assert_eq!(
            parts("ﬃ x", "fi"),
            vec![("ﬃ".into(), true), (" x".into(), false)]
        );
        assert_eq!(parts("abc", ""), vec![("abc".into(), false)]);
        assert_eq!(parts("abc", "z"), vec![("abc".into(), false)]);
    }
}
