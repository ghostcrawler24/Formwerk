//! Beispiele je Befehl als Golden Tests (#287) at Seam B (ADR 0001): zu jedem Befehl von
//! `propose_change` liegt unter `fixtures/ai-examples/<befehl>/` ein geprüftes Beispiel, das
//! `describe_type` zeigt; ein weiteres desselben Befehls liegt daneben in `<befehl>-<was>/`
//! (#480):
//!
//! - `before.txt`: das Projekt als Stand vorher, ein Ordner unter `fixtures/` (meist
//!   `ai-tasks/project`; ein Ordner `before/` im Beispiel ersetzt die Datei);
//! - `lacks.txt`: Dateien, eine je Zeile, die dem Stand vorher fehlen, obwohl Formwerk sie beim
//!   Öffnen anlegt, z. B. eine Grundriss-View; fehlt, wenn keine fehlt;
//! - `input.json`: die Eingabe von `propose_change`, genau so, wie die KI sie schickt;
//! - `after/`: die geänderten und neuen Dateien nachher, mit ihren Pfaden im Projekt;
//! - `previous/`: die geänderten und gelöschten Dateien, wie sie vorher waren (Story 41: die KI
//!   sieht den Stand vorher, nicht nur den Ordner, aus dem er kommt); fehlt, wenn der Befehl
//!   nur Dateien anlegt;
//! - `deleted.txt`: die gelöschten Dateien, eine je Zeile; fehlt, wenn keine gelöscht wird.
//!
//! Der Test spielt die Eingabe über den Orchestrator (ScriptedProvider, Full Access) auf einer
//! Kopie des Projekts und vergleicht die Dateien davor und danach mit `previous/`, `after/` und
//! `deleted.txt`. Das Provenance Log und das Repository zählen nicht. `describe_type` zeigt
//! jedes Beispiel so, wie sein Ordner es hält. Neu schreiben (im Wurzelordner des Repos) und
//! einchecken:
//!
//! `FORMWERK_UPDATE_AI_EXAMPLES=1 cargo test -p application-orchestrator --test ai_examples`

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ai_provider::{AiMessage, ScriptedProvider};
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
        ProposedChange::CreateWindow(_) => "createWindow",
        ProposedChange::CreateSlab(_) => "createSlab",
        ProposedChange::CreateSlabFromWalls(_) => "createSlabFromWalls",
        ProposedChange::CreateSlabCutout(_) => "createSlabCutout",
        ProposedChange::EditSlabOutline(_) => "editSlabOutline",
        ProposedChange::EditSlabSlope(_) => "editSlabSlope",
        ProposedChange::CreateDoor(_) => "createDoor",
        ProposedChange::MoveOpenings { .. } => "moveOpenings",
        ProposedChange::MultiplyOpening(_) => "multiplyOpening",
        ProposedChange::RehostOpening(_) => "rehostOpening",
        ProposedChange::FitOpenings { .. } => "fitOpenings",
        ProposedChange::FlipOpenings(_) => "flipOpenings",
        ProposedChange::ResetToType(_) => "resetToType",
        ProposedChange::TakeIntoType(_) => "takeIntoType",
        ProposedChange::SaveAsType(_) => "saveAsType",
        ProposedChange::ChangeOpeningTypes { .. } => "changeOpeningTypes",
        ProposedChange::MoveIntoBlock(_) => "moveIntoBlock",
        ProposedChange::CreateSavedView(_) => "createSavedView",
        ProposedChange::ChangeSavedView(_) => "changeSavedView",
        ProposedChange::CreateFloorPlanView { .. } => "createFloorPlanView",
        ProposedChange::SetViewOverride(_) => "setViewOverride",
        ProposedChange::ResetViewOverrides(_) => "resetViewOverrides",
        ProposedChange::CreateStair(_) => "createStair",
        ProposedChange::EditWalkingLine(_) => "editWalkingLine",
        ProposedChange::PromotePart(_) => "promotePart",
        ProposedChange::DemotePart { .. } => "demotePart",
    }
}

