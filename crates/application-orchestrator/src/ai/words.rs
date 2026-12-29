//! The words of a text for the searches of the AI, in the operating help (`help.rs`) and in
//! the earlier conversations (`recall.rs`): a question finds a word in any inflection, in
//! capitals or not, and as a part of a compound.

use std::collections::BTreeSet;

/// The words of a question that say nothing about its subject, before their ending goes.
const STOPWORDS: &str = "wie ich ein eine einen einem einer der die das den dem des und oder zu \
     zum zur in im an am auf mit von vom aus als fuer bei ist es was wo man kann mache macht mir \
     du gibt welche bitte formwerk unterstuetzt wir haben hat hatten habe war waren \
     natuerlich";

/// The words of `text` as [`reduced`] gives them, without those that say nothing.
pub(super) fn words(text: &str) -> BTreeSet<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter_map(reduced)
        .collect()
}

/// `word` as a search compares it: in lower case, umlauts and ß written out, without the
/// ending of plural or inflection. `None` for a single character and for one of [`STOPWORDS`].
pub(super) fn reduced(word: &str) -> Option<String> {
    let word = word
        .to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    let says_something = word.len() > 1 && !STOPWORDS.split(' ').any(|stopword| stopword == word);
    says_something.then(|| stem(&word))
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

/// Whether `word` of a question names `other` of the text, also as a part of a compound.
pub(super) fn matches(word: &str, other: &str) -> bool {
    word == other
        || (word.len() >= 4 && other.contains(word))
        || (other.len() >= 5 && word.contains(other))
}
