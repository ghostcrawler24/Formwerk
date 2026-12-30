//! Merge, Pull und „Aus Branch übernehmen“ mit geförderten Details (#645, ADR 0022) at Seam A
//! (ADR 0001): whether one side, both or none has the frame of a window as a `part`, its values
//! are compared at that one place, so no value is lost and none stands twice.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use project_kernel::{
    ChangeSource, ChangeStatus, IdRandom, IdScheme, MergeAnswer, MergeError, MergeFix, MergeInfo,
    MergeItem, MergeItemKind, MergeItemStatus, MergeSession, MergeSide, MoveIntoBlock,
    ParameterSetting, ParameterValue, PartPromotion, ProjectChange, ProjectSnapshot, TakeOver,
    ValidationSeverity, apply_change_with_scheme, current_id, load_project, object_parameters,
    read_merge_logs, validate_project, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW: &str = "objects/wall-001/window-001.json";
const PART: &str = "objects/wall-001/part-001.json";
const LOOSE: &str = "freeform-001";

/// One branch: its project folder and how it gives out IDs.
struct Branch {
    folder: ProjectFixture,
    scheme: IdScheme,
}

/// A change of a branch.
type Edit = fn(&Branch);

impl Branch {
    /// `wall-001` with `window-001`, which has `window` as further parameters, and the Freiform
    /// `freeform-001` as a Block, after `edits`; on `main`, or in the branch with `code`.
    fn new(window: &Value, code: Option<&str>, edits: &[Edit]) -> Self {
        let folder = ProjectFixture::empty_project();
        folder.write(
            "objects/wall-001/object.json",
            include_str!(
                "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"
            ),
        );
        let mut record: Value = serde_json::from_str(include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ))
        .unwrap();
        for (key, value) in window.as_object().unwrap() {
            record["parameters"][key] = value.clone();
        }
        folder.write(WINDOW, record.to_string());
        let branch = Self::of(folder, code);
        branch.add_freeform(LOOSE);
        for edit in edits {
            edit(&branch);
        }
        assert_eq!(errors(&branch.state()), Vec::<String>::new());
        branch
    }

    /// This branch after `edits`, with IDs of `main` or of the branch with `code`.
    fn after(&self, code: Option<&str>, edits: &[Edit]) -> Self {
        let folder = ProjectFixture::empty_project();
        for (path, text) in self.folder.files() {
            folder.write(&path, text);
        }
        let branch = Self::of(folder, code);
        for edit in edits {
            edit(&branch);
        }
        branch
    }

    fn of(folder: ProjectFixture, code: Option<&str>) -> Self {
        Self {
            folder,
            scheme: code.map_or(IdScheme::Main, |code| {
                IdScheme::branch(code, IdRandom::seeded(code.bytes().map(u32::from).sum())).unwrap()
            }),
        }
    }

    /// A new Freiform `id` as a Block, in the folder without a change of the core: its tool
    /// creates none.
    fn add_freeform(&self, id: &str) {
        self.folder.write(
            &format!("objects/{id}/object.json"),
            json!({
                "id": id,
                "recordSchemaVersion": 1,
                "type": "freeform",
                "role": "block",
                "name": "Haken",
                "layerRef": "layer-001",
                "references": { "baseStorey": "storey-ground" },
                "placement": { "coordinateFrame": "project" },
                "parameters": { "size": [0.8, 0.2, 0.2] }
            })
            .to_string(),
        );
    }

    fn state(&self) -> ProjectSnapshot {
        load_project(self.folder.path()).unwrap()
    }

    fn apply(&self, change: &ProjectChange) -> Vec<String> {
        let outcome = apply_change_with_scheme(
            self.folder.path(),
            change,
            &ChangeSource::User,
            &self.scheme,
        )
        .unwrap_or_else(|error| panic!("{change:?}: {error}"));
        assert_eq!(
            outcome.status(),
            ChangeStatus::Accepted,
            "{:?}",
            outcome.report()
        );
        outcome.new_entity_ids().to_vec()
    }

    fn set(&self, key: &str, value: ParameterValue) {
        self.apply(&ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting {
                key: key.to_string(),
                value: Some(value),
            }],
        });
    }

    fn promote(&self, part: &str) -> String {
        self.apply(&ProjectChange::PromotePart(PartPromotion {
            entity_id: "window-001".to_string(),
            part: part.to_string(),
        }))
        .remove(0)
    }

    /// The ID of the `part` of the window for `detail`.
    fn part(&self, detail: &str) -> String {
        parts(&self.state(), detail).remove(0)
    }

    fn move_into(&self, id: &str, host: Option<&str>) {
        self.apply(&ProjectChange::MoveIntoBlock(MoveIntoBlock {
            entity_ids: vec![id.to_string()],
            host_ref: host.map(str::to_string),
        }));
    }

    fn json(&self, path: &str) -> Value {
        json_of(&self.state(), path)
    }
}

