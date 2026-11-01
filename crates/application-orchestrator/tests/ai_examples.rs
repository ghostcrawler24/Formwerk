//! Beispiele je Befehl als Golden Tests (#287) at Seam B (ADR 0001): zu jedem Befehl von
//! `propose_change` liegt unter `fixtures/ai-examples/<befehl>/` ein geprüftes Beispiel, das
//! `describe_type` zeigt:
//!
//! - `before.txt`: das Projekt als Stand vorher, ein Ordner unter `fixtures/` (meist
//!   `ai-tasks/project`; ein Ordner `before/` im Beispiel ersetzt die Datei);
//! - `input.json`: die Eingabe von `propose_change`, genau so, wie die KI sie schickt;
//! - `after/`: die geänderten und neuen Dateien nachher, mit ihren Pfaden im Projekt;
//! - `deleted.txt`: die gelöschten Dateien, eine je Zeile; fehlt, wenn keine gelöscht wird.
//!
//! Der Test spielt die Eingabe über den Orchestrator (ScriptedProvider, Full Access) auf einer
//! Kopie des Projekts und vergleicht die Dateien danach mit `after/` und `deleted.txt`. Das
//! Provenance Log und das Repository zählen nicht. Neu schreiben (im Wurzelordner des Repos)
//! und einchecken:
//!
//! `FORMWERK_UPDATE_AI_EXAMPLES=1 cargo test -p application-orchestrator --test ai_examples`

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiEntryStatus, AiMode, AiOrder, AiOrderStatus, ProposedChange,
    run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, folder_contents, orchestrator_with};

/// The environment variable that writes the examples anew instead of checking them.
const UPDATE_EXAMPLES: &str = "FORMWERK_UPDATE_AI_EXAMPLES";

/// The command of `propose_change` that `change` is, by the `type` of its input. The `match`
/// has no wildcard, so a new variant does not compile before it is named here, and
/// [`every_command_has_an_example`] then asks for its example.
fn command_name(change: &ProposedChange) -> &'static str {
    match change {
        ProposedChange::CreateWall(_) => "createWall",
        ProposedChange::CreateWalls { .. } => "createWalls",
        ProposedChange::MoveObjects { .. } => "moveObjects",
        ProposedChange::MoveCorner(_) => "moveCorner",
        ProposedChange::SplitWall(_) => "splitWall",
        ProposedChange::DeleteObjects { .. } => "deleteObjects",
        ProposedChange::ChangeObjectParameters { .. } => "changeObjectParameters",
        ProposedChange::JoinCorners { .. } => "joinCorners",
        ProposedChange::SwitchReferenceSides { .. } => "switchReferenceSides",
        ProposedChange::OffsetWall { .. } => "offsetWall",
        ProposedChange::MoveToStoreys { .. } => "moveToStoreys",
        ProposedChange::TransformObjects(_) => "transformObjects",
        ProposedChange::TrimWall(_) => "trimWall",
        ProposedChange::SplitObjects { .. } => "splitObjects",
        ProposedChange::CurveWall(_) => "curveWall",
        ProposedChange::AdjustWalls(_) => "adjustWalls",
        ProposedChange::ChangeStoreys { .. } => "changeStoreys",
    }
}

/// The names of the commands, one per variant of [`ProposedChange`]; the folders of the
/// examples must be exactly these (see [`every_command_has_an_example`]).
const COMMANDS: [&str; 17] = [
    "adjustWalls",
    "changeObjectParameters",
    "changeStoreys",
    "createWall",
    "createWalls",
    "curveWall",
    "deleteObjects",
    "joinCorners",
    "moveCorner",
    "moveObjects",
    "moveToStoreys",
    "offsetWall",
    "splitObjects",
    "splitWall",
    "switchReferenceSides",
    "transformObjects",
    "trimWall",
];

fn examples_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-examples")
}

/// The names of the folders of the examples, sorted.
fn example_names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(examples_folder())
        .expect("fixtures/ai-examples should be readable")
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The input of the example `name`, as the file holds it.
fn input(name: &str) -> Value {
    let path = examples_folder().join(name).join("input.json");
    serde_json::from_str(&fs::read_to_string(&path).expect("the example has an input.json"))
        .expect("input.json is JSON")
}

