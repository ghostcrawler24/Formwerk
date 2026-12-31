//! AI Access (#225) at Seam A (ADR 0001): a 3D Object may carry `aiAccess` `"locked"`, which
//! is `free` without the field, and „AI Access ändern“ switches it for a list of 3D Objects,
//! never writing `free`. For a change of the AI, „Änderung anwenden“ and Prüfen ohne Anwenden
//! block every change whose Change Entries name a locked 3D Object before or after it, also
//! indirectly, with a message of its own and the locked 3D Objects listed; the user changes
//! them like any other. What the user allowed once lifts the lock, also that of a locked
//! Layer. The View Overrides of a locked 3D Object are locked with it (#596).

use project_kernel::{
    AiAccess, AiLock, ChangeOutcome, ChangeSource, ChangeStatus, CornerMove, LockedForAi, NewWall,
    ParameterSetting, ProjectChange, ValidationSeverity, ViewOverrideReset, ViewOverrideSetting,
    WallEnd, WallEndRef, apply_change, apply_change_from, check_change, derive_opening_parameters,
    derive_stair_parameters, derive_wall_parameters, load_project, objects_locked_for_ai,
    validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WINDOW_001: &str = "objects/wall-001/window-001.json";
const DOOR_001: &str = "objects/wall-001/door-001.json";

const WINDOW: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json");
const DOOR: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json");

/// `record` with `"aiAccess": "locked"` after its `layerRef`.
fn locked(record: &str) -> String {
    record.replace(
        r#""layerRef": "layer-001","#,
        "\"layerRef\": \"layer-001\",\n  \"aiAccess\": \"locked\",",
    )
}

/// wall-001 from (0, 0) to (4, 0) with window-001 (1.5 to 2.5 m along it) and door-001
/// (0.25 to 1.15 m), all free.
fn wall_with_openings() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(WINDOW_001, WINDOW);
    fixture.write(DOOR_001, DOOR);
    fixture
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn ai() -> ChangeSource {
    ChangeSource::Ai {
        allowed_once: Vec::new(),
    }
}

fn ai_allowing(allowed: &[&str]) -> ChangeSource {
    ChangeSource::Ai {
        allowed_once: ids(allowed),
    }
}

fn change_ai_access(entity_ids: &[&str], access: AiAccess) -> ProjectChange {
    ProjectChange::ChangeAiAccess {
        entity_ids: ids(entity_ids),
        access,
    }
}

fn accept(fixture: &ProjectFixture, change: &ProjectChange, source: &ChangeSource) {
    let outcome = apply_change_from(fixture.path(), change, source).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

/// The errors that blocked `outcome`, which changed no file.
fn blocked(outcome: &ChangeOutcome) -> Vec<String> {
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn locked_for_ai(entity_id: &str, lock: AiLock) -> LockedForAi {
    LockedForAi::new(entity_id, lock)
}

fn move_wall_001() -> ProjectChange {
    ProjectChange::MoveObjects {
        entity_ids: ids(&["wall-001"]),
        offset: [1.0, 0.0],
    }
}

/// wall-001 drawn with pen 7 in the View of its Storey, or with `None` as everywhere again.
fn pen_of_wall_001(pen: Option<f64>) -> ProjectChange {
    let entity_ids = ids(&["wall-001"]);
    let view_id = "view-001".to_string();
    match pen {
        Some(pen) => ProjectChange::SetViewOverride(ViewOverrideSetting {
            view_id,
            entity_ids,
            settings: vec![ParameterSetting::number("pen", pen)],
        }),
        None => ProjectChange::ResetViewOverrides(ViewOverrideReset {
            view_id,
            ids: entity_ids,
        }),
    }
}

/// The View of the Storey, which `fixture` lacks.
fn write_view(fixture: &ProjectFixture) {
    fixture.write(
        "views/view-001/view.json",
        r#"{"id":"view-001","recordSchemaVersion":1,"type":"view","viewType":"floorPlan","name":"EG","storeyRef":"storey-ground"}"#,
    );
}

// --- The field ---------------------------------------------------------------------------

#[test]
fn ai_access_is_written_after_the_layer_and_free_never_stands_in_the_file() {
    let fixture = ProjectFixture::empty_project();
    accept(
        &fixture,
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
        &ChangeSource::User,
    );
    let free = read(&fixture, WALL_001);

    accept(
        &fixture,
        &change_ai_access(&["wall-001"], AiAccess::Locked),
        &ChangeSource::User,
    );

    assert_eq!(read(&fixture, WALL_001), locked(&free));
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(objects_locked_for_ai(&snapshot).contains("wall-001"));

    accept(
        &fixture,
        &change_ai_access(&["wall-001"], AiAccess::Free),
        &ChangeSource::User,
    );

    assert_eq!(read(&fixture, WALL_001), free);
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(objects_locked_for_ai(&snapshot).is_empty());
}

#[test]
fn ai_access_must_be_free_or_locked_and_free_by_hand_is_free() {
    let fixture = ProjectFixture::new();
    let wall = read(&fixture, WALL_001);
    let errors = |fixture: &ProjectFixture| {
        validate_project(&load_project(fixture.path()).unwrap())
            .diagnostics_of(ValidationSeverity::Error)
            .map(|diagnostic| diagnostic.message().to_string())
            .collect::<Vec<_>>()
    };

    fixture.write(WALL_001, locked(&wall).replace("locked", "free"));
    assert_eq!(errors(&fixture), Vec::<String>::new());
    assert!(objects_locked_for_ai(&load_project(fixture.path()).unwrap()).is_empty());

    fixture.write(WALL_001, locked(&wall).replace("locked", "gesperrt"));
    assert_eq!(
        errors(&fixture),
        ["3D Object wall-001 aiAccess must be free or locked"]
    );
}

#[test]
fn ai_access_of_several_components_is_one_change_that_rueckgaengig_takes_back() {
    let fixture = wall_with_openings();
    let before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &change_ai_access(&["wall-001", "window-001"], AiAccess::Locked),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(read(&fixture, WINDOW_001), locked(WINDOW));
    assert_eq!(read(&fixture, DOOR_001), DOOR);
    let undo = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(undo.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), before);
}

#[test]
fn ai_access_of_no_component_or_of_an_unknown_id_is_an_invalid_change() {
    let fixture = ProjectFixture::new();

    for change in [
        change_ai_access(&[], AiAccess::Locked),
        change_ai_access(&["wall-009"], AiAccess::Locked),
    ] {
        assert!(apply_change(fixture.path(), &change).is_err(), "{change:?}");
    }
}

// --- The check for the AI ----------------------------------------------------------------

#[test]
fn the_ai_neither_moves_changes_nor_deletes_a_locked_wall_and_the_user_does() {
    let changes = [
        move_wall_001(),
        ProjectChange::ChangeObjectParameters {
            entity_ids: ids(&["wall-001"]),
            settings: vec![ParameterSetting::number("height", 3.0)],
        },
        ProjectChange::DeleteObjects(ids(&["wall-001"])),
    ];
    for change in &changes {
        let fixture = ProjectFixture::new();
        fixture.write(WALL_001, locked(&read(&fixture, WALL_001)));
        let files = fixture.files();

        let outcome = apply_change_from(fixture.path(), change, &ai()).unwrap();

        assert_eq!(
            blocked(&outcome),
            ["Die Wand wall-001 ist für die KI gesperrt"],
            "{change:?}"
        );
        assert_eq!(
            outcome.locked_for_ai(),
            [locked_for_ai("wall-001", AiLock::AiAccess)]
        );
        assert_eq!(fixture.files(), files);

        accept(&fixture, change, &ChangeSource::User);
    }
}

#[test]
fn deleting_a_free_wall_is_blocked_for_the_ai_by_every_locked_opening_in_it() {
    let fixture = wall_with_openings();
    fixture.write(WINDOW_001, locked(WINDOW));
    fixture.write(DOOR_001, locked(DOOR));
    let delete = ProjectChange::DeleteObjects(ids(&["wall-001"]));

    let check = check_change(&load_project(fixture.path()).unwrap(), &delete, &ai()).unwrap();

    assert_eq!(
        blocked(check.outcome()),
        [
            "Die Tür door-001 ist für die KI gesperrt",
            "Das Fenster window-001 ist für die KI gesperrt",
        ]
    );
    assert_eq!(
        check.outcome().locked_for_ai(),
        [
            locked_for_ai("door-001", AiLock::AiAccess),
            locked_for_ai("window-001", AiLock::AiAccess),
        ]
    );
    assert!(check.after().is_none());
}

#[test]
fn the_ai_shortens_a_free_wall_and_the_locked_window_in_it_stays_unchanged() {
    let fixture = wall_with_openings();
    fixture.write(WINDOW_001, locked(WINDOW));
    // The end of wall-001 goes from 4 to 3 m; the window (1.5 to 2.5 m) still fits.
    let shorten = ProjectChange::MoveCorner(CornerMove {
        corner: WallEndRef {
            wall_id: "wall-001".to_string(),
            end: WallEnd::End,
        },
        target: [3.0, 0.0],
        connections: Vec::new(),
        bodies: Vec::new(),
        staying: Vec::new(),
    });

    accept(&fixture, &shorten, &ai());

    assert_eq!(read(&fixture, WINDOW_001), locked(WINDOW));
}

#[test]
fn allowed_once_lifts_the_lock_for_exactly_these_components() {
    let fixture = wall_with_openings();
    fixture.write(WINDOW_001, locked(WINDOW));
    fixture.write(DOOR_001, locked(DOOR));
    let delete = ProjectChange::DeleteObjects(ids(&["wall-001"]));
    let snapshot = load_project(fixture.path()).unwrap();

    let only_window = check_change(&snapshot, &delete, &ai_allowing(&["window-001"])).unwrap();

    assert_eq!(
        only_window.outcome().locked_for_ai(),
        [locked_for_ai("door-001", AiLock::AiAccess)]
    );
    accept(&fixture, &delete, &ai_allowing(&["window-001", "door-001"]));
}

#[test]
fn for_the_ai_a_locked_layer_is_a_lock_of_its_own_that_allowed_once_lifts_too() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "locked": true }
  ]
}
"#,
    );

    let outcome = apply_change_from(fixture.path(), &move_wall_001(), &ai()).unwrap();

    assert_eq!(
        blocked(&outcome),
        ["Die Wand wall-001 liegt auf dem gesperrten Layer „Wand“"]
    );
    assert_eq!(
        outcome.locked_for_ai(),
        [locked_for_ai("wall-001", AiLock::Layer)]
    );
    // The user stays blocked by the locked Layer, and has nothing to allow.
    let user = apply_change(fixture.path(), &move_wall_001()).unwrap();
    assert_eq!(user.status(), ChangeStatus::Blocked);
    assert!(user.locked_for_ai().is_empty());
    accept(&fixture, &move_wall_001(), &ai_allowing(&["wall-001"]));
}