fn json_of(state: &ProjectSnapshot, path: &str) -> Value {
    state
        .record(path)
        .unwrap_or_else(|| panic!("{path} is missing"))
        .json()
        .unwrap()
        .clone()
}

/// The IDs of the `part` records with `detail`.
fn parts(state: &ProjectSnapshot, detail: &str) -> Vec<String> {
    state
        .objects()
        .iter()
        .filter(|object| object.object_type() == "part")
        .filter(|object| {
            state.record(object.record_path()).unwrap().json().unwrap()["parameters"]["part"]
                == detail
        })
        .map(|object| object.id().to_string())
        .collect()
}

fn host_of(state: &ProjectSnapshot, id: &str) -> Option<String> {
    state
        .objects()
        .iter()
        .find(|object| object.id() == id)
        .unwrap_or_else(|| panic!("{id} is gone"))
        .host_reference()
        .map(str::to_string)
}

fn errors(state: &ProjectSnapshot) -> Vec<String> {
    validate_project(state)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| error.message().to_string())
        .collect()
}

/// The value of the window, wherever it is stored.
fn number(state: &ProjectSnapshot, key: &str) -> f64 {
    let settings = object_parameters(state, "window-001").unwrap();
    let setting = settings.into_iter().find(|setting| setting.key == key);
    match setting.and_then(|setting| setting.value) {
        Some(ParameterValue::Number(number)) => number,
        other => panic!("{key} is {other:?}"),
    }
}

fn info(target: &str) -> MergeInfo {
    MergeInfo {
        target: target.to_string(),
        source: "quelle".to_string(),
        base_commit: "3".repeat(40),
        target_commit: "2".repeat(40),
        source_commit: "1".repeat(40),
    }
}

/// The merge of `incoming` into the branch `target`.
fn start(base: &Branch, target: &Branch, incoming: &Branch) -> MergeSession {
    MergeSession::start(
        base.state(),
        target.state(),
        incoming.state(),
        info("variante"),
    )
    .unwrap()
}

/// The state of `target` once `session` is finished and written there.
fn finished(session: &MergeSession, target: &Branch) -> ProjectSnapshot {
    let outcome = session
        .finish("2026-11-19T10:12:00Z", "k3f9")
        .unwrap_or_else(|error| panic!("{error}: {:?}", session.state().result()));
    write_merge_outcome(target.folder.path(), &outcome).unwrap();
    let state = target.state();
    assert_eq!(errors(&state), Vec::<String>::new());
    state
}

/// The merge without a question: everything kept and everything taken.
fn merged(base: &Branch, target: &Branch, incoming: &Branch) -> ProjectSnapshot {
    let mut session = start(base, target, incoming);
    session.keep_all();
    session.take_all_without_conflict();
    assert!(session.state().step2_done(), "{:?}", session.state());
    finished(&session, target)
}

fn row(item: &MergeItem) -> (&str, MergeItemKind) {
    (item.key(), item.kind())
}

fn width(branch: &Branch, value: f64) {
    branch.set("frame.width", ParameterValue::Number(value));
}

/// The own values of the window in the three cases that count: with a frame among others, with
/// one at the end, and without.
fn windows() -> [Value; 3] {
    [
        json!({ "frame": { "width": 0.07, "depth": 0.08 }, "glazing": { "panes": 2 } }),
        json!({ "glazing": { "panes": 2 }, "frame": { "depth": 0.08 } }),
        json!({}),
    ]
}

#[test]
fn a_width_changed_on_one_side_lands_in_the_part_the_other_side_promoted() {
    for window in windows() {
        for part_in_target in [true, false] {
            let base = Branch::new(&window, None, &[]);
            let wider = base.after(None, &[|branch| width(branch, 0.09)]);
            let promoted = base.after(None, &[|branch| drop(branch.promote("frame"))]);
            let (target, incoming) = if part_in_target {
                (&promoted, &wider)
            } else {
                (&wider, &promoted)
            };

            let state = merged(&base, target, incoming);

            assert_eq!(parts(&state, "frame"), ["part-001"], "{window}");
            let part = json_of(&state, PART);
            assert_eq!(part["parameters"]["frame"]["width"], 0.09, "{window}");
            assert_eq!(
                part["parameters"]["frame"].get("depth"),
                window.get("frame").and_then(|frame| frame.get("depth")),
            );
            assert_eq!(
                part["parameters"].get("hostPosition"),
                (if window.get("frame").is_some() {
                    promoted.json(PART)
                } else {
                    // Where the other side wrote it.
                    json!({ "parameters": { "hostPosition": 2 } })
                })["parameters"]
                    .get("hostPosition"),
                "{window}"
            );
            assert_eq!(json_of(&state, WINDOW)["parameters"].get("frame"), None);
        }
    }
}

