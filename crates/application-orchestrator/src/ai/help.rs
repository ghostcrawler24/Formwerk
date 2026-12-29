//! The tool `read_help` (#521): questions about Formwerk itself, answered from the operating
//! help in `Documentation/zeichenwerkzeuge/` and `Documentation/ui/`, built into the program.
//!
//! Those files are mainly written for developers and describe planned features too, so only
//! what is marked for the user is read:
//!
//! - the sections `### …` of the part `## Bedienung` of a file, each with an optional line
//!   `<!-- Stichwörter: … -->` of further words to find it by;
//! - the lines `<!-- read_help geplant: … -->`, terms of what does not exist yet.
//!
//! A test (`tests/ai_help.rs`) fails for a file with neither, for one that is missing in
//! [`FILES`] and for a tool of the toolbar without help.

use std::collections::BTreeSet;

use ai_provider::AiTool;
use serde_json::{Value, json};

use super::registry::{AiToolAnswer, RegisteredAiTool};
use crate::Orchestrator;

/// „Hilfe lesen“: a section of the operating help.
pub(super) const READ_HELP: &str = "read_help";

/// The text of a file below `Documentation/`.
macro_rules! documentation {
    ($path:literal) => {
        include_str!(concat!("../../../../Documentation/", $path))
    };
}

/// The documentation the help is read from, in the order of its headings. A new file of the
/// two folders is added here.
const FILES: [&str; 16] = [
    documentation!("zeichenwerkzeuge/zeichenwerkzeuge-README.md"),
    documentation!("zeichenwerkzeuge/wand.md"),
    documentation!("zeichenwerkzeuge/decke.md"),
    documentation!("zeichenwerkzeuge/fenster-tuer.md"),
    documentation!("zeichenwerkzeuge/verschneidung.md"),
    documentation!("ui/ui-README.md"),
    documentation!("zeichenwerkzeuge/cad-attribute.md"),
    documentation!("zeichenwerkzeuge/2d-annotationen.md"),
    documentation!("zeichenwerkzeuge/dach.md"),
    documentation!("zeichenwerkzeuge/freiform.md"),
    documentation!("zeichenwerkzeuge/objekt.md"),
    documentation!("zeichenwerkzeuge/oeffnung.md"),
    documentation!("zeichenwerkzeuge/stuetze-balken.md"),
    documentation!("zeichenwerkzeuge/treppe.md"),
    documentation!("zeichenwerkzeuge/zone.md"),
    documentation!("zeichenwerkzeuge/zurueckgestellt.md"),
];

/// How many further headings an answer names beside the section it gives.
const FURTHER: usize = 5;

/// The words of a question that say nothing about its subject, as [`words`] gives them.
const STOPWORDS: &str = "wie ich ein eine einen einem einer der die das den dem des und oder zu \
     zum zur in im an am auf mit von vom aus als fuer bei ist es was wo man kann mache macht mir \
     du gibt welche bitte formwerk unterstuetzt";

/// A section `### …` of the help.
struct Section {
    title: &'static str,
    keywords: &'static str,
    text: String,
}

/// The sections and the planned terms of [`FILES`].
fn documentation() -> (Vec<Section>, Vec<&'static str>) {
    let mut sections: Vec<Section> = Vec::new();
    let mut planned = Vec::new();
    for file in FILES {
        let mut in_help = false;
        let mut in_section = false;
        for line in file.lines() {
            if let Some(terms) = comment(line, "read_help geplant:") {
                planned.extend(terms.split(',').map(str::trim));
            } else if let Some(heading) = line.strip_prefix("## ") {
                in_help = heading == "Bedienung";
                in_section = false;
            } else if !in_help {
                continue;
            } else if let Some(title) = line.strip_prefix("### ") {
                in_section = true;
                sections.push(Section {
                    title,
                    keywords: "",
                    text: String::new(),
                });
            } else if in_section && let Some(section) = sections.last_mut() {
                match comment(line, "Stichwörter:") {
                    Some(keywords) => section.keywords = keywords,
                    None => {
                        section.text.push_str(line);
                        section.text.push('\n');
                    }
                }
            }
        }
    }
    (sections, planned)
}

/// The content of the line `<!-- <name> … -->`.
fn comment(line: &'static str, name: &str) -> Option<&'static str> {
    line.strip_prefix("<!-- ")?
        .strip_prefix(name)?
        .strip_suffix("-->")
        .map(str::trim)
}

/// The words of `text` without [`STOPWORDS`], each reduced so that a question finds it: in
/// lower case, umlauts and ß written out, without the ending of plural or inflection.
fn words(text: &str) -> BTreeSet<String> {
    let text = text
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.len() > 1 && !STOPWORDS.split(' ').any(|stopword| stopword == *word))
        .map(stem)
        .collect()
}

/// `word` without its ending, and the plurals with an umlaut as their singular.
fn stem(word: &str) -> String {
    let stem = ["ern", "ere", "ert", "en", "er", "es", "em", "e", "n", "s"]
        .iter()
        .find_map(|ending| word.strip_suffix(ending).filter(|stem| stem.len() >= 3))
        .unwrap_or(word);
    stem.replace("waend", "wand")
        .replace("daech", "dach")
        .replace("raeum", "raum")
        .replace("boeg", "bog")
}

