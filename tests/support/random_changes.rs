//! Random changes of the Project Records of a project, for the tests that make something of the
//! state before a change and the change and compare it with all of it made anew: the derived
//! model (#631) and the validation (#632).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use project_kernel::{ProjectSnapshot, load_project};
use serde_json::{Value, json};

/// The texts of the Project Records of a state by their path.
pub type Texts = BTreeMap<String, String>;

/// The folder of the states made in memory; it does not exist.
pub const FOLDER: &str = "Musterhaus";

/// The state of `texts` with nothing of a state before it.
pub fn anew(texts: &Texts) -> ProjectSnapshot {
    let texts: Vec<_> = texts
        .iter()
        .map(|(path, text)| (PathBuf::from(path), Some(text.clone())))
        .collect();
    ProjectSnapshot::empty(FOLDER).as_loaded_from(FOLDER, &texts)
}

/// The state of `texts` made from the state `before` and the records that differ.
pub fn changed(before: &ProjectSnapshot, texts: &Texts) -> ProjectSnapshot {
    let gone = before
        .records()
        .iter()
        .map(|record| record.relative_path())
        .filter(|path| !texts.contains_key(path.to_str().unwrap()))
        .map(|path| (path.to_path_buf(), None));
    let written = texts
        .iter()
        .filter(|(path, text)| {
            before.record(path).map(|record| record.text()) != Some(text.as_str())
        })
        .map(|(path, text)| (PathBuf::from(path), Some(text.clone())));
    let changes: Vec<_> = gone.chain(written).collect();
    before.as_loaded_from(FOLDER, &changes)
}

/// Pseudo-random numbers, the same in every run (xorshift64*).
pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % end
    }

    pub fn of<'t, T>(&mut self, items: &'t [T]) -> &'t T {
        &items[self.below(items.len())]
    }
}

/// The strings of `json` that `is_wanted`, or its numbers, to change one of them.
pub fn leaves<'j>(json: &'j mut Value, is_wanted: &dyn Fn(&Value) -> bool) -> Vec<&'j mut Value> {
    match json {
        Value::Array(items) => items
            .iter_mut()
            .flat_map(|item| leaves(item, is_wanted))
            .collect(),
        Value::Object(fields) => fields
            .iter_mut()
            .flat_map(|(_, field)| leaves(field, is_wanted))
            .collect(),
        leaf if is_wanted(leaf) => vec![leaf],
        _ => Vec::new(),
    }
}

/// Every ID in `texts`, of an object, a Storey, an entry or the project, and one nothing has.
pub fn ids(texts: &Texts) -> Vec<String> {
    let mut ids = BTreeSet::from(["nothing-001".to_string()]);
    for json in texts
        .values()
        .filter_map(|text| serde_json::from_str::<Value>(text).ok())
    {
        let entries = ["entries", "storeys"]
            .into_iter()
            .filter_map(|key| json[key].as_array())
            .flatten();
        ids.extend(
            entries
                .chain([&json])
                .filter_map(|entity| Some(entity["id"].as_str()?.to_string())),
        );
    }
    ids.into_iter().collect()
}