#[test]
fn a_contradiction_about_a_promoted_frame_is_about_the_one_value() {
    for (answer, expected) in [(MergeAnswer::Target, 0.09), (MergeAnswer::Incoming, 0.11)] {
        for part_in_target in [true, false] {
            let base = Branch::new(&windows()[0], None, &[]);
            let wider: Edit = if part_in_target {
                |branch| width(branch, 0.11)
            } else {
                |branch| width(branch, 0.09)
            };
            let promoted: &[Edit] = if part_in_target {
                &[
                    |branch| drop(branch.promote("frame")),
                    |branch| width(branch, 0.09),
                ]
            } else {
                &[
                    |branch| drop(branch.promote("frame")),
                    |branch| width(branch, 0.11),
                ]
            };
            let (wider, promoted) = (base.after(None, &[wider]), base.after(None, promoted));
            let (target, incoming) = if part_in_target {
                (&promoted, &wider)
            } else {
                (&wider, &promoted)
            };
            let mut session = start(&base, target, incoming);
            session.keep_all();
            session.take_all_without_conflict();
            let state = session.state();
            let conflicts: Vec<_> = state
                .step2()
                .iter()
                .flat_map(|item| item.conflicts().iter().map(|c| (item.key(), c.path())))
                .collect();
            let key = if part_in_target {
                "chg:part-001"
            } else {
                "new:part-001"
            };
            assert_eq!(conflicts, [(key, "parameters.frame.width")]);

            session
                .answer(&format!("{key}|parameters.frame.width"), answer)
                .unwrap();
            let state = finished(&session, target);
            assert_eq!(number(&state, "frame.width"), expected);
            assert_eq!(parts(&state, "frame"), ["part-001"]);
        }
    }
}

/// The Freiform [`promote_with_chain`] adds in a branch.
const MIDDLE: &str = "freeform~NW-h4k2m7";

/// Promotes the frame and puts a new Freiform, in that `freeform-001`, into it.
fn promote_with_chain(branch: &Branch) {
    let part = branch.promote("frame");
    let middle = match branch.scheme {
        IdScheme::Main => "freeform-002",
        _ => MIDDLE,
    };
    branch.add_freeform(middle);
    branch.move_into(middle, Some(&part));
    branch.move_into(LOOSE, Some(middle));
}

#[test]
fn both_promoted_leaves_one_part_and_what_sits_in_the_other_moves_over() {
    let window = &windows()[0];
    let base = Branch::new(window, None, &[]);
    let one: &[Edit] = &[
        |branch| drop(branch.promote("frame")),
        |branch| width(branch, 0.09),
    ];
    for (target, incoming, stays) in [
        // Two branches: the ID of the target.
        (Some("DV"), Some("NW"), None),
        // The Main ID is final, on whatever side it is.
        (Some("DV"), None, Some("part-001")),
        (None, Some("NW"), Some("part-001")),
    ] {
        let target = base.after(target, one);
        let incoming = base.after(incoming, &[promote_with_chain]);
        let stays = stays.map_or_else(|| target.part("frame"), str::to_string);
        let gone: BTreeSet<_> = [target.part("frame"), incoming.part("frame")]
            .into_iter()
            .filter(|id| *id != stays)
            .collect();

        let mut session = start(&base, &target, &incoming);
        session.keep_all();
        session.take_all_without_conflict();
        let state = finished(&session, &target);

        assert_eq!(parts(&state, "frame"), [stays.as_str()]);
        assert_eq!(number(&state, "frame.width"), 0.09);
        let middle = host_of(&state, LOOSE).unwrap();
        assert_eq!(host_of(&state, &middle), Some(stays.clone()));
        assert!(
            state
                .record(format!("objects/wall-001/{LOOSE}.json"))
                .is_some(),
            "all in the folder of the wall"
        );
        // An ID that went into a Main ID still leads there.
        for id in gone {
            if stays == "part-001" {
                assert_eq!(current_id(&read_merge_logs(&state), &id), stays);
            }
        }
    }
}

#[test]
fn into_main_the_part_of_two_branches_gets_one_main_id_after_its_window_and_before_its_subblocks() {
    let base = Branch::new(&windows()[2], None, &[]);
    let target = base.after(None, &[]);
    let incoming = base.after(Some("NW"), &[promote_with_chain]);
    let part = incoming.part("frame");
    let inner = "freeform~NW-c3d4e5";
    incoming.add_freeform(inner);
    incoming.move_into(inner, Some(MIDDLE));
    let mut times: BTreeMap<String, i64> = BTreeMap::new();
    for object in incoming.state().objects() {
        // The deeper, the earlier.
        let mut depth = 0;
        let mut host = object.host_reference().map(str::to_string);
        while let Some(id) = host {
            depth += 1;
            host = host_of(&incoming.state(), &id);
        }
        times.insert(object.id().to_string(), 100 - depth);
    }

    let mut session =
        MergeSession::start_into_main(base.state(), target.state(), incoming.state(), info("main"))
            .unwrap();
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-19T10:12:00Z", "k3f9", &times)
        .unwrap();
    write_merge_outcome(target.folder.path(), &outcome).unwrap();
    let state = target.state();
    assert_eq!(errors(&state), Vec::<String>::new());

    let logs = read_merge_logs(&state);
    let order: Vec<&str> = logs[0]
        .main_ids()
        .iter()
        .map(|main_id| main_id.earlier_id())
        .collect();
    assert_eq!(order, [part.as_str(), MIDDLE, inner], "level by level");
    assert_eq!(current_id(&logs, &part), "part-001");
}