/// #596: the record of the override is another one than that of the component, and names it.
#[test]
fn the_ai_neither_sets_nor_changes_nor_removes_a_view_override_of_a_locked_component() {
    let fixture = wall_with_openings();
    write_view(&fixture);
    let wall = read(&fixture, WALL_001);
    fixture.write(WALL_001, locked(&wall));
    let message = ["Die Wand wall-001 ist für die KI gesperrt"];
    let lock = [locked_for_ai("wall-001", AiLock::AiAccess)];

    let created = apply_change_from(fixture.path(), &pen_of_wall_001(Some(7.0)), &ai()).unwrap();
    assert_eq!(blocked(&created), message);
    assert_eq!(created.locked_for_ai(), lock);

    // For the user nothing is locked, nor for the AI what the user allowed once.
    accept(&fixture, &pen_of_wall_001(Some(7.0)), &ChangeSource::User);
    for change in [pen_of_wall_001(Some(3.0)), pen_of_wall_001(None)] {
        let outcome = apply_change_from(fixture.path(), &change, &ai()).unwrap();
        assert_eq!(blocked(&outcome), message, "{change:?}");
        assert_eq!(outcome.locked_for_ai(), lock, "{change:?}");
    }
    // Deleted with its override, the wall is named once.
    let delete = ProjectChange::DeleteObjects(ids(&["wall-001"]));
    let deleted = apply_change_from(fixture.path(), &delete, &ai()).unwrap();
    assert_eq!(deleted.locked_for_ai(), lock);
    accept(
        &fixture,
        &pen_of_wall_001(None),
        &ai_allowing(&["wall-001"]),
    );

    // A free component on a locked Layer.
    fixture.write(WALL_001, wall);
    fixture.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "locked": true }
  ]
}
"#,
    );
    let on_layer = apply_change_from(fixture.path(), &pen_of_wall_001(Some(7.0)), &ai()).unwrap();
    assert_eq!(
        blocked(&on_layer),
        ["Die Wand wall-001 liegt auf dem gesperrten Layer „Wand“"]
    );
    assert_eq!(
        on_layer.locked_for_ai(),
        [locked_for_ai("wall-001", AiLock::Layer)]
    );
}