/// Whether `word` of a question names `other` of the help, also as a part of a compound.
fn matches(word: &str, other: &str) -> bool {
    word == other
        || (word.len() >= 4 && other.contains(word))
        || (other.len() >= 5 && word.contains(other))
}

/// The first of the `planned` terms that `query` asks for and no section of the help is
/// named after.
fn planned_term(
    query: &BTreeSet<String>,
    sections: &[Section],
    planned: &[&'static str],
) -> Option<&'static str> {
    planned.iter().copied().find(|term| {
        let term = words(term);
        let asked = term.iter().all(|part| {
            query
                .iter()
                .any(|word| word == part || (part.len() >= 5 && word.contains(part.as_str())))
        });
        asked
            && !sections.iter().any(|section| {
                let named = words(&format!("{} {}", section.title, section.keywords));
                term.is_subset(&named)
            })
    })
}

/// How well `section` answers `query`; `None` if not at all.
fn score(query: &BTreeSet<String>, section: &Section) -> Option<usize> {
    let title = words(section.title);
    let keywords = words(section.keywords);
    let text = words(&section.text);
    let found = |word: &str, of: &BTreeSet<String>| of.iter().any(|other| matches(word, other));
    // A word counts once, in the heading before the further words.
    let named: usize = query
        .iter()
        .map(|word| {
            if found(word, &title) {
                100
            } else if found(word, &keywords) {
                60
            } else {
                0
            }
        })
        .sum();
    let in_text = query.iter().filter(|word| found(word, &text)).count();
    if query.is_empty() || (named == 0 && in_text < query.len()) {
        return None;
    }
    // The more of its heading the question names, the better the section fits.
    let covered = title
        .iter()
        .filter(|other| query.iter().any(|word| matches(word, other)))
        .count();
    let exact = if *query == title { 1000 } else { 0 };
    Some(exact + named + in_text * 10 + covered * 50 / title.len().max(1))
}

/// The headings of `sections` as a list.
fn list(sections: &[&Section]) -> String {
    sections
        .iter()
        .map(|section| format!("- {}\n", section.title))
        .collect()
}

/// The answer to `query` and the line of the chat.
fn answer(query: &str) -> (String, String) {
    let (sections, planned) = documentation();
    let terms = words(query);
    let all: Vec<&Section> = sections.iter().collect();
    if let Some(term) = planned_term(&terms, &sections, &planned) {
        return (
            format!(
                "„{term}“ gibt es in Formwerk noch nicht, es ist erst geplant. Sag das dem \
                 Nutzer und beschreibe keine Bedienung dazu.\n\nWas es gibt, beschreiben diese \
                 Abschnitte (read_help mit der Überschrift):\n{}",
                list(&all)
            ),
            format!("Hilfe: „{term}“ ist erst geplant"),
        );
    }
    let mut hits: Vec<(usize, &Section)> = sections
        .iter()
        .filter_map(|section| Some((score(&terms, section)?, section)))
        .collect();
    // Stable: of equally good sections the one that comes first in the documentation.
    hits.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let Some((_, best)) = hits.first() else {
        return (
            format!(
                "Nichts gefunden zu „{query}“. Die Überschriften der Hilfe (read_help mit einer \
                 davon):\n{}",
                list(&all)
            ),
            "Überschriften der Hilfe gelesen".to_string(),
        );
    };
    let mut content = format!("# {}\n\n{}\n", best.title, best.text.trim());
    let further: Vec<&Section> = hits
        .iter()
        .skip(1)
        .take(FURTHER)
        .map(|(_, section)| *section)
        .collect();
    if !further.is_empty() {
        content.push_str(&format!(
            "\nAuch passend (read_help mit der Überschrift liest den Abschnitt):\n{}",
            list(&further)
        ));
    }
    (content, format!("Hilfe „{}“ gelesen", best.title))
}

/// The tool „Hilfe lesen“ for the AI Command Registry.
pub(super) fn registered() -> RegisteredAiTool {
    RegisteredAiTool::own_reading(tool(), read_help)
}

fn tool() -> AiTool {
    AiTool {
        name: READ_HELP.to_string(),
        description: "Liest die Bedienungshilfe von Formwerk, für Fragen zur Software („Wie \
                      zeichne ich …?“, Tasten, Werkzeuge, Menüs). Gibt den Abschnitt, der zur \
                      Überschrift oder zum Stichwort am besten passt, sonst die Liste der \
                      Überschriften, und sagt, wenn etwas erst geplant ist."
            .to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Überschrift oder Stichwörter, z. B. gedrehtes Rechteck",
                },
            },
            "required": ["query"],
            "additionalProperties": false,
        }),
    }
}

/// „Hilfe lesen“: the section of the help for `arguments.query`, and the line of the chat.
fn read_help(_orchestrator: &Orchestrator, arguments: &Value) -> Result<AiToolAnswer, String> {
    let Some(query) = arguments.get("query").and_then(Value::as_str) else {
        return Err("read_help braucht eine Überschrift oder ein Stichwort (query).".to_string());
    };
    let (content, line) = answer(query);
    Ok(AiToolAnswer::new(content, line))
}