#[test]
fn a_pull_leaves_the_numbers_of_origin_for_a_frame_both_promoted() {
    // Here the glazing came first, there the frame.
    let base = Branch::new(&windows()[0], None, &[]);
    let local = base.after(
        None,
        &[
            |branch| drop(branch.promote("glazing")),
            |branch| drop(branch.promote("frame")),
            |branch| branch.move_into(LOOSE, Some("part-002")),
        ],
    );
    for (origin, glazing) in [
        // Its glazing moves up to the next free number: part-002 was given out here.
        (
            &[(|branch| drop(branch.promote("frame"))) as Edit][..],
            "part-003",
        ),
        (
            &[
                |branch| drop(branch.promote("frame")),
                |branch| drop(branch.promote("glazing")),
                |branch| width(branch, 0.09),
            ],
            "part-002",
        ),
    ] {
        let local = local.after(None, &[]);
        let origin = base.after(None, origin);
        let mut session = MergeSession::start_into_main(
            base.state(),
            local.state(),
            origin.state(),
            info("main"),
        )
        .unwrap();
        session.keep_all();
        session.take_all_without_conflict();
        let moved: Vec<_> = session
            .moved()
            .iter()
            .map(|moved| (moved.from(), moved.to()))
            .collect();
        assert_eq!(moved, [("part-001", glazing), ("part-002", "part-001")]);
        let state = finished(&session, &local);
        assert_eq!(parts(&state, "frame"), ["part-001"]);
        assert_eq!(parts(&state, "glazing"), [glazing]);
        assert_eq!(host_of(&state, LOOSE), Some("part-001".to_string()));
    }
}

#[test]
fn taken_back_against_changed_or_filled_is_one_question_with_two_valid_answers() {
    let demote: Edit = |branch| {
        branch.apply(&ProjectChange::DemotePart("part-001".to_string()));
    };
    let changes: [Edit; 2] = [
        |branch| width(branch, 0.09),
        |branch| branch.move_into(LOOSE, Some("part-001")),
    ];
    for window in windows() {
        for (index, change) in changes.into_iter().enumerate() {
            for back_in_target in [true, false] {
                for answer in [MergeAnswer::Take, MergeAnswer::Skip] {
                    let base =
                        Branch::new(&window, None, &[|branch| drop(branch.promote("frame"))]);
                    let back = base.after(None, &[demote]);
                    let changed = base.after(None, &[change]);
                    let (target, incoming, key) = if back_in_target {
                        (&back, &changed, "res:part-001")
                    } else {
                        (&changed, &back, "del:part-001")
                    };
                    let mut session = start(&base, target, incoming);
                    session.keep_all();
                    session.take_all_without_conflict();
                    let state = session.state();
                    let open: Vec<_> = state
                        .step2()
                        .iter()
                        .filter(|item| item.status() == &MergeItemStatus::Open)
                        .collect();
                    assert_eq!(open.len(), 1, "{:?}", state.step2());
                    assert_eq!(open[0].key(), key);
                    assert!(!open[0].against().is_empty());

                    session.answer(key, answer).unwrap();
                    session.take_all_without_conflict();
                    let state = finished(&session, target);
                    let stays = (answer == MergeAnswer::Take) == back_in_target;
                    assert_eq!(parts(&state, "frame").len(), usize::from(stays));
                    // The Freiform is there on both sides, so it stays in any case.
                    let host = host_of(&state, LOOSE);
                    assert_eq!(host.is_some(), index == 1 && stays);
                    // Only the answer that leaves the detail taken back passes over the width
                    // of the other side.
                    if index == 0 && (stays || !back_in_target) {
                        assert_eq!(number(&state, "frame.width"), 0.09);
                    }
                }
            }
        }
    }
}

#[test]
fn what_left_a_part_before_it_was_taken_back_stays_in_the_project() {
    let release: Edit = |branch| branch.move_into(LOOSE, None);
    let demote: Edit = |branch| {
        branch.apply(&ProjectChange::DemotePart("part-001".to_string()));
    };
    let base = Branch::new(
        &windows()[0],
        None,
        &[
            |branch| drop(branch.promote("frame")),
            |branch| branch.move_into(LOOSE, Some("part-001")),
        ],
    );
    for back_in_target in [true, false] {
        let untouched = base.after(None, &[]);
        let back = base.after(None, &[release, demote]);
        let (target, incoming) = if back_in_target {
            (&back, &untouched)
        } else {
            (&untouched, &back)
        };
        let state = merged(&base, target, incoming);
        assert_eq!(parts(&state, "frame"), Vec::<String>::new());
        assert_eq!(host_of(&state, LOOSE), None);
        assert_eq!(number(&state, "frame.width"), 0.07);
    }
}