/// The names of the commands, one per variant of [`ProposedChange`], sorted; each must have the
/// folder of its example, and every folder must be of one (see
/// [`every_command_has_an_example`]).
const COMMANDS: &[&str] = &[
    "adjustWalls",
    "changeObjectParameters",
    "changeOpeningTypes",
    "changeSavedView",
    "changeStoreys",
    "createDoor",
    "createFloorPlanView",
    "createSavedView",
    "createSlab",
    "createSlabCutout",
    "createSlabFromWalls",
    "createStair",
    "createWall",
    "createWalls",
    "createWindow",
    "curveWall",
    "deleteObjects",
    "demotePart",
    "editSlabOutline",
    "editSlabSlope",
    "editWalkingLine",
    "fitOpenings",
    "flipOpenings",
    "joinCorners",
    "moveCorner",
    "moveIntoBlock",
    "moveObjects",
    "moveOpenings",
    "moveToStoreys",
    "multiplyOpening",
    "offsetWall",
    "promotePart",
    "rehostOpening",
    "resetToType",
    "resetViewOverrides",
    "saveAsType",
    "setViewOverride",
    "splitObjects",
    "splitWall",
    "switchReferenceSides",
    "takeIntoType",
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

/// The command of the example `name`: the name of its folder up to a `-`.
fn command_of(name: &str) -> &str {
    name.split_once('-').map_or(name, |(command, _)| command)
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

/// The files the Stand vorher of the example `name` lacks although opening makes them.
fn lacking_files(name: &str) -> Vec<String> {
    fs::read_to_string(examples_folder().join(name).join("lacks.txt"))
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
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

/// What an example does to the project, each sorted by path.
#[derive(Debug, PartialEq)]
struct Played {
    /// The files that are new or changed, with their text after.
    changed: BTreeMap<String, String>,
    /// The files that are changed or deleted, with their text before.
    previous: BTreeMap<String, String>,
    /// The paths of the deleted files.
    deleted: Vec<String>,
}

/// What the example `name` does to the project. Fails if the AI does not get its input
/// applied.
fn play(name: &str) -> Played {
    let script = json!([
        { "toolCalls": [{ "name": "propose_change", "arguments": input(name) }] },
        { "text": "Fertig." }
    ]);
    let user_data = UserDataFolder::new();
    let project = support::fixture_project(&before_fixture(name));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let lacking = lacking_files(name);
    if !lacking.is_empty() {
        // Committed with them, opening does not make them again.
        support::set_test_author(project.path());
        orchestrator.model_commit("Ausgangsstand", "").unwrap();
        for path in &lacking {
            fs::remove_file(project.path().join(path)).unwrap();
        }
        orchestrator.open_project(project.path()).unwrap();
    }
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        std::sync::Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap()),
    );
    let before = project_files(project.path());
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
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
    let changed: BTreeMap<String, String> = after
        .iter()
        .filter(|(path, text)| before.get(*path) != Some(*text))
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect();
    let deleted: Vec<String> = before
        .keys()
        .filter(|path| !after.contains_key(*path))
        .cloned()
        .collect();
    let previous = before
        .into_iter()
        .filter(|(path, _)| changed.contains_key(path) || deleted.contains(path))
        .collect();
    Played {
        changed,
        previous,
        deleted,
    }
}

/// The files below `subfolder` of the example `name` with their text; none without the
/// subfolder.
fn files_in(name: &str, subfolder: &str) -> BTreeMap<String, String> {
    let folder = examples_folder().join(name).join(subfolder);
    if !folder.is_dir() {
        return BTreeMap::new();
    }
    folder_contents(&folder)
        .into_iter()
        .map(|(path, bytes)| {
            let text = String::from_utf8(bytes).expect("the files are text");
            (path, text.replace("\r\n", "\n"))
        })
        .collect()
}

/// What the folder of the example `name` holds: `after/`, `previous/` and `deleted.txt`.
fn written(name: &str) -> Played {
    let deleted = fs::read_to_string(examples_folder().join(name).join("deleted.txt"))
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default();
    Played {
        changed: files_in(name, "after"),
        previous: files_in(name, "previous"),
        deleted,
    }
}

/// Writes `files` as `subfolder` of the example `name` anew; without files it goes.
fn write_files(name: &str, subfolder: &str, files: &BTreeMap<String, String>) {
    let folder = examples_folder().join(name).join(subfolder);
    let _ = fs::remove_dir_all(&folder);
    for (path, text) in files {
        let target = folder.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, text).unwrap();
    }
}

/// Writes `after/`, `previous/` and `deleted.txt` of the example `name` anew.
fn write(name: &str, played: &Played) {
    write_files(name, "after", &played.changed);
    write_files(name, "previous", &played.previous);
    let list = examples_folder().join(name).join("deleted.txt");
    let _ = fs::remove_file(&list);
    if !played.deleted.is_empty() {
        fs::write(list, played.deleted.join("\n") + "\n").unwrap();
    }
}