/// The project folder under `fixtures/` that is the Stand vorher of the example `name`.
fn before_fixture(name: &str) -> String {
    if examples_folder().join(name).join("before").is_dir() {
        return format!("ai-examples/{name}/before");
    }
    fs::read_to_string(examples_folder().join(name).join("before.txt"))
        .expect("the example has a before.txt or a folder before/")
        .trim()
        .to_string()
}

/// Every file of the project outside its repository and Provenance Log, as text with `\n`.
fn project_files(project: &Path) -> BTreeMap<String, String> {
    folder_contents(project)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with("provenance/"))
        .map(|(path, bytes)| {
            let text = String::from_utf8(bytes).expect("project files are text");
            (path, text.replace("\r\n", "\n"))
        })
        .collect()
}

/// What the example `name` does to the project: the files that are new or changed with their
/// text after, and the paths of the deleted ones, both sorted. Fails if the AI does not get
/// its input applied.
fn play(name: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let script = json!([
        { "toolCalls": [{ "name": "propose_change", "arguments": input(name) }] },
        { "text": "Fertig." }
    ]);
    let user_data = UserDataFolder::new();
    let project = support::fixture_project(&before_fixture(name));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        std::sync::Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap()),
    );
    let before = project_files(project.path());
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        text: format!("Beispiel {name}"),
        mode: AiMode::FullAccess,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let entries: Vec<_> = end
        .lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::ChangeSet { entries } => Some(entries),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(entries.len(), 1, "one entry: {:?}", end.lines);
    assert_eq!(
        entries[0].status,
        AiEntryStatus::Accepted,
        "the example is applied: {:?}",
        entries[0]
    );
    let after = project_files(project.path());
    let changed = after
        .iter()
        .filter(|(path, text)| before.get(*path) != Some(*text))
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect();
    let deleted = before
        .keys()
        .filter(|path| !after.contains_key(*path))
        .cloned()
        .collect();
    (changed, deleted)
}

/// The files of `after/` of the example `name` with their text, and `deleted.txt` as paths.
fn written(name: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let folder = examples_folder().join(name);
    let read = |path: PathBuf| fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let after: BTreeMap<String, String> = folder_contents(&folder.join("after"))
        .into_iter()
        .map(|(path, _)| {
            let text = read(folder.join("after").join(&path));
            (path, text)
        })
        .collect();
    let deleted = fs::read_to_string(folder.join("deleted.txt"))
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default();
    (after, deleted)
}

/// Writes `after/` and `deleted.txt` of the example `name` anew.
fn write(name: &str, changed: &BTreeMap<String, String>, deleted: &[String]) {
    let folder = examples_folder().join(name);
    let after = folder.join("after");
    let _ = fs::remove_dir_all(&after);
    for (path, text) in changed {
        let target = after.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, text).unwrap();
    }
    let list = folder.join("deleted.txt");
    let _ = fs::remove_file(&list);
    if !deleted.is_empty() {
        fs::write(list, deleted.join("\n") + "\n").unwrap();
    }
}

#[test]
fn every_example_gives_the_files_after() {
    let update = std::env::var_os(UPDATE_EXAMPLES).is_some();
    for name in example_names() {
        let (changed, deleted) = play(&name);
        if update {
            write(&name, &changed, &deleted);
        }
        let (after, listed) = written(&name);
        assert_eq!(
            changed.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>(),
            "{name}: the files after are out of date. Write them anew with \
             `{UPDATE_EXAMPLES}=1 cargo test -p application-orchestrator --test ai_examples`."
        );
        for (path, text) in &changed {
            assert!(
                after[path] == *text,
                "{name}: {path} is out of date. Write it anew with \
                 `{UPDATE_EXAMPLES}=1 cargo test -p application-orchestrator --test ai_examples`.\n\
                 Played:\n{text}"
            );
        }
        assert_eq!(deleted, listed, "{name}: deleted.txt is out of date");
    }
}

#[test]
fn every_command_has_an_example() {
    let names = example_names();
    assert_eq!(
        names, COMMANDS,
        "there is one example for each command of propose_change, and no other folder"
    );
    for name in names {
        let change: ProposedChange =
            serde_json::from_value(input(&name)["change"].clone()).expect("the input is readable");
        assert_eq!(
            command_name(&change),
            name,
            "the input of {name} is another command"
        );
        let object = input(&name);
        assert_eq!(
            object.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["change"],
            "{name}: the input holds exactly the arguments of propose_change"
        );
    }
}