#[test]
fn a_component_both_sides_moved_stands_at_one_place_or_the_other() {
    let base = Branch::new(
        &windows()[0],
        None,
        &[
            |branch| drop(branch.promote("frame")),
            |branch| branch.move_into(LOOSE, Some("part-001")),
        ],
    );
    let released = base.after(None, &[|branch| branch.move_into(LOOSE, None)]);
    let moved = base.after(None, &[|branch| branch.move_into(LOOSE, Some("wall-001"))]);
    for (answer, host) in [
        (MergeAnswer::Target, None),
        (MergeAnswer::Incoming, Some("wall-001".to_string())),
    ] {
        let target = released.after(None, &[]);
        let mut session = start(&base, &target, &moved);
        session.keep_all();
        let state = session.state();
        let conflicts: Vec<_> = state.step2()[0]
            .conflicts()
            .iter()
            .map(|conflict| conflict.path())
            .collect();
        assert_eq!(conflicts, ["references.hostRef"], "one question");
        session
            .answer("chg:freeform-001|references.hostRef", answer)
            .unwrap();
        assert_eq!(host_of(&finished(&session, &target), LOOSE), host);
    }
}

#[test]
fn a_window_deleted_on_one_side_and_promoted_on_the_other_is_the_question_about_the_window() {
    let delete: Edit = |branch| {
        branch.apply(&ProjectChange::DeleteObjects(vec![
            "window-001".to_string(),
        ]));
    };
    for deleted_in_target in [true, false] {
        for answer in [MergeAnswer::Take, MergeAnswer::Skip] {
            let base = Branch::new(&windows()[0], None, &[]);
            let gone = base.after(None, &[delete]);
            let promoted = base.after(Some("NW"), &[promote_with_chain]);
            let (target, incoming, key) = if deleted_in_target {
                (&gone, &promoted, "res:window-001")
            } else {
                (&promoted, &gone, "del:window-001")
            };
            let mut session = start(&base, target, incoming);
            session.keep_all();
            session.take_all_without_conflict();
            let state = session.state();
            let item = state.step2().iter().find(|item| item.key() == key).unwrap();
            assert_eq!(item.status(), &MergeItemStatus::Open);
            assert!(item.against().contains(&promoted.part("frame")));

            session.answer(key, answer).unwrap();
            session.take_all_without_conflict();
            let state = finished(&session, target);
            let stays = (answer == MergeAnswer::Take) == deleted_in_target;
            assert_eq!(parts(&state, "frame").len(), usize::from(stays));
            assert_eq!(state.record(WINDOW).is_some(), stays);
            // The Freiform the other side has outside the window is not the window's to delete.
            assert_eq!(host_of(&state, LOOSE).is_some(), stays);
        }
    }
}

#[test]
fn a_sill_switched_off_here_and_promoted_there_is_a_question() {
    let off: Edit = |branch| branch.set("sillInterior", ParameterValue::Switch(false));
    for off_in_target in [true, false] {
        for answer in [MergeAnswer::Take, MergeAnswer::Skip] {
            let base = Branch::new(
                &json!({ "sillInterior": { "projection": 0.05 } }),
                None,
                &[],
            );
            let without = base.after(None, &[off]);
            let promoted = base.after(None, &[|branch| drop(branch.promote("sill-interior"))]);
            let (target, incoming, key) = if off_in_target {
                (&without, &promoted, "res:part-001")
            } else {
                (&promoted, &without, "del:part-001")
            };
            let mut session = start(&base, target, incoming);
            session.keep_all();
            session.take_all_without_conflict();
            assert!(!session.state().step2_done());
            session.answer(key, answer).unwrap();
            let state = finished(&session, target);
            let stays = (answer == MergeAnswer::Take) == off_in_target;
            assert_eq!(parts(&state, "sill-interior").len(), usize::from(stays));
            let sill = object_parameters(&state, "window-001")
                .unwrap()
                .into_iter()
                .find(|setting| setting.key == "sillInterior")
                .unwrap();
            assert_eq!(sill.value, Some(ParameterValue::Switch(stays)));
        }
    }
}

