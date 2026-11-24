//! The ID-Schema of the current state (ADR 0019, #454): on *Main* the kernel counts IDs over
//! `id-counters.json` as before; in a branch with a Branch Code it gives out Branch IDs
//! `<prefix>~<code>-<random>` from a random source the caller passes in, a fixed sequence
//! here. The expected random parts are those of mulberry32 with seed 1, the reference
//! generator the mock (`app/src/backend/mock/Ids.ts`) follows as well.

use project_kernel::{
    ChangeSource, ChangeStatus, IdForm, IdRandom, IdScheme, NewWall, ProjectChange,
    apply_change_with_scheme,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `objects/wall-001/object.json` of the minimal valid project.
const WALL_001: &str =
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

/// "Wand anlegen" of a 4 m wall on the ground storey, with the start values of the wall tool.
fn create_wall() -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 3.0],
        end: [4.0, 3.0],
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    })
}

/// *Branch mit Code DV* with the fixed sequence of seed 1.
fn branch_dv() -> IdScheme {
    IdScheme::branch("DV", IdRandom::seeded(1)).expect("DV should be a valid Branch Code")
}

#[test]
fn in_a_branch_a_new_wall_gets_a_branch_id_and_id_counters_stays_untouched() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change_with_scheme(
        fixture.path(),
        &create_wall(),
        &ChangeSource::User,
        &branch_dv(),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall~DV-m23ynw"]);
    assert!(
        fixture
            .path()
            .join("objects/wall~DV-m23ynw/object.json")
            .is_file()
    );
    assert!(!fixture.path().join("id-counters.json").exists());
}

#[test]
fn the_random_part_is_drawn_again_when_a_project_entity_has_the_id_already() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall~DV-m23ynw/object.json",
        WALL_001.replace("wall-001", "wall~DV-m23ynw"),
    );

    let outcome = apply_change_with_scheme(
        fixture.path(),
        &create_wall(),
        &ChangeSource::User,
        &branch_dv(),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall~DV-02smkj"]);
}

#[test]
fn the_random_part_is_drawn_again_when_a_branch_id_field_in_the_state_has_the_id() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/object.json",
        WALL_001.replace(
            r#""id": "wall-001","#,
            r#""id": "wall-001",
  "branchId": "wall~DV-m23ynw","#,
        ),
    );

    let outcome = apply_change_with_scheme(
        fixture.path(),
        &create_wall(),
        &ChangeSource::User,
        &branch_dv(),
    )
    .unwrap();

    assert_eq!(outcome.new_entity_ids(), ["wall~DV-02smkj"]);
}

#[test]
fn the_fixed_sequence_goes_on_from_one_change_to_the_next() {
    let fixture = ProjectFixture::new();
    let scheme = branch_dv();

    let first =
        apply_change_with_scheme(fixture.path(), &create_wall(), &ChangeSource::User, &scheme)
            .unwrap();
    let second =
        apply_change_with_scheme(fixture.path(), &create_wall(), &ChangeSource::User, &scheme)
            .unwrap();

    assert_eq!(first.new_entity_ids(), ["wall~DV-m23ynw"]);
    assert_eq!(second.new_entity_ids(), ["wall~DV-02smkj"]);
}

#[test]
fn on_main_a_new_wall_gets_the_next_main_id_as_before() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change_with_scheme(
        fixture.path(),
        &create_wall(),
        &ChangeSource::User,
        &IdScheme::Main,
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-002"]);
    assert!(fixture.path().join("id-counters.json").is_file());
}

#[test]
fn a_main_id_and_a_branch_id_are_told_apart_by_their_form() {
    assert_eq!(
        IdForm::of("wall-015"),
        Some(IdForm::Main {
            prefix: "wall",
            number: 15
        })
    );
    assert_eq!(
        IdForm::of("wall~DV-7f3k9q"),
        Some(IdForm::Branch {
            prefix: "wall",
            code: "DV",
            random: "7f3k9q"
        })
    );
    assert_eq!(
        IdForm::of("wall~DV-7f3k9q").map(|form| form.prefix()),
        Some("wall")
    );
}

#[test]
fn ids_of_neither_form_are_recognised() {
    for id in [
        "wall~dv-7f3k9q",
        "wall~DV-7f3k",
        "wall~-7f3k9q",
        "wall~DV-7f3k9i",
        "wall~1V-7f3k9q",
        "wall~DVXYZ-7f3k9q",
        "~DV-7f3k9q",
        "wall~DV~X-7f3k9q",
        "storey-ground",
        "wall-",
    ] {
        assert_eq!(IdForm::of(id), None, "{id}");
    }
    assert!(IdScheme::branch("dv", IdRandom::seeded(1)).is_none());
    assert!(IdScheme::branch("D2V4", IdRandom::seeded(1)).is_some());
}