/// Changes something at random in the project `texts`, which began as `original`, and says
/// what. The IDs are those of `original`, so that a reference also leads to what was deleted.
pub fn change(random: &mut Random, texts: &mut Texts, original: &Texts, ids: &[String]) -> String {
    let paths: Vec<String> = texts.keys().cloned().collect();
    let objects: Vec<String> = paths
        .iter()
        .filter(|path| path.starts_with("objects/"))
        .cloned()
        .collect();
    let some_path = |random: &mut Random| {
        if objects.is_empty() || random.below(3) == 0 {
            random.of(&paths).clone()
        } else {
            random.of(&objects).clone()
        }
    };
    let kind = random.below(16);
    match kind {
        // A record goes.
        0 if !objects.is_empty() => {
            let path = random.of(&objects);
            texts.remove(path);
            return format!("deleting {path}");
        }
        // One comes back, or is again as it was.
        1 | 2 => {
            let all: Vec<&String> = original.keys().collect();
            let path = *random.of(&all);
            texts.insert(path.clone(), original[path].clone());
            return format!("restoring {path}");
        }
        // A copy of a component, sometimes with the same ID, before or after the others.
        3 if !objects.is_empty() => {
            let from = random.of(&objects);
            let Ok(mut json) = serde_json::from_str::<Value>(&texts[from]) else {
                return "nothing".to_string();
            };
            let number = random.below(4);
            if random.below(3) > 0 {
                let kind = json["type"].as_str().unwrap_or("other").to_string();
                json["id"] = json!(format!("{kind}-90{number}"));
            }
            let folder = random.of(&["aaa", "wall-001", "zzz"]);
            let to = format!("objects/{folder}/copy-{number}.json");
            texts.insert(to.clone(), json.to_string());
            return format!("copying {from} to {to}");
        }
        // A file that is no JSON any more.
        4 if random.below(3) == 0 => {
            let path = some_path(random);
            texts.insert(path.clone(), "{".to_string());
            return format!("breaking {path}");
        }
        _ => {}
    }
    let path = some_path(random);
    let Ok(mut json) = serde_json::from_str::<Value>(&texts[&path]) else {
        return "nothing".to_string();
    };
    let what = match kind {
        // Another number, e.g. a coordinate, a thickness, an elevation.
        5..=8 => {
            let by = *random.of(&[-1.0, -0.3, 0.05, 0.1, 0.5, 2.0]);
            let mut numbers = leaves(&mut json, &Value::is_f64);
            if numbers.is_empty() {
                return "nothing".to_string();
            }
            let at = random.below(numbers.len());
            let number = numbers[at].as_f64().unwrap() + by;
            *numbers[at] = json!(number);
            format!("number {at} by {by}")
        }
        // A reference that leads elsewhere, or another ID.
        9..=11 => {
            let is_id = |leaf: &Value| {
                let text = leaf.as_str();
                text.is_some_and(|text| ids.iter().any(|id| id == text))
            };
            let mut references = leaves(&mut json, &is_id);
            if references.is_empty() {
                return "nothing".to_string();
            }
            let at = random.below(references.len());
            let id = random.of(ids);
            *references[at] = json!(id);
            format!("reference {at} to {id}")
        }
        // An entry of a list goes, or the first one comes last.
        12 => {
            let Some(entries) = ["entries", "storeys"]
                .into_iter()
                .find(|key| json[*key].as_array().is_some_and(|list| !list.is_empty()))
                .and_then(|key| json[key].as_array_mut())
            else {
                return "nothing".to_string();
            };
            let entry = entries.remove(random.below(entries.len()));
            if random.below(2) == 0 {
                entries.push(entry);
            }
            "an entry".to_string()
        }
        // A field gets a value that brings another component or entry into play.
        _ => {
            let id = random.of(ids).clone();
            let end = *random.of(&["start", "end"]);
            let other = *random.of(&["start", "end", "body"]);
            let (field, value) = match random.below(20) {
                0 | 1 => ("/parameters/heightReference", json!("slabTop")),
                2 => (
                    "/parameters/corner",
                    json!({ "end": end, "legWidth": 0.8, "post": null }),
                ),
                3 | 4 => (
                    "/references/connections",
                    json!({ end: [{ "wallRef": id, "end": other }] }),
                ),
                5 => ("/references/typeRef", json!(id)),
                6 => ("/references/hostRef", json!(id)),
                7 => ("/references/topStorey", json!(id)),
                8 => ("/parameters/materialRef", json!(id)),
                9 => ("/parameters/assemblyRef", json!(id)),
                10 => (
                    "/settings",
                    json!({ "pocketClearance": random.below(5) as f64 / 100.0 }),
                ),
                11 => ("/entries/0/visible", json!(random.below(2) == 0)),
                12 => ("/parameters/tread", json!({ "materialRef": id })),
                // Of a stair, whose landing and stringers not each one has.
                13 => ("/parameters/landing", json!({ "materialRef": id })),
                14 => (
                    "/parameters/form",
                    json!(random.of(&["landing", "winder", "spiral"])),
                ),
                15 => (
                    "/parameters/construction",
                    json!(random.of(&["solid", "stringer"])),
                ),
                // Another detail, also one its host does not have, and a role its kind has not.
                16 => (
                    "/parameters/part",
                    json!(random.of(&["frame", "glazing", "sill-exterior", "leaf"])),
                ),
                17 | 18 => ("/role", json!(random.of(&["block", "subblock"]))),
                _ => ("/entries/0/intersectionGroup", json!(random.below(3))),
            };
            let (parent, key) = field.rsplit_once('/').unwrap();
            match json.pointer_mut(parent).and_then(Value::as_object_mut) {
                Some(parent) => parent.insert(key.to_string(), value.clone()),
                None => return "nothing".to_string(),
            };
            format!("{field} = {value}")
        }
    };
    texts.insert(path.clone(), json.to_string());
    format!("{what} in {path}")
}

/// Whether two 3D Objects of `state` have the same ID.
pub fn has_doubled_ids(state: &ProjectSnapshot) -> bool {
    let ids: BTreeSet<&str> = state.objects().iter().map(|object| object.id()).collect();
    ids.len() < state.objects().len()
}

/// The texts of the project in `folder`.
pub fn texts_in(folder: &Path) -> Texts {
    load_project(folder)
        .unwrap()
        .records()
        .iter()
        .map(|record| {
            let path = record.relative_path().to_str().unwrap();
            (path.to_string(), record.text().to_string())
        })
        .collect()
}

/// Every folder with a `project.json` in `folder` and the folders below it.
pub fn projects_in(folder: &Path, projects: &mut Vec<PathBuf>) {
    if folder.join("project.json").is_file() {
        projects.push(folder.to_path_buf());
        return;
    }
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            projects_in(&path, projects);
        }
    }
}

/// The texts of `records`.
pub fn texts_of(records: &BTreeMap<String, Value>) -> Texts {
    records
        .iter()
        .map(|(path, json)| (path.clone(), json.to_string()))
        .collect()
}