#[test]
fn a_promotion_taken_back_or_not_taken_leaves_the_file_of_the_window_alone() {
    let base = Branch::new(&windows()[0], None, &[]);
    let before = base.json(WINDOW);
    let promoted = base.after(None, &[|branch| drop(branch.promote("frame"))]);
    let same = base.after(None, &[]);

    // Step 1: one row, not one more for the window.
    let mut session = start(&base, &promoted, &same);
    let state = session.state();
    assert_eq!(
        state.step1().iter().map(row).collect::<Vec<_>>(),
        [("new:part-001", MergeItemKind::Created)]
    );
    session.answer("new:part-001", MergeAnswer::Revert).unwrap();
    let state = finished(&session, &promoted);
    assert_eq!(json_of(&state, WINDOW), before);
    assert_eq!(parts(&state, "frame"), Vec::<String>::new());

    // Step 2.
    let promoted = base.after(None, &[|branch| drop(branch.promote("frame"))]);
    let mut session = start(&base, &same, &promoted);
    let preview = session.preview(MergeSide::Incoming).unwrap();
    assert_eq!(parts(preview.snapshot(), "frame"), ["part-001"]);
    session.answer("new:part-001", MergeAnswer::Skip).unwrap();
    let preview = session.preview(MergeSide::Incoming).unwrap();
    assert_eq!(json_of(preview.snapshot(), WINDOW), before);
    assert_eq!(errors(preview.snapshot()), Vec::<String>::new());
    let state = finished(&session, &same);
    assert_eq!(json_of(&state, WINDOW), before);
}

#[test]
fn a_promoted_frame_of_a_window_the_other_side_emptied_goes_back_by_omitting_it() {
    let empty: Edit = |branch| branch.set("windowKind", ParameterValue::Text("empty".into()));
    let base = Branch::new(&windows()[0], None, &[]);
    let emptied = base.after(None, &[empty]);
    let promoted = base.after(None, &[|branch| drop(branch.promote("frame"))]);
    let mut session = start(&base, &emptied, &promoted);
    session.keep_all();
    session.take_all_without_conflict();
    assert_eq!(
        session.finish("2026-11-19T10:12:00Z", "k3f9"),
        Err(MergeError::ResultHasErrors { error_count: 1 })
    );
    let state = session.state();
    assert_eq!(state.result().unwrap().fixable(), ["part-001"]);

    session.fix("part-001", MergeFix::Omit).unwrap();
    let state = finished(&session, &emptied);
    assert_eq!(
        json_of(&state, WINDOW)["parameters"]["frame"],
        json!({ "width": 0.07, "depth": 0.08 })
    );
}

/// What a branch may have done; the first three with `freeform-001` need it outside.
fn edits() -> Vec<(&'static str, Vec<Edit>)> {
    vec![
        ("nothing", vec![]),
        ("wider frame", vec![|branch| width(branch, 0.09)]),
        ("other frame", vec![|branch| width(branch, 0.11)]),
        (
            "wider window",
            vec![|branch| branch.set("width", ParameterValue::Number(1.3))],
        ),
        ("frame part", vec![|branch| toggle(branch, "frame")]),
        (
            "frame part, wider",
            vec![|branch| toggle(branch, "frame"), |branch| {
                width(branch, 0.1)
            }],
        ),
        (
            "frame part, filled",
            vec![|branch| toggle(branch, "frame"), fill],
        ),
        ("filled", vec![fill]),
        (
            // Taken back with everything in it (#644).
            "frame deleted",
            vec![|branch| {
                let part = parts(&branch.state(), "frame");
                if !part.is_empty() {
                    branch.apply(&ProjectChange::DeleteObjects(part));
                }
            }],
        ),
        ("sill part", vec![|branch| toggle(branch, "sill-interior")]),
        ("sill", vec![switch_sill]),
        (
            "sill part, frame part",
            vec![|branch| toggle(branch, "sill-interior"), |branch| {
                toggle(branch, "frame")
            }],
        ),
        (
            "in the window",
            vec![|branch| branch.move_into(LOOSE, Some("window-001"))],
        ),
        (
            "empty",
            vec![|branch| {
                if parts(&branch.state(), "frame").is_empty() {
                    branch.set("windowKind", ParameterValue::Text("empty".into()));
                }
            }],
        ),
        (
            "deleted",
            vec![|branch| {
                branch.apply(&ProjectChange::DeleteObjects(vec![
                    "window-001".to_string(),
                ]));
            }],
        ),
    ]
}

/// Promotes the detail, or takes it back after what sits in it left it.
fn toggle(branch: &Branch, detail: &str) {
    match parts(&branch.state(), detail).first() {
        None if detail == "frame" || has_sill(branch) => drop(branch.promote(detail)),
        None => {}
        Some(part) => {
            if host_of(&branch.state(), LOOSE).as_ref() == Some(part) {
                branch.move_into(LOOSE, None);
            }
            branch.apply(&ProjectChange::DemotePart(part.clone()));
        }
    }
}

fn has_sill(branch: &Branch) -> bool {
    branch.json(WINDOW)["parameters"]["sillInterior"].is_object()
}

/// Puts `freeform-001` into the promoted frame, if there is one.
fn fill(branch: &Branch) {
    if let Some(part) = parts(&branch.state(), "frame").first() {
        branch.move_into(LOOSE, Some(part));
    }
}