#[test]
fn the_user_switches_ai_access_also_on_a_locked_layer() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "locked": true }
  ]
}
"#,
    );

    accept(
        &fixture,
        &change_ai_access(&["wall-001"], AiAccess::Locked),
        &ChangeSource::User,
    );
}

/// The cache keys of the wall and of its window and door.
fn cache_keys(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    let walls = derive_wall_parameters(&snapshot);
    let openings = derive_opening_parameters(&snapshot);
    walls
        .iter()
        .map(|wall| wall.metadata())
        .chain(openings.iter().map(|opening| opening.metadata()))
        .map(|metadata| metadata.cache_key().to_string())
        .collect()
}

/// #618: AI Access shapes no component, so its cache key stays and nothing is built anew.
#[test]
fn ai_access_leaves_the_cache_keys_of_a_component_its_host_and_its_openings_as_they_are() {
    let fixture = wall_with_openings();
    let all = ["wall-001", "window-001", "door-001"];
    let lock = change_ai_access(&all, AiAccess::Locked);
    let free = change_ai_access(&all, AiAccess::Free);
    // The records as the kernel writes them; the ones of the fixture have another format, and a
    // new format alone gives a new key (ADR 0004).
    accept(&fixture, &lock, &ChangeSource::User);
    let locked = cache_keys(&fixture);
    assert_eq!(locked.len(), 3);

    accept(&fixture, &free, &ChangeSource::User);
    assert_eq!(cache_keys(&fixture), locked, "all free");

    let window = change_ai_access(&["window-001"], AiAccess::Locked);
    accept(&fixture, &window, &ChangeSource::User);
    assert_eq!(cache_keys(&fixture), locked, "the window locked");
}

/// #603: so it is with a stair.
#[test]
fn ai_access_leaves_the_cache_key_of_a_stair_as_it_is() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/valid-stair/storeys.json"),
    );
    fixture.write(
        "objects/stair-001/object.json",
        include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json"),
    );
    let key_after = |access: AiAccess| {
        let change = change_ai_access(&["stair-001"], access);
        accept(&fixture, &change, &ChangeSource::User);
        let stairs = derive_stair_parameters(&load_project(fixture.path()).unwrap());
        assert_eq!(stairs.len(), 1);
        stairs[0].metadata().cache_key().to_string()
    };

    let locked = key_after(AiAccess::Locked);

    assert_eq!(key_after(AiAccess::Free), locked);
}
