//! Branch Codes (#455, ADR 0019): the optional Project Record `branch-codes.json` holds the
//! Branch Code of every Model Branch but `main`, the short code its Branch IDs carry
//! (`wall~DV-7f3k9q`). A code has 1 to 4 characters of `A–Z` and `0–9` and starts with a
//! letter. Two branches with the same code are only a Warning: the random part keeps their
//! Branch IDs apart anyway. The record is written by the Application Orchestrator when a
//! branch is created or its code changed; the kernel validates it and reads it.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::ProjectSnapshot;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;

/// Path of the record, relative to the project folder.
pub const BRANCH_CODES_RECORD: &str = "branch-codes.json";

/// The most characters of a Branch Code.
const MAX_CODE_LENGTH: usize = 4;

/// The most words of a branch name whose initials make a suggested code.
const MAX_SUGGESTED_INITIALS: usize = 3;

/// Whether `code` is a Branch Code: 1 to 4 characters of `A–Z` and `0–9`, a letter first.
pub fn is_valid_branch_code(code: &str) -> bool {
    code.len() <= MAX_CODE_LENGTH
        && code.starts_with(|first: char| first.is_ascii_uppercase())
        && code
            .chars()
            .all(|character| character.is_ascii_uppercase() || character.is_ascii_digit())
}

/// The Branch Codes of `snapshot` by branch name; empty without `branch-codes.json` or with a
/// record that cannot be read. Codes of the wrong form are kept (validation reports them).
pub fn branch_codes(snapshot: &ProjectSnapshot) -> BTreeMap<String, String> {
    snapshot
        .record(BRANCH_CODES_RECORD)
        .map(|record| parse_branch_codes(record.text()))
        .unwrap_or_default()
}

/// The Branch Code of the branch `branch` in the state `snapshot`: how the ID scheme *Branch
/// with Code* of the current branch is found. `None` for `main` and for a branch without an
/// entry.
pub fn branch_code_of(snapshot: &ProjectSnapshot, branch: &str) -> Option<String> {
    branch_codes(snapshot).remove(branch)
}

/// The Branch Codes in the text of a `branch-codes.json`, e.g. of another commit, by branch
/// name; empty if the text cannot be read.
pub fn parse_branch_codes(text: &str) -> BTreeMap<String, String> {
    serde_json::from_str::<Value>(text)
        .ok()
        .as_ref()
        .and_then(|json| json.get("codes"))
        .and_then(Value::as_object)
        .map(|codes| {
            codes
                .iter()
                .filter_map(|(branch, code)| Some((branch.clone(), code.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// The text of `branch-codes.json` with `code` for the branch `branch`: a new record
/// without `existing`, otherwise the record as it is with the entry set and the codes sorted
/// by branch name. `None` if `existing` is no record that can take the entry (no JSON
/// object, or `codes` is no object), so it is never overwritten.
pub fn branch_codes_text_with(existing: Option<&str>, branch: &str, code: &str) -> Option<String> {
    let Some(existing) = existing else {
        return Some(new_record_text(&BTreeMap::from([(
            branch.to_string(),
            code.to_string(),
        )])));
    };
    let mut json = serde_json::from_str::<Value>(existing).ok()?;
    let codes = json.as_object_mut()?.get_mut("codes")?.as_object_mut()?;
    codes.insert(branch.to_string(), Value::String(code.to_string()));
    let mut entries = std::mem::take(codes).into_iter().collect::<Vec<_>>();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    *codes = entries.into_iter().collect::<Map<_, _>>();
    Some(format_project_record(&json))
}

/// `branch-codes.json` after a merge of `incoming` into `target` from their common state `base`
/// (the three snapshots in that order): per branch name, the incoming side's code if only it
/// changed the entry, else the target's. The target's record keeps its other fields. `None`
/// if that is the target's record as it is.
pub(crate) fn merged_branch_codes(
    [base, target, incoming]: [&ProjectSnapshot; 3],
) -> Option<String> {
    let [base, target_codes, incoming] = [base, target, incoming].map(branch_codes);
    let mut text = target
        .record(BRANCH_CODES_RECORD)
        .map(|record| record.text().to_string());
    let mut changed = false;
    for (branch, code) in &incoming {
        let now = target_codes.get(branch);
        if now == Some(code) || (base.get(branch) == Some(code) && now.is_some()) {
            continue;
        }
        if now.is_some() && base.get(branch) != now {
            // Both changed the entry: the target's stays.
            continue;
        }
        text = Some(branch_codes_text_with(text.as_deref(), branch, code)?);
        changed = true;
    }
    changed.then_some(text?)
}

/// The text of a new `branch-codes.json` with `codes`, as a new project gets it (empty).
pub(crate) fn new_record_text(codes: &BTreeMap<String, String>) -> String {
    format_project_record(&BranchCodesJson {
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "branchCodes",
        codes,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BranchCodesJson<'a> {
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    codes: &'a BTreeMap<String, String>,
}

/// The code suggested for a new branch `name`: the initials of its words, at most three, or
/// the first two letters of a single word, in capitals. The words are separated by `-`, `_`,
/// spaces, `/` and digits, and begin at a capital after a lower-case letter
/// (`dachVariante`). If `is_taken` says the code is, a digit from 2 to 9 is appended, the
/// first one that is not; if all are, the code with 9 is returned. A name without a letter
/// gives `BR`.
pub fn suggest_branch_code(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let words = words_of(name);
    let base = match words.as_slice() {
        [] => "BR".to_string(),
        [word] => word.chars().take(2).collect(),
        words => words
            .iter()
            .filter_map(|word| word.chars().next())
            .take(MAX_SUGGESTED_INITIALS)
            .collect(),
    };
    if !is_taken(&base) {
        return base;
    }
    let mut last = base.clone();
    for digit in '2'..='9' {
        last = format!("{base}{digit}");
        if !is_taken(&last) {
            break;
        }
    }
    last
}

/// The words of a branch name in capitals, letters of `A–Z` only.
fn words_of(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut previous_lower = false;
    for character in name.chars() {
        if character.is_ascii_alphabetic() {
            if character.is_ascii_uppercase() && previous_lower && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            previous_lower = character.is_ascii_lowercase();
            word.push(character.to_ascii_uppercase());
        } else if character.is_alphabetic() {
            // A letter beyond A–Z (ä, é): left out, but no separator.
        } else {
            previous_lower = false;
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}