/// Switches the sill on or off, if it is not promoted.
fn switch_sill(branch: &Branch) {
    if parts(&branch.state(), "sill-interior").is_empty() {
        branch.set("sillInterior", ParameterValue::Switch(!has_sill(branch)));
    }
}

/// The ways to answer the open entries of `session`, up to `limit` of them, by turns one that
/// takes the most and one that takes the least.
fn answered(session: MergeSession, limit: usize) -> Vec<MergeSession> {
    let mut open = VecDeque::from([session]);
    let mut done = Vec::new();
    while done.len() < limit {
        let takes = done.len() % 2 == 0;
        let next = if takes {
            open.pop_back()
        } else {
            open.pop_front()
        };
        let Some(mut session) = next else { break };
        while let Some((key, [least, most])) = question(&session) {
            let mut other = session.clone();
            other
                .answer(&key, if takes { least } else { most })
                .unwrap();
            open.push_back(other);
            session
                .answer(&key, if takes { most } else { least })
                .unwrap();
        }
        done.push(session);
    }
    done
}

/// The key of the first open entry of `session` or of its first open contradiction, with the
/// answer that leaves the target or the common state and the one that takes the change.
fn question(session: &MergeSession) -> Option<(String, [MergeAnswer; 2])> {
    let state = session.state();
    let (items, answers) = if state.step1_done() {
        (state.step2(), [MergeAnswer::Skip, MergeAnswer::Take])
    } else {
        (state.step1(), [MergeAnswer::Revert, MergeAnswer::Keep])
    };
    let open = items
        .iter()
        .find(|item| item.status() == &MergeItemStatus::Open);
    let Some(item) = open else {
        assert!(state.step2_done(), "nothing is open, but: {state:?}");
        return None;
    };
    let conflict = item.conflicts().iter().find(|c| c.answer().is_none());
    Some(match conflict {
        Some(conflict) => (
            format!("{}|{}", item.key(), conflict.path()),
            [MergeAnswer::Target, MergeAnswer::Incoming],
        ),
        None => (item.key().to_string(), answers),
    })
}

/// The own values of a window with a frame and a sill.
fn frame_and_sill() -> Value {
    json!({ "frame": { "width": 0.07 }, "sillInterior": { "projection": 0.05 } })
}

#[test]
fn no_combination_on_a_window_without_own_values_writes_an_invalid_state() {
    every_combination(&json!({}), &[]);
}

#[test]
fn no_combination_on_a_window_with_own_values_writes_an_invalid_state() {
    every_combination(&frame_and_sill(), &[]);
}

#[test]
fn no_combination_on_a_promoted_frame_writes_an_invalid_state() {
    every_combination(&frame_and_sill(), &[|branch| toggle(branch, "frame")]);
}

#[test]
fn no_combination_on_a_promoted_frame_with_a_subblock_writes_an_invalid_state() {
    every_combination(&frame_and_sill(), &[|branch| toggle(branch, "frame"), fill]);
}

#[test]
fn no_combination_on_a_promoted_sill_writes_an_invalid_state() {
    every_combination(
        &frame_and_sill(),
        &[|branch| toggle(branch, "sill-interior")],
    );
}

/// Merges every pair of [`edits`] on the window with `window` after `before`, with several ways
/// to answer: each result is valid, and nothing is lost that no side took away.
fn every_combination(window: &Value, before: &[Edit]) {
    let (mut merges, mut compared) = (0, 0);
    let base = Branch::new(window, None, before);
    let sides = |code: &str| -> Vec<(&str, ProjectSnapshot)> {
        edits()
            .into_iter()
            .map(|(name, edits)| (name, base.after(Some(code), &edits).state()))
            .collect()
    };
    let (targets, sources) = (sides("DV"), sides("NW"));
    let common = base.state();
    for (left, target) in &targets {
        for (right, incoming) in &sources {
            let name = format!("target {left}, incoming {right}");
            let session = MergeSession::start(
                common.clone(),
                target.clone(),
                incoming.clone(),
                info("variante"),
            )
            .unwrap_or_else(|error| panic!("{name}: {error}"));
            // Without a question every change of either side is in the result.
            let mut all = session.clone();
            all.keep_all();
            all.take_all_without_conflict();
            let without_frame = ["empty", "deleted"];
            if all.state().step2_done()
                && !without_frame.contains(left)
                && !without_frame.contains(right)
            {
                let [old, own, other] =
                    [&common, target, incoming].map(|state| number(state, "frame.width"));
                let preview = all.preview(MergeSide::Result).unwrap();
                assert_eq!(
                    number(preview.snapshot(), "frame.width"),
                    if own == old { other } else { own },
                    "{name}"
                );
                compared += 1;
            }
            for mut session in answered(session, 4) {
                merges += 1;
                // Only a detail an emptied window no longer has stops a merge, and
                // „Weglassen“ takes it back.
                let answers = session.state();
                let result = answers.result().unwrap();
                let wrong = result.fixable().to_vec();
                let emptied = *left == "empty" || *right == "empty";
                let messages: Vec<_> = result
                    .report()
                    .diagnostics_of(ValidationSeverity::Error)
                    .map(|error| error.message().to_string())
                    .collect();
                assert!(
                    messages.is_empty() || (emptied && !wrong.is_empty()),
                    "{name}: {messages:?}\n{answers:?}"
                );
                for id in &wrong {
                    session.fix(id, MergeFix::Omit).unwrap();
                }
                let preview = session.preview(MergeSide::Result).unwrap();
                let state = preview.snapshot();
                assert_eq!(errors(state), Vec::<String>::new(), "{name}");
                session
                    .finish("2026-11-19T10:12:00Z", "k3f9")
                    .unwrap_or_else(|error| panic!("{name}: {error}"));
                for side in [MergeSide::Target, MergeSide::Incoming] {
                    let preview = session.preview(side).unwrap();
                    let wrong: Vec<_> = errors(preview.snapshot())
                        .into_iter()
                        .filter(|message| {
                            message.contains("detail") || message.contains("requires a")
                        })
                        .collect();
                    assert!(emptied || wrong.is_empty(), "{name} {side:?}: {wrong:?}");
                }
                // `freeform-001` nobody deleted, unless the window went with it in it.
                if ![*left, *right].iter().any(|edit| edit.ends_with("deleted")) && wrong.is_empty()
                {
                    assert!(
                        state.objects().iter().any(|object| object.id() == LOOSE),
                        "{name}: {LOOSE} is gone\n{answers:?}"
                    );
                }
            }
        }
    }
    assert!(
        merges > 400 && compared > 60,
        "{merges} merges, {compared} compared"
    );
}

