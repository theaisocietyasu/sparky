//! Finding the passages of a file that match the question.

use std::fmt::Write as _;

/// Words too common to find a passage by.
const COMMON_WORDS: [&str; 40] = [
    "the", "and", "for", "are", "was", "were", "what", "when", "where", "which", "who", "why",
    "how", "does", "did", "this", "that", "these", "those", "with", "from", "into", "about",
    "have", "has", "had", "you", "your", "can", "could", "would", "should", "tell", "please",
    "file", "form", "document", "attached", "there", "they",
];
/// Letters a word needs to be a search term.
const SHORTEST_TERM: usize = 3;
/// Search terms taken from one question.
const MAX_TERMS: usize = 12;
/// Passages shown from one file.
const MAX_PASSAGES: usize = 8;
/// Two passages start at least this many lines apart.
const LINES_APART: usize = 5;

// "when is the final for this class" -> final, class. the common words match every line so they
// are useless for ranking.
/// The words of question a passage is ranked by: lowercase, three letters or more, not common.
pub fn search_terms(question: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for word in question
        .to_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
    {
        let useful = word.len() >= SHORTEST_TERM && !COMMON_WORDS.contains(&word);
        if useful && !terms.iter().any(|term| term == word) {
            terms.push(word.to_owned());
        }
        if terms.len() == MAX_TERMS {
            break;
        }
    }
    terms
}

// tiny search engine inside one file. every line gets a score = how many words of the question
// appear around it, best ones first. no embeddings needed, the file is one document and the
// question usually uses its words.
/// Up to eight passages of text holding the most terms, within limit characters, best first.
pub fn find_passages(text: &str, terms: &[String], limit: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut picked: Vec<usize> = Vec::new();
    let mut used = 0;
    let mut passages = String::new();
    for index in rank_lines(&lines, terms) {
        // neighbours of a good line also score well, so without this we'd show the same paragraph
        // five times.
        if picked
            .iter()
            .any(|&other| index.abs_diff(other) < LINES_APART)
        {
            continue;
        }
        let passage = passage_at(&lines, index);
        if used + passage.len() > limit {
            continue;
        }
        picked.push(index);
        used += passage.len();
        let _ = write!(passages, "[line {}]\n{passage}\n\n", index + 1);
        if picked.len() == MAX_PASSAGES {
            break;
        }
    }
    passages.trim_end().to_owned()
}

/// The lines that have a term on or near them, most terms first, then in file order.
fn rank_lines(lines: &[&str], terms: &[String]) -> Vec<usize> {
    let mut scored: Vec<(usize, usize)> = Vec::new();
    for index in 0..lines.len() {
        let nearby = lines_around(lines, index, 3).join(" ").to_lowercase();
        let score = terms
            .iter()
            .filter(|term| nearby.contains(term.as_str()))
            .count();
        if score > 0 {
            scored.push((score, index));
        }
    }
    scored.sort_by_key(|&(score, index)| (std::cmp::Reverse(score), index));
    scored.into_iter().map(|(_, index)| index).collect()
}

/// The passage shown for a line: the line before it and four after it.
fn passage_at(lines: &[&str], index: usize) -> String {
    let passage: Vec<&str> = lines_around(lines, index, 5)
        .iter()
        .map(|line| line.trim_end())
        .collect();
    passage.join("\n").trim().to_owned()
}

/// The line before index and count lines from it on, as far as the file goes.
fn lines_around<'a>(lines: &'a [&'a str], index: usize, count: usize) -> &'a [&'a str] {
    let end = (index + count).min(lines.len());
    &lines[index.saturating_sub(1)..end]
}
