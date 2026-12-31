//! Befehls-Beschreibung (#264): every change of the Project Kernel describes itself, with
//! the title of its command (the name of its Undo Step), the start of its message when
//! blocked, and whether the locks (gesperrter Layer, AI Access) leave it alone.

use project_kernel::{
    AiAccess, CadAttributeKind, Clipboard, CornerMove, MultiplyOpening, NewDoor, NewSlab,
    NewSlabCutout, NewWall, NewWindow, ObjectTransform, OpeningAnchor, OpeningFlip,
    OpeningFlipKind, OpeningMove, OpeningRehost, OutlineOperation, OutlineRing, ProjectChange,
    RecordReplacement, SlabFromWalls, SlabOutlineEdit, SlabSlopeEdit, SlopeOperation, StoreyEntry,
    Transformation, WallAdjust, WallChain, WallConnections, WallCurve, WallEdge, WallEnd,
    WallEndRef, WallSide, WallSplit, WallTrim, load_project,
};
use project_kernel::{
    CommentIssueLink, CommentReply, CommentResolution, MergeInfo, MoveIntoBlock, NewComment,
    NewCommentEntry, NewNote, NewSavedView, NewStair, NoteEdit, OpeningTypeSave, OpeningTypeValue,
    PartPromotion, SavedViewCombination, SavedViewEdit, SavedViewSetting, TakeOver,
    ViewOverrideReset, ViewOverrideSetting,
};
use project_kernel::{WalkingLineEdit, WalkingLineOperation};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// One change per variant of [`ProjectChange`], and per value its description depends on,
/// with its title, its failure and whether it is exempt from the locks.
fn described_changes() -> Vec<(ProjectChange, &'static str, &'static str, bool)> {
    let ids = || vec!["wall-001".to_string()];
    let new_wall = || NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 0.0],
        end: [4.0, 0.0],
        parameters: Vec::new(),
        connections: WallConnections::default(),
    };
    let transform = |transformation, copies| {
        ProjectChange::TransformObjects(ObjectTransform {
            entity_ids: ids(),
            transformation,
            copies,
        })
    };
    let to_storeys = |copy| ProjectChange::MoveToStoreys {
        entity_ids: ids(),
        storeys: vec!["storey-upper".to_string()],
        copy,
    };
    let walking_line_edit = |operation| {
        ProjectChange::EditWalkingLine(WalkingLineEdit {
            stair_id: "stair-001".to_string(),
            operation,
        })
    };
    vec![
        (
            ProjectChange::CreateWall(new_wall()),
            "Wand anlegen",
            "Die Wand wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::MoveObjects {
                entity_ids: ids(),
                offset: [1.0, 0.0],
            },
            "Verschieben",
            "Die Bauteile wurden nicht verschoben",
            false,
        ),
        (
            ProjectChange::MoveCorner(CornerMove {
                corner: WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                },
                target: [5.0, 0.0],
                connections: Vec::new(),
                bodies: Vec::new(),
                staying: Vec::new(),
            }),
            "Ecke verschieben",
            "Die Ecke wurde nicht verschoben",
            false,
        ),
        (
            ProjectChange::SplitWall(WallSplit {
                wall_id: "wall-001".to_string(),
                distance: 2.0,
                target: [2.0, 1.0],
                connections: Vec::new(),
            }),
            "Wand teilen",
            "Die Wand wurde nicht geteilt",
            false,
        ),
        (
            ProjectChange::DeleteObjects(ids()),
            "Löschen",
            "Die Bauteile wurden nicht gelöscht",
            false,
        ),
        (
            ProjectChange::ChangeObjectParameters {
                entity_ids: ids(),
                settings: Vec::new(),
            },
            "Einstellungen ändern",
            "Die Einstellungen wurden nicht geändert",
            false,
        ),
        (
            ProjectChange::ChangeProjectSettings(Vec::new()),
            "Projekt-Einstellungen ändern",
            "Die Projekt-Einstellungen wurden nicht geändert",
            false,
        ),
        (
            ProjectChange::ChangeCadAttributes(Vec::new()),
            "Attribute ändern",
            "Die Attribute wurden nicht geändert",
            true,
        ),
        (
            ProjectChange::MoveIntoBlock(MoveIntoBlock {
                entity_ids: vec!["freeform-001".to_string()],
                host_ref: Some("wall-001".to_string()),
            }),
            "In Block aufnehmen",
            "Die Bauteile wurden nicht aufgenommen",
            false,
        ),
        (
            ProjectChange::MoveIntoBlock(MoveIntoBlock {
                entity_ids: vec!["freeform-001".to_string()],
                host_ref: None,
            }),
            "Aus Block lösen",
            "Die Bauteile wurden nicht gelöst",
            false,
        ),
        (
            // Only of Window and Door Types, for the AI (#434): the locks apply.
            ProjectChange::ChangeOpeningTypes(Vec::new()),
            "Attribute ändern",
            "Die Attribute wurden nicht geändert",
            false,
        ),
        (
            ProjectChange::PromotePart(PartPromotion {
                entity_id: "window-001".to_string(),
                part: "frame".to_string(),
            }),
            "Detail fördern",
            "Das Detail wurde nicht gefördert",
            false,
        ),
        (
            ProjectChange::DemotePart("part-001".to_string()),
            "Detail zurücknehmen",
            "Das Detail wurde nicht zurückgenommen",
            false,
        ),
        (
            ProjectChange::CreateStair(NewStair {
                base_storey: "storey-001".to_string(),
                top_storey: "storey-002".to_string(),
                walking_line: vec![[0.0, 0.0], [4.0, 0.0]],
                parameters: Vec::new(),
            }),
            "Treppe anlegen",
            "Die Treppe wurde nicht angelegt",
            false,
        ),
        (
            walking_line_edit(WalkingLineOperation::InsertPoint {
                segment: 0,
                point: [2.0, 0.0],
            }),
            "Knick einfügen",
            "Der Knick wurde nicht eingefügt",
            false,
        ),
        (
            walking_line_edit(WalkingLineOperation::MovePoint {
                index: 1,
                to: [5.0, 0.0],
            }),
            "Punkt der Lauflinie verschieben",
            "Der Punkt der Lauflinie wurde nicht verschoben",
            false,
        ),
        (
            walking_line_edit(WalkingLineOperation::DeletePoint { index: 1 }),
            "Knick löschen",
            "Der Knick wurde nicht gelöscht",
            false,
        ),
        (
            ProjectChange::JoinCorners(vec!["wall-001".to_string(), "wall-002".to_string()]),
            "Schnittpunkt",
            "Die Wände wurden nicht zum Schnittpunkt geführt",
            false,
        ),
        (
            ProjectChange::ChangeStoreys(vec![StoreyEntry {
                id: None,
                name: "OG".to_string(),
                elevation: 3.0,
                height: 3.0,
            }]),
            "Geschosse ändern",
            "Die Geschosse wurden nicht geändert",
            false,
        ),
        (
            ProjectChange::SwitchReferenceSides(ids()),
            "Bezugsseite ändern",
            "Die Bezugsseite wurde nicht geändert",
            false,
        ),
        (
            ProjectChange::OffsetWall {
                wall_id: "wall-001".to_string(),
                distance: 0.5,
            },
            "Versetzen",
            "Die Wand wurde nicht versetzt",
            false,
        ),
        (
            to_storeys(false),
            "Auf Geschoss verschieben",
            "Die Auswahl wurde nicht auf das Geschoss verschoben",
            false,
        ),
        (
            to_storeys(true),
            "Auf Geschoss kopieren",
            "Die Auswahl wurde nicht auf die Geschosse kopiert",
            false,
        ),
        (
            transform(Transformation::Move { offset: [1.0, 0.0] }, 0),
            "Verschieben",
            "Die Bauteile wurden nicht verschoben",
            false,
        ),
        (
            transform(
                Transformation::Rotate {
                    centre: [0.0, 0.0],
                    angle: 90.0,
                },
                0,
            ),
            "Drehen",
            "Die Bauteile wurden nicht gedreht",
            false,
        ),
        (
            transform(Transformation::Raise { difference: 1.0 }, 0),
            "Erhöhen",
            "Die Bauteile wurden nicht erhöht",
            false,
        ),
        (
            transform(
                Transformation::Mirror {
                    axis: [[0.0, 0.0], [0.0, 1.0]],
                },
                0,
            ),
            "Spiegeln",
            "Die Bauteile wurden nicht gespiegelt",
            false,
        ),
        (
            transform(
                Transformation::Rotate {
                    centre: [0.0, 0.0],
                    angle: 90.0,
                },
                1,
            ),
            "Kopieren",
            "Die Bauteile wurden nicht kopiert",
            false,
        ),
        (
            ProjectChange::TrimWall(WallTrim {
                wall_id: "wall-001".to_string(),
                point: [1.0, 0.0],
            }),
            "Stutzen",
            "Die Wand wurde nicht gestutzt",
            false,
        ),
        (
            ProjectChange::SplitObjects {
                entity_ids: ids(),
                line: [[2.0, -1.0], [2.0, 1.0]],
            },
            "Teilen",
            "Die Bauteile wurden nicht geteilt",
            false,
        ),
        (
            ProjectChange::CurveWall(WallCurve {
                wall_id: "wall-001".to_string(),
                through: [2.0, 1.0],
            }),
            "Kante krümmen",
            "Die Kante wurde nicht gekrümmt",
            false,
        ),
        (
            ProjectChange::RestoreRecords(Vec::new()),
            "Wiederherstellen",
            "Die Records wurden nicht wiederhergestellt",
            true,
        ),
        (
            ProjectChange::CompleteCadAttributes,
            "CAD-Attribute ergänzen",
            "Die CAD-Attribute wurden nicht ergänzt",
            true,
        ),
        (
            ProjectChange::CreateWalls {
                walls: vec![new_wall()],
                chain: WallChain::Unchained,
            },
            "Wände anlegen",
            "Die Wände wurden nicht angelegt",
            false,
        ),
        (
            ProjectChange::AdjustWalls(WallAdjust {
                wall_ids: ids(),
                target_wall: "wall-002".to_string(),
            }),
            "Anpassen",
            "Die Wände wurden nicht angepasst",
            false,
        ),
        (
            ProjectChange::ChangeAiAccess {
                entity_ids: ids(),
                access: AiAccess::Locked,
            },
            "Für KI sperren",
            "Die Bauteile wurden nicht für die KI gesperrt",
            true,
        ),
        (
            ProjectChange::ChangeAiAccess {
                entity_ids: ids(),
                access: AiAccess::Free,
            },
            "Für KI freigeben",
            "Die Bauteile wurden nicht für die KI freigegeben",
            true,
        ),
        (
            ProjectChange::ReplaceRecords(vec![RecordReplacement {
                path: "objects/wall-001/object.json".into(),
                text: "{}
"
                .to_string(),
            }]),
            "Records ersetzen",
            "Die Records wurden nicht ersetzt",
            false,
        ),
        (
            ProjectChange::CreateSlab(NewSlab {
                base_storey: "storey-ground".to_string(),
                outline: Vec::new(),
                parameters: Vec::new(),
            }),
            "Decke anlegen",
            "Die Decke wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::CreateSlabCutout(NewSlabCutout {
                slab_id: "slab-001".to_string(),
                ring: Vec::new(),
            }),
            "Aussparung anlegen",
            "Die Aussparung wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Outline,
                operation: OutlineOperation::InsertPoint {
                    edge: 0,
                    point: [1.0, 0.0],
                },
            }),
            "Punkt einfügen",
            "Der Punkt wurde nicht eingefügt",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Cutout(0),
                operation: OutlineOperation::MovePoint {
                    index: 0,
                    to: [1.0, 0.0],
                },
            }),
            "Punkt verschieben",
            "Der Punkt wurde nicht verschoben",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Outline,
                operation: OutlineOperation::AddPolygon { ring: Vec::new() },
            }),
            "Polygon addieren",
            "Das Polygon wurde nicht addiert",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Cutout(0),
                operation: OutlineOperation::SubtractPolygon { ring: Vec::new() },
            }),
            "Polygon abziehen",
            "Das Polygon wurde nicht abgezogen",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Outline,
                operation: OutlineOperation::DeletePoint { index: 0 },
            }),
            "Punkt löschen",
            "Der Punkt wurde nicht gelöscht",
            false,
        ),
        (
            ProjectChange::CreateSlabFromWalls(SlabFromWalls {
                base_storey: "storey-ground".to_string(),
                point: [1.0, 1.0],
                edge: WallEdge::Inside,
                slab_id: None,
                parameters: Vec::new(),
            }),
            "Decke aus Wänden",
            "Die Decke wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::CreateSlabFromWalls(SlabFromWalls {
                base_storey: "storey-ground".to_string(),
                point: [1.0, 1.0],
                edge: WallEdge::Axis,
                slab_id: Some("slab-001".to_string()),
                parameters: Vec::new(),
            }),
            "Aussparung aus Wänden",
            "Die Aussparung wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Outline,
                operation: OutlineOperation::OffsetEdge {
                    edge: 0,
                    distance: 1.0,
                },
            }),
            "Kante versetzen",
            "Die Kante wurde nicht versetzt",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Cutout(0),
                operation: OutlineOperation::OffsetAll { distance: -1.0 },
            }),
            "Alle Kanten versetzen",
            "Die Kanten wurden nicht versetzt",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Outline,
                operation: OutlineOperation::CurveEdge {
                    edge: 0,
                    through: [1.0, 1.0],
                },
            }),
            "Kante krümmen",
            "Die Kante wurde nicht gekrümmt",
            false,
        ),
        (
            ProjectChange::EditSlabSlope(SlabSlopeEdit {
                slab_id: "slab-001".to_string(),
                operation: SlopeOperation::Delete { index: 0 },
            }),
            "Gefälle löschen",
            "Das Gefälle wurde nicht gelöscht",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Cutout(0),
                operation: OutlineOperation::SetEdgeAngle {
                    edge: 0,
                    angle: 30.0,
                },
            }),
            "Kantenwinkel setzen",
            "Der Kantenwinkel wurde nicht gesetzt",
            false,
        ),
        (
            ProjectChange::EditSlabOutline(SlabOutlineEdit {
                slab_id: "slab-001".to_string(),
                ring: OutlineRing::Outline,
                operation: OutlineOperation::SetEdgeAngles { angles: Vec::new() },
            }),
            "Kantenwinkel setzen",
            "Der Kantenwinkel wurde nicht gesetzt",
            false,
        ),
        (
            ProjectChange::Paste {
                clipboard: Clipboard::copy(
                    &load_project(ProjectFixture::new().path()).unwrap(),
                    &ids(),
                )
                .unwrap(),
                storey: "storey-ground".to_string(),
            },
            "Einfügen",
            "Die Bauteile wurden nicht eingefügt",
            false,
        ),
        (
            ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: Vec::new(),
            }),
            "Fenster anlegen",
            "Das Fenster wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::MoveOpenings(vec![OpeningMove {
                entity_id: "window-001".to_string(),
                center_distance: 2.0,
            }]),
            "Öffnung verschieben",
            "Die Öffnung wurde nicht verschoben",
            false,
        ),
        (
            ProjectChange::MultiplyOpening(MultiplyOpening {
                entity_id: "window-001".to_string(),
                count: 2,
                distance: 1.5,
            }),
            "Öffnung multiplizieren",
            "Die Öffnung wurde nicht multipliziert",
            false,
        ),
        (
            ProjectChange::RehostOpening(OpeningRehost {
                entity_id: "window-001".to_string(),
                host_ref: "wall-002".to_string(),
                center_distance: 2.0,
            }),
            "Öffnung in andere Wand verschieben",
            "Die Öffnung wurde nicht in die andere Wand verschoben",
            false,
        ),
        (
            ProjectChange::CreateDoor(NewDoor {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: Vec::new(),
            }),
            "Tür anlegen",
            "Die Tür wurde nicht angelegt",
            false,
        ),
        (
            ProjectChange::FitOpenings(vec!["window-001".to_string()]),
            "In Wand einpassen",
            "Die Öffnung wurde nicht in die Wand eingepasst",
            false,
        ),
        (
            ProjectChange::FlipOpenings(OpeningFlip {
                entity_ids: vec!["door-001".to_string()],
                flip: OpeningFlipKind::Hinge,
            }),
            "Links/rechts spiegeln",
            "Die Öffnung wurde nicht gespiegelt",
            false,
        ),
        (
            ProjectChange::FlipOpenings(OpeningFlip {
                entity_ids: vec!["door-001".to_string()],
                flip: OpeningFlipKind::Swing,
            }),
            "Aufschlag wechseln",
            "Der Aufschlag wurde nicht gewechselt",
            false,
        ),
        (
            ProjectChange::ResetToType(OpeningTypeValue {
                entity_id: "window-001".to_string(),
                key: "frame.depth".to_string(),
            }),
            "Auf Typ zurücksetzen",
            "Der Wert wurde nicht auf den Typ zurückgesetzt",
            false,
        ),
        (
            ProjectChange::TakeIntoType(OpeningTypeValue {
                entity_id: "window-001".to_string(),
                key: "frame.depth".to_string(),
            }),
            "In Typ übernehmen",
            "Der Wert wurde nicht in den Typ übernommen",
            false,
        ),
        (
            ProjectChange::SaveAsType(OpeningTypeSave {
                entity_id: "window-001".to_string(),
                name: "Alu".to_string(),
            }),
            "Als Typ speichern",
            "Der Typ wurde nicht gespeichert",
            false,
        ),
        (
            ProjectChange::CreateComment(NewComment {
                object_refs: ids(),
                entry: NewCommentEntry {
                    author: "Pascal Waas".to_string(),
                    time: "2026-11-19T10:12:00Z".to_string(),
                    short_id: "k3f9".to_string(),
                    text: "Höhe?".to_string(),
                },
            }),
            "Kommentar anlegen",
            "Der Kommentar wurde nicht angelegt",
            true,
        ),
        (
            ProjectChange::ReplyToComment(CommentReply {
                id: "comment-001".to_string(),
                entry: NewCommentEntry {
                    author: "Max".to_string(),
                    time: "2026-11-19T10:45:00Z".to_string(),
                    short_id: "a81c".to_string(),
                    text: "Ja".to_string(),
                },
            }),
            "Antworten",
            "Die Antwort wurde nicht gespeichert",
            true,
        ),
        (
            ProjectChange::ResolveComment(CommentResolution {
                id: "comment-001".to_string(),
                resolved: true,
            }),
            "Kommentar erledigen",
            "Der Kommentar wurde nicht geändert",
            true,
        ),
        (
            ProjectChange::ResolveComment(CommentResolution {
                id: "comment-001".to_string(),
                resolved: false,
            }),
            "Kommentar wieder öffnen",
            "Der Kommentar wurde nicht geändert",
            true,
        ),
        (
            ProjectChange::LinkCommentToIssue(CommentIssueLink {
                id: "comment-001".to_string(),
                issue: Some("https://github.com/anna/haus/issues/12".to_string()),
            }),
            "Mit Issue verknüpfen",
            "Die Verknüpfung wurde nicht geändert",
            true,
        ),
        (
            ProjectChange::LinkCommentToIssue(CommentIssueLink {
                id: "comment-001".to_string(),
                issue: None,
            }),
            "Verknüpfung lösen",
            "Die Verknüpfung wurde nicht geändert",
            true,
        ),
        (
            ProjectChange::CreateNote(NewNote {
                title: "Besprechung".to_string(),
                text: "Brüstung klären".to_string(),
                author: "Pascal Waas".to_string(),
                created: "2026-11-19T10:12:00Z".to_string(),
            }),
            "Notiz anlegen",
            "Die Notiz wurde nicht angelegt",
            true,
        ),
        (
            ProjectChange::ChangeNote(NoteEdit {
                id: "note-001".to_string(),
                title: "Termin".to_string(),
                text: String::new(),
            }),
            "Notiz ändern",
            "Die Notiz wurde nicht geändert",
            true,
        ),
        (
            ProjectChange::DeleteNote("note-001".to_string()),
            "Notiz löschen",
            "Die Notiz wurde nicht gelöscht",
            true,
        ),
        (
            ProjectChange::CreateSavedView(NewSavedView {
                view_id: "view-001".to_string(),
                name: "Umbau 1:50".to_string(),
                scale: 50.0,
                settings: Vec::new(),
            }),
            "Saved View anlegen",
            "Die Saved View wurde nicht angelegt",
            true,
        ),
        (
            ProjectChange::ChangeSavedView(SavedViewEdit {
                id: "saved-view-001".to_string(),
                settings: vec![SavedViewSetting::Scale(20.0)],
            }),
            "Saved View speichern",
            "Die Saved View wurde nicht gespeichert",
            true,
        ),
        (
            ProjectChange::RenameSavedView {
                id: "saved-view-001".to_string(),
                name: "Bad".to_string(),
            },
            "Saved View umbenennen",
            "Die Saved View wurde nicht umbenannt",
            true,
        ),
        (
            ProjectChange::DuplicateSavedView("saved-view-001".to_string()),
            "Saved View duplizieren",
            "Die Saved View wurde nicht dupliziert",
            true,
        ),
        (
            ProjectChange::DeleteSavedView("saved-view-001".to_string()),
            "Saved View löschen",
            "Die Saved View wurde nicht gelöscht",
            true,
        ),
        (
            ProjectChange::SaveAsCombination(SavedViewCombination {
                id: "saved-view-001".to_string(),
                kind: CadAttributeKind::PenSet,
                values: serde_json::json!({ "pens": [] }),
                names: vec!["Umbau".to_string()],
            }),
            "Als Kombination speichern",
            "Die Kombination wurde nicht gespeichert",
            true,
        ),
        (
            ProjectChange::CreateFloorPlanView("storey-ground".to_string()),
            "Grundriss-View anlegen",
            "Die Grundriss-View wurde nicht angelegt",
            true,
        ),
        (
            ProjectChange::SetViewOverride(ViewOverrideSetting {
                view_id: "view-001".to_string(),
                entity_ids: ids(),
                settings: Vec::new(),
            }),
            "Darstellung in View ändern",
            "Die Darstellung wurde nicht geändert",
            false,
        ),
        (
            ProjectChange::ResetViewOverrides(ViewOverrideReset {
                view_id: "view-001".to_string(),
                ids: ids(),
            }),
            "Darstellung in View zurücksetzen",
            "Die Darstellung wurde nicht zurückgesetzt",
            false,
        ),
        (
            ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
                other: load_project(ProjectFixture::new().path()).unwrap(),
                common: load_project(ProjectFixture::new().path()).unwrap(),
                entity_ids: ids(),
                info: MergeInfo {
                    target: "main".to_string(),
                    source: "variante".to_string(),
                    base_commit: "b".repeat(40),
                    target_commit: "t".repeat(40),
                    source_commit: "s".repeat(40),
                },
                time: "2026-11-19T10:12:00Z".to_string(),
                short_id: "k3f9".to_string(),
                creation_times: None,
            })),
            "Aus Branch übernehmen",
            "Die Bauteile wurden nicht übernommen",
            false,
        ),
    ]
}