#[test]
fn every_example_gives_the_files_after() {
    let update = std::env::var_os(UPDATE_EXAMPLES).is_some();
    for name in example_names() {
        let played = play(&name);
        if update {
            write(&name, &played);
        }
        let held = written(&name);
        for (part, played, held) in [
            ("after", &played.changed, &held.changed),
            ("previous", &played.previous, &held.previous),
        ] {
            assert_eq!(
                played.keys().collect::<Vec<_>>(),
                held.keys().collect::<Vec<_>>(),
                "{name}: the files of {part}/ are out of date. Write them anew with \
                 `{UPDATE_EXAMPLES}=1 cargo test -p application-orchestrator --test ai_examples`."
            );
            for (path, text) in played {
                assert!(
                    held[path] == *text,
                    "{name}: {part}/{path} is out of date. Write it anew with \
                     `{UPDATE_EXAMPLES}=1 cargo test -p application-orchestrator --test \
                     ai_examples`.\nPlayed:\n{text}"
                );
            }
        }
        assert_eq!(
            played.deleted, held.deleted,
            "{name}: deleted.txt is out of date"
        );
    }
}

#[test]
fn every_command_has_an_example() {
    let names = example_names();
    let mut commands = COMMANDS.to_vec();
    commands.sort_unstable();
    let first: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| !name.contains('-'))
        .collect();
    assert_eq!(
        first, commands,
        "there is an example for each command of propose_change, and no other folder"
    );
    for name in names {
        let change: ProposedChange =
            serde_json::from_value(input(&name)["change"].clone()).expect("the input is readable");
        assert_eq!(
            command_name(&change),
            command_of(&name),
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

/// What `describe_type` gives for each command of [`COMMANDS`], asked in one round.
fn descriptions() -> Vec<String> {
    let calls: Vec<Value> = COMMANDS
        .iter()
        .map(|name| json!({ "name": "describe_type", "arguments": { "name": name } }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }]);
    let provider = std::sync::Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap());
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Wie gehen die Befehle?".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| {
                assert!(!result.is_error, "{}", result.content);
                result.content.clone()
            })
            .collect(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// `path` with its text as `describe_type` shows a file of an example.
fn shown_file(path: &str, text: &str) -> String {
    format!("`{path}`\n\n```json\n{}\n```", text.trim_end())
}

#[test]
fn describe_type_shows_each_example_as_its_folder_holds_it() {
    let names = example_names();
    let descriptions = descriptions();

    for (command, description) in COMMANDS.iter().zip(&descriptions) {
        // The examples of the command, its own folder first.
        let folders: Vec<&String> = names
            .iter()
            .filter(|name| command_of(name) == *command)
            .collect();
        let shown: Vec<&str> = description.split("## Beispiel").skip(1).collect();
        assert_eq!(
            shown.len(),
            folders.len(),
            "{command}: EXAMPLES should have {folders:?}:\n{description}"
        );
        for (name, example) in folders.into_iter().zip(shown) {
            assert_shows(name, example);
        }
    }
}

/// Asserts that `example`, as `describe_type` shows it, holds what the folder of the example
/// `name` holds.
fn assert_shows(name: &str, example: &str) {
    let input = fs::read_to_string(examples_folder().join(name).join("input.json"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(example.contains(input.trim_end()), "{name}:\n{example}");
    let held = written(name);
    // A command that only deletes, e.g. resetViewOverrides, has no files after it.
    let (before, after) = ["Dateien nachher", "Gelöschte Dateien"]
        .into_iter()
        .find_map(|heading| example.split_once(heading))
        .unwrap_or((example, ""));
    for (path, text) in &held.previous {
        assert!(
            before.contains(&shown_file(path, text)),
            "{name}: previous/{path} is missing in EXAMPLES:\n{example}"
        );
    }
    assert_eq!(
        before
            .lines()
            .filter(|line| line.starts_with('`') && !line.starts_with("```"))
            .count(),
        held.previous.len(),
        "{name}: a file before that previous/ lacks:\n{example}"
    );
    for (path, text) in &held.changed {
        assert!(
            after.contains(&shown_file(path, text)),
            "{name}: after/{path} is missing in EXAMPLES:\n{example}"
        );
    }
    for path in &held.deleted {
        assert!(
            after.contains(&format!("- `{path}`")),
            "{name}: the deleted {path} is missing in EXAMPLES:\n{example}"
        );
    }
}
