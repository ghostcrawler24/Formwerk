//! Showing the current ID for an old one (#461, ADR 0019), at Seam A (ADR 0001): a record with
//! `branchId` is shown under its Main ID, and a Branch ID that the merge logs of `main` give a
//! Main ID has one although its own records are not updated yet. The criterion `id` finds an
//! object by either form of its ID.

use project_kernel::{
    Criterion, IdAlias, ProjectSnapshot, id_aliases, load_project, read_merge_logs,
    select_by_criteria,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `objects/wall-001/object.json` of the minimal valid project.
const WALL_001: &str =
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

/// The provenance file of a merge into `main` that gave `wall~DV-7f3k9q` the Main ID `wall-015`.
const MERGE_INTO_MAIN: &str = r#"{
  "time": "2026-11-23T10:00:00Z",
  "target": "main",
  "source": "dachvariante",
  "baseCommit": "bbbbbbb",
  "targetCommit": "ttttttt",
  "sourceCommit": "sssssss",
  "mainIds": [{ "branchId": "wall~DV-7f3k9q", "mainId": "wall-015" }],
  "answers": { "step1": [], "step2": [], "fixes": [] }
}
"#;

/// The minimal project whose wall `wall-001` has the Branch ID `wall~DV-7f3k9q` as `branchId`.
fn switched_project() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/object.json",
        WALL_001.replace(
            r#""id": "wall-001","#,
            r#""id": "wall-001",
  "branchId": "wall~DV-7f3k9q","#,
        ),
    );
    fixture
}

/// The minimal project whose wall has the Branch ID `wall~DV-7f3k9q` as its ID: a branch not
/// updated since `main` gave it a Main ID.
fn branch_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall~DV-7f3k9q/object.json",
        WALL_001.replace("wall-001", "wall~DV-7f3k9q"),
    );
    fixture
}

fn criterion(field: &str, operator: &str, value: Value) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

fn selected(snapshot: &ProjectSnapshot, criteria: &[Criterion]) -> Vec<String> {
    select_by_criteria(snapshot, criteria, None).expect("the criteria should be valid")
}

#[test]
fn a_record_with_a_branch_id_field_is_an_alias_of_its_main_id() {
    let fixture = switched_project();
    let snapshot = load_project(fixture.path()).unwrap();

    let aliases = id_aliases(&snapshot, &[]);

    assert_eq!(aliases.len(), 1);
    assert_eq!(
        (
            aliases[0].earlier(),
            aliases[0].current(),
            aliases[0].pending(),
            aliases[0].record_id()
        ),
        ("wall~DV-7f3k9q", "wall-001", false, "wall-001")
    );
    assert!(IdAlias::find(&aliases, "wall-001").is_some());
    assert!(IdAlias::find(&aliases, "wall~DV-7f3k9q").is_some());
    assert!(IdAlias::find(&aliases, "wall-002").is_none());
}

#[test]
fn a_branch_id_the_merge_logs_of_main_know_is_an_alias_still_pending() {
    let main = switched_project();
    main.write(
        "provenance/merge/2026-11-23T10-00-00Z-k3f9.json",
        MERGE_INTO_MAIN,
    );
    let main_logs = read_merge_logs(&load_project(main.path()).unwrap());
    let fixture = branch_project();
    let snapshot = load_project(fixture.path()).unwrap();

    assert!(id_aliases(&snapshot, &[]).is_empty(), "main is not known");
    let aliases = id_aliases(&snapshot, &main_logs);

    assert_eq!(aliases.len(), 1);
    assert_eq!(
        (
            aliases[0].earlier(),
            aliases[0].current(),
            aliases[0].pending(),
            aliases[0].record_id()
        ),
        ("wall~DV-7f3k9q", "wall-015", true, "wall~DV-7f3k9q")
    );
}

#[test]
fn the_criterion_id_finds_an_object_by_its_id_and_by_its_branch_id() {
    let fixture = switched_project();
    let snapshot = load_project(fixture.path()).unwrap();

    for id in ["wall-001", "wall~DV-7f3k9q"] {
        assert_eq!(
            selected(&snapshot, &[criterion("id", "is", json!(id))]),
            ["wall-001"],
            "{id}"
        );
    }
    assert_eq!(
        selected(
            &snapshot,
            &[criterion("id", "isNot", json!("wall~DV-7f3k9q"))]
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        selected(&snapshot, &[criterion("id", "contains", json!("DV-7F"))]),
        ["wall-001"],
        "contains ignores case and looks at both forms"
    );
    assert_eq!(
        selected(&snapshot, &[criterion("id", "is", json!("wall-002"))]),
        Vec::<String>::new()
    );
}