/// The number of the variant of `change`. Without a wildcard: a new variant does not
/// compile here until it is numbered, and then [`every_variant_is_described`] asks for it.
fn variant(change: &ProjectChange) -> usize {
    match change {
        ProjectChange::CreateWall(_) => 0,
        ProjectChange::MoveObjects { .. } => 1,
        ProjectChange::MoveCorner(_) => 2,
        ProjectChange::SplitWall(_) => 3,
        ProjectChange::DeleteObjects(_) => 4,
        ProjectChange::ChangeObjectParameters { .. } => 5,
        ProjectChange::ChangeProjectSettings(_) => 6,
        ProjectChange::ChangeCadAttributes(_) => 7,
        ProjectChange::JoinCorners(_) => 8,
        ProjectChange::ChangeStoreys(_) => 9,
        ProjectChange::SwitchReferenceSides(_) => 10,
        ProjectChange::OffsetWall { .. } => 11,
        ProjectChange::MoveToStoreys { .. } => 12,
        ProjectChange::TransformObjects(_) => 13,
        ProjectChange::TrimWall(_) => 14,
        ProjectChange::SplitObjects { .. } => 15,
        ProjectChange::CurveWall(_) => 16,
        ProjectChange::RestoreRecords(_) => 17,
        ProjectChange::CompleteCadAttributes => 18,
        ProjectChange::CreateWalls { .. } => 19,
        ProjectChange::AdjustWalls(_) => 20,
        ProjectChange::ChangeAiAccess { .. } => 21,
        ProjectChange::ReplaceRecords(_) => 22,
        ProjectChange::CreateSlab(_) => 23,
        ProjectChange::CreateSlabCutout(_) => 24,
        ProjectChange::EditSlabOutline(_) => 25,
        ProjectChange::CreateSlabFromWalls(_) => 26,
        ProjectChange::EditSlabSlope(_) => 27,
        ProjectChange::Paste { .. } => 28,
        ProjectChange::CreateWindow(_) => 29,
        ProjectChange::MoveOpenings(_) => 30,
        ProjectChange::MultiplyOpening(_) => 31,
        ProjectChange::RehostOpening(_) => 32,
        ProjectChange::CreateDoor(_) => 33,
        ProjectChange::FitOpenings(_) => 34,
        ProjectChange::FlipOpenings(_) => 35,
        ProjectChange::ResetToType(_) => 36,
        ProjectChange::TakeIntoType(_) => 37,
        ProjectChange::SaveAsType(_) => 38,
        ProjectChange::CreateComment(_) => 39,
        ProjectChange::ReplyToComment(_) => 40,
        ProjectChange::ResolveComment(_) => 41,
        ProjectChange::CreateNote(_) => 42,
        ProjectChange::ChangeNote(_) => 43,
        ProjectChange::DeleteNote(_) => 44,
        ProjectChange::TakeOverFromBranch(_) => 45,
        ProjectChange::LinkCommentToIssue(_) => 46,
        ProjectChange::ChangeOpeningTypes(_) => 47,
        ProjectChange::MoveIntoBlock(_) => 48,
        ProjectChange::PromotePart(_) => 49,
        ProjectChange::DemotePart(_) => 50,
        ProjectChange::CreateSavedView(_) => 51,
        ProjectChange::ChangeSavedView(_) => 52,
        ProjectChange::SetViewOverride(_) => 53,
        ProjectChange::ResetViewOverrides(_) => 54,
        ProjectChange::RenameSavedView { .. } => 55,
        ProjectChange::DuplicateSavedView(_) => 56,
        ProjectChange::DeleteSavedView(_) => 57,
        ProjectChange::SaveAsCombination(_) => 58,
        ProjectChange::CreateFloorPlanView(_) => 59,
        ProjectChange::CreateStair(_) => 60,
        ProjectChange::EditWalkingLine(_) => 61,
    }
}

const VARIANTS: usize = 62;

#[test]
fn every_variant_is_described() {
    let described = described_changes();
    for number in 0..VARIANTS {
        assert!(
            described
                .iter()
                .any(|(change, ..)| variant(change) == number),
            "variant {number} of ProjectChange has no described change"
        );
    }
}

#[test]
fn each_change_has_the_title_and_failure_of_its_command() {
    for (change, title, failure, _) in described_changes() {
        let description = change.describe();
        assert_eq!(description.title(), title, "{change:?}");
        assert_eq!(description.failure(), failure, "{change:?}");
    }
}

#[test]
fn the_locks_leave_alone_only_changes_that_reach_no_3d_object_in_the_model() {
    for (change, _, _, exempt) in described_changes() {
        assert_eq!(change.describe().exempt_from_locks(), exempt, "{change:?}");
    }
}