/// Takes `entity_ids` of `other` into `current`.
fn take_over(base: &Branch, current: &Branch, other: &Branch, entity_ids: &[&str]) {
    current.apply(&ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
        other: other.state(),
        common: base.state(),
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        info: info("variante"),
        time: "2026-11-19T10:12:00Z".to_string(),
        short_id: "k3f9".to_string(),
        creation_times: None,
    })));
}

#[test]
fn a_window_taken_over_brings_its_frame_to_where_it_stands_here() {
    for window in windows() {
        let base = Branch::new(&window, None, &[]);
        let wider: Edit = |branch| width(branch, 0.09);
        let promote: Edit = |branch| drop(branch.promote("frame"));
        for (here, there, one_part) in [
            (&[promote][..], &[wider][..], true),
            (&[wider], &[promote], true),
            (&[promote_with_chain], &[promote, wider], true),
            (&[promote_with_chain], &[wider], true),
            (&[], &[wider], false),
        ] {
            let current = base.after(Some("DV"), here);
            let other = base.after(Some("NW"), there);
            let own = parts(&current.state(), "frame");
            let inside = host_of(&current.state(), LOOSE);
            take_over(&base, &current, &other, &["window-001"]);
            let state = current.state();
            assert_eq!(errors(&state), Vec::<String>::new());
            assert_eq!(parts(&state, "frame").len(), usize::from(one_part));
            if !own.is_empty() {
                assert_eq!(parts(&state, "frame"), own, "its ID stays");
            }
            assert_eq!(
                number(&state, "frame.width"),
                number(&other.state(), "frame.width")
            );
            assert_eq!(host_of(&state, LOOSE), inside, "what sits in it stays");
        }
    }
}

#[test]
fn a_part_taken_over_alone_takes_the_frame_out_of_the_window() {
    let base = Branch::new(&windows()[0], None, &[]);
    let current = base.after(Some("DV"), &[|branch| width(branch, 0.11)]);
    let other = base.after(
        Some("NW"),
        &[
            |branch| drop(branch.promote("frame")),
            |branch| width(branch, 0.09),
        ],
    );
    take_over(&base, &current, &other, &[&other.part("frame")]);
    let state = current.state();
    assert_eq!(errors(&state), Vec::<String>::new());
    assert_eq!(number(&state, "frame.width"), 0.09);
}

#[test]
fn a_window_taken_over_with_its_frame_taken_back_keeps_a_part_something_sits_in() {
    let base = Branch::new(
        &windows()[0],
        None,
        &[|branch| drop(branch.promote("frame"))],
    );
    let other = base.after(
        Some("NW"),
        &[
            |branch| {
                branch.apply(&ProjectChange::DemotePart("part-001".to_string()));
            },
            |branch| width(branch, 0.09),
        ],
    );
    for filled in [true, false] {
        let current = base.after(Some("DV"), if filled { &[fill as Edit] } else { &[] });
        take_over(&base, &current, &other, &["window-001"]);
        let state = current.state();
        assert_eq!(errors(&state), Vec::<String>::new());
        assert_eq!(parts(&state, "frame").len(), usize::from(filled));
        assert_eq!(number(&state, "frame.width"), 0.09);
    }
}
