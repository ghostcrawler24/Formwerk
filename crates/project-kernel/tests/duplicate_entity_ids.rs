use std::path::Path;

use project_kernel::{
    CadAttributeKind, DerivedOutputKind, DerivedOutputMetadata, EntityKind, ValidationReport,
    ValidationSeverity, ValidationStatus, derive_project_outputs, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FIRST_HOST: &str = r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"First host","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"axis":[[0,0,0],[8,0,0]]},"parameters":{"height":4,"thickness":0.5}}"#;
const LAST_HOST: &str = r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"Last host","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"axis":[[20,0,0],[21,0,0]]},"parameters":{"height":1,"thickness":2}}"#;
const OPENING: &str = r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":3,"width":2,"height":2},"sillHeight":1}}"#;
const HOST_VIEW: &str = r#"{"id":"view-duplicate-host","recordSchemaVersion":1,"type":"view","viewType":"plan","dependencies":{"objectRefs":["window-001","wall-001","wall-001"]},"display":{"style":"hiddenLine"}}"#;

fn duplicate_host_fixture(last_host: &str) -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write("objects/a/wall-001.json", FIRST_HOST);
    fixture.write("objects/wall-001/object.json", last_host);
    fixture.write("objects/wall-001/window-001.json", OPENING);
    fixture.write("views/view-duplicate-host/view.json", HOST_VIEW);
    fixture
}

fn diagnostic_tuples(
    report: &ValidationReport,
) -> Vec<(ValidationSeverity, Option<&Path>, Option<&str>, &str)> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.path(),
                diagnostic.project_entity_id(),
                diagnostic.message(),
            )
        })
        .collect()
}

fn metadata_tuple(metadata: &DerivedOutputMetadata) -> (&str, DerivedOutputKind, &str, &str, &str) {
    (
        metadata.project_entity_id(),
        metadata.output_kind(),
        metadata.input_hash(),
        metadata.generator_version(),
        metadata.cache_key(),
    )
}

#[test]
fn duplicate_objects_retain_every_projection_but_index_the_last_and_report_each_predecessor() {
    let fixture = ProjectFixture::new();
    // The Project is indexed before other kinds but sorts after them by ID.
    fixture.write("project.json", r#"{"id":"z-project","recordSchemaVersion":1,"type":"formwerkProject","name":"Late-sorting project"}"#);
    // Write in reverse discovery order. Three occurrences distinguish the
    // immediately preceding record from the original record in diagnostics.
    fixture.write("objects/wall-001/object.json", LAST_HOST);
    fixture.write("objects/m/wall-001.json", r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"Middle host","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"axis":[[10,0,0],[14,0,0]]},"parameters":{"height":3,"thickness":1}}"#);
    fixture.write("objects/a/wall-001.json", FIRST_HOST);
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(
        snapshot
            .objects()
            .iter()
            .map(|object| (object.id(), object.name(), object.record_path()))
            .collect::<Vec<_>>(),
        [
            (
                "wall-001",
                Some("First host"),
                Path::new("objects/a/wall-001.json")
            ),
            (
                "wall-001",
                Some("Middle host"),
                Path::new("objects/m/wall-001.json")
            ),
            (
                "wall-001",
                Some("Last host"),
                Path::new("objects/wall-001/object.json")
            ),
        ]
    );
    assert_eq!(
        snapshot
            .index()
            .entities()
            .map(|entry| (entry.id(), entry.kind(), entry.record_path()))
            .collect::<Vec<_>>(),
        [
            (
                "layer-001",
                EntityKind::CadAttribute(CadAttributeKind::Layer),
                Path::new("cad/layers.json")
            ),
            (
                "storey-ground",
                EntityKind::Storey,
                Path::new("storeys.json")
            ),
            (
                "wall-001",
                EntityKind::Object3d,
                Path::new("objects/wall-001/object.json")
            ),
            ("z-project", EntityKind::Project, Path::new("project.json")),
        ]
    );
    let winner = snapshot.index().entity("wall-001").unwrap();
    assert_eq!(
        winner.record_path(),
        Path::new("objects/wall-001/object.json")
    );
    assert_eq!(winner.storey_references(), &["storey-ground"]);
    assert_eq!(winner.host_reference(), None);
    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    use ValidationSeverity::Error;
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                Error,
                Some(Path::new("objects/m/wall-001.json")),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/a/wall-001.json"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/m/wall-001.json"
            ),
        ]
    );
}

/// Every rule that looks a 3D Object or a CAD Attribute up by its ID meets duplicate IDs here:
/// the diagnostics and their order are those of the walk through the lists before the index of
/// the snapshot (#495).
#[test]
fn duplicate_walls_openings_and_cad_attributes_keep_their_diagnostics_in_order() {
    let fixture = duplicate_host_fixture(LAST_HOST);
    fixture.write(
        "cad/layers.json",
        r#"{"recordSchemaVersion":1,"entries":[{"id":"layer-001","name":"Wand","visible":true},{"id":"layer-001","name":"Decke","visible":true}]}"#,
    );
    // `window-001` twice, and `window-002` at the same place in the same wall.
    fixture.write("objects/b/window-001.json", OPENING);
    fixture.write(
        "objects/wall-001/window-002.json",
        OPENING.replace("window-001", "window-002"),
    );
    // Connected to the wall `wall-001`, whose last record is not connected back, and to none.
    fixture.write(
        "objects/wall-002/object.json",
        FIRST_HOST
            .replace("wall-001", "wall-002")
            .replace(
                r#""baseStorey":"storey-ground""#,
                r#""baseStorey":"storey-ground","connections":{"start":[{"wallRef":"wall-001","end":"start"}],"end":[{"wallRef":"wall-009","end":"start"}]}"#,
            )
            .replace(
                r#""thickness":0.5"#,
                r#""thickness":0.5,"materialRef":"layer-001""#,
            ),
    );
    let report = validate_project(&load_project(fixture.path()).unwrap());
    let diagnostics: Vec<_> = diagnostic_tuples(&report)
        .into_iter()
        .map(|(_, path, id, message)| (path.and_then(Path::to_str), id, message))
        .collect();
    let wall_002 = Some("objects/wall-002/object.json");
    assert_eq!(
        diagnostics,
        [
            (
                Some("objects/b/window-001.json"),
                Some("window-001"),
                "subblock window-001 must lie in the folder of its topmost Block wall-001: objects/wall-001/window-001.json, not objects/b/window-001.json"
            ),
            (
                Some("objects/b/window-001.json"),
                Some("window-001"),
                "window opening window-001 does not touch its host wall wall-001"
            ),
            (
                Some("objects/wall-001/window-001.json"),
                Some("window-001"),
                "window opening window-001 does not touch its host wall wall-001"
            ),
            (
                Some("objects/wall-001/window-002.json"),
                Some("window-002"),
                "window opening window-002 does not touch its host wall wall-001"
            ),
            (
                Some("objects/wall-001/window-002.json"),
                Some("window-002"),
                "window opening window-002 overlaps window opening window-001"
            ),
            (
                Some("objects/wall-001/window-002.json"),
                Some("window-002"),
                "window opening window-002 overlaps window opening window-001"
            ),
            (
                wall_002,
                Some("wall-002"),
                "wall wall-002 parameters.materialRef references missing Building Material layer-001"
            ),
            (
                wall_002,
                Some("wall-002"),
                "wall wall-002 is connected at its start to the start of wall wall-001, which is not connected back"
            ),
            (
                wall_002,
                Some("wall-002"),
                "wall wall-002 is connected at its end to missing wall wall-009"
            ),
            (
                Some("objects/wall-001/object.json"),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/a/wall-001.json"
            ),
            (
                Some("objects/wall-001/window-001.json"),
                Some("window-001"),
                "Project Entity ID window-001 is already used by objects/b/window-001.json"
            ),
            (
                Some("cad/layers.json"),
                Some("layer-001"),
                "Project Entity ID layer-001 is already used by cad/layers.json"
            ),
        ]
    );
}

#[test]
fn cross_kind_duplicates_follow_kind_precedence_even_when_record_paths_sort_differently() {
    let fixture = ProjectFixture::new();
    use EntityKind::{AnnotationObject, Asset, Object3d, Project, Storey, View, ViewOverride};
    // Observe every successive winner, so retaining only the final override
    // cannot hide a precedence change between earlier kinds.
    for (kind, path, text) in [
        (
            Project,
            "project.json",
            r#"{"id":"shared","recordSchemaVersion":1,"type":"formwerkProject","name":"Shared project"}"#,
        ),
        (
            Storey,
            "storeys.json",
            r#"{"id":"collection-evidence","recordSchemaVersion":1,"type":"storeyCollection","storeys":[{"id":"storey-ground","name":"Ground","elevation":0},{"id":"shared","name":"Shared Storey","elevation":7}]}"#,
        ),
        (
            Asset,
            "assets/shared/asset.json",
            r#"{"id":"shared","recordSchemaVersion":1,"type":"importedAsset","name":"Shared asset"}"#,
        ),
        (
            Object3d,
            "objects/shared/object.json",
            r#"{"id":"shared","recordSchemaVersion":1,"type":"slab","role":"block","name":"Shared slab","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"parameters":{"thickness":0.2}}"#,
        ),
        (
            View,
            "views/shared/view.json",
            r#"{"id":"shared","recordSchemaVersion":1,"type":"view","viewType":"plan","name":"Shared view","dependencies":{"objectRefs":["wall-001"]}}"#,
        ),
        (
            AnnotationObject,
            "views/shared/annotations/shared.json",
            r#"{"id":"shared","recordSchemaVersion":1,"type":"annotationObject","annotationType":"text","references":{"viewRef":"shared","relatedObjectRef":"wall-001"}}"#,
        ),
        (
            ViewOverride,
            "views/shared/overrides/shared.json",
            r#"{"id":"shared","recordSchemaVersion":1,"type":"viewOverride","overrideType":"graphical","references":{"viewRef":"shared","relatedObjectRef":"wall-001"}}"#,
        ),
    ] {
        fixture.write(path, text);
        let snapshot = load_project(fixture.path()).unwrap();
        let winner = snapshot.index().entity("shared").unwrap();
        assert_eq!(
            (winner.kind(), winner.record_path()),
            (kind, Path::new(path))
        );
        assert_eq!(
            snapshot
                .index()
                .entities()
                .map(|entry| (entry.id(), entry.kind()))
                .collect::<Vec<_>>(),
            [
                (
                    "layer-001",
                    EntityKind::CadAttribute(CadAttributeKind::Layer)
                ),
                ("shared", kind),
                ("storey-ground", Storey),
                ("wall-001", Object3d)
            ]
        );
        assert_eq!(
            winner.storey_references(),
            if kind == Object3d {
                &["storey-ground"][..]
            } else {
                &[]
            }
        );
        assert_eq!(
            winner.view_reference(),
            if matches!(kind, AnnotationObject | ViewOverride) {
                Some("shared")
            } else {
                None
            }
        );
        assert_eq!(
            winner.dependency_references(),
            if matches!(kind, View | AnnotationObject | ViewOverride) {
                &["wall-001"][..]
            } else {
                &[]
            }
        );
        assert_eq!(winner.host_reference(), None);
        assert!(winner.asset_references().is_empty());
    }

    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(snapshot.project_metadata().unwrap().id(), "shared");
    assert_eq!(
        snapshot.project_metadata().unwrap().name(),
        "Shared project"
    );
    assert_eq!(
        snapshot
            .storeys()
            .iter()
            .map(|storey| (storey.id(), storey.name(), storey.elevation()))
            .collect::<Vec<_>>(),
        [
            ("storey-ground", "Ground", 0.0),
            ("shared", "Shared Storey", 7.0)
        ]
    );
    assert_eq!(
        snapshot
            .assets()
            .iter()
            .map(|asset| (asset.id(), asset.name()))
            .collect::<Vec<_>>(),
        [("shared", Some("Shared asset"))]
    );
    assert_eq!(
        snapshot
            .objects()
            .iter()
            .map(|object| (object.id(), object.object_type()))
            .collect::<Vec<_>>(),
        [("shared", "slab"), ("wall-001", "wall")]
    );
    assert_eq!(
        snapshot
            .views()
            .iter()
            .map(|view| (view.id(), view.name()))
            .collect::<Vec<_>>(),
        [("shared", Some("Shared view"))]
    );
    assert_eq!(
        snapshot
            .annotation_objects()
            .iter()
            .map(|annotation| (annotation.id(), annotation.annotation_type()))
            .collect::<Vec<_>>(),
        [("shared", "text")]
    );
    assert_eq!(
        snapshot
            .view_overrides()
            .iter()
            .map(|view_override| (view_override.id(), view_override.override_type()))
            .collect::<Vec<_>>(),
        [("shared", "graphical")]
    );

    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    use ValidationSeverity::Error;
    // The shared Storey has lost its index entry. The one surviving entry at
    // storeys.json supplies the diagnostic ID, even for a different Storey's error.
    // Losing single-entity records instead fall back to their raw top-level ID.
    assert_eq!(
        diagnostic_tuples(&report),
        [
            // The slab is named `shared` on purpose, which is no `slab-` ID (#356).
            (
                Error,
                Some(Path::new("objects/shared/object.json")),
                Some("shared"),
                "3D Object id shared must begin with slab- like every slab"
            ),
            // It has no hyphen either, which is no Main ID form (#457).
            (
                Error,
                Some(Path::new("objects/shared/object.json")),
                Some("shared"),
                "3D Object id shared is neither a Main ID like wall-001 nor a Branch ID like wall~DV-7f3k9q"
            ),
            // Storeys have their ID form checked as well (#453).
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("storey-ground"),
                "Storey id shared is neither a Main ID like wall-001 nor a Branch ID like wall~DV-7f3k9q"
            ),
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("storey-ground"),
                "Project Entity ID shared is already used by project.json"
            ),
            (
                Error,
                Some(Path::new("assets/shared/asset.json")),
                Some("shared"),
                "Project Entity ID shared is already used by storeys.json"
            ),
            (
                Error,
                Some(Path::new("objects/shared/object.json")),
                Some("shared"),
                "Project Entity ID shared is already used by assets/shared/asset.json"
            ),
            (
                Error,
                Some(Path::new("views/shared/view.json")),
                Some("shared"),
                "Project Entity ID shared is already used by objects/shared/object.json"
            ),
            (
                Error,
                Some(Path::new("views/shared/annotations/shared.json")),
                Some("shared"),
                "Project Entity ID shared is already used by views/shared/view.json"
            ),
            (
                Error,
                Some(Path::new("views/shared/overrides/shared.json")),
                Some("shared"),
                "Project Entity ID shared is already used by views/shared/annotations/shared.json"
            ),
        ]
    );
}

#[test]
fn duplicate_storey_diagnostics_use_unique_index_attribution_then_raw_id_fallback() {
    for (case, add_asset, survivors, raw_id, expected_id) in [
        (
            "duplicates collapse to one index entry",
            false,
            0,
            Some("collection-evidence"),
            Some("shared"),
        ),
        (
            "no surviving entry falls back to raw ID",
            true,
            0,
            Some("collection-evidence"),
            Some("collection-evidence"),
        ),
        ("no surviving entry and no raw ID", true, 0, None, None),
        (
            "one surviving entry overrides raw ID",
            true,
            1,
            Some("collection-evidence"),
            Some("survivor-0"),
        ),
        (
            "ambiguous entries fall back to raw ID",
            true,
            2,
            Some("collection-evidence"),
            Some("collection-evidence"),
        ),
        ("ambiguous entries and no raw ID", true, 2, None, None),
    ] {
        let fixture = ProjectFixture::new();
        fixture.write(
            "objects/wall-001/object.json",
            FIRST_HOST.replace("storey-ground", "shared"),
        );
        let mut storeys = serde_json::json!({
            "recordSchemaVersion": 1, "type": "storeyCollection",
            "storeys": [
                {"id":"shared", "name":"First Storey", "elevation":0},
                {"id":"shared", "name":"Last Storey", "elevation":9}
            ]
        });
        if let Some(id) = raw_id {
            storeys["id"] = id.into();
        }
        for number in 0..survivors {
            storeys["storeys"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({
                    "id": format!("survivor-{number}"),
                    "name": format!("Survivor {number}"),
                    "elevation": 12 + 3 * number
                }));
        }
        fixture.write("storeys.json", storeys.to_string());
        if add_asset {
            fixture.write(
                "assets/shared/asset.json",
                r#"{"id":"shared","recordSchemaVersion":1,"type":"importedAsset"}"#,
            );
        }
        let snapshot = load_project(fixture.path()).unwrap();
        assert_eq!(snapshot.storeys().len(), 2 + survivors, "{case}");
        assert_eq!(
            snapshot.storeys()[..2]
                .iter()
                .map(|storey| (
                    storey.id(),
                    storey.name(),
                    storey.elevation(),
                    storey.record_path()
                ))
                .collect::<Vec<_>>(),
            [
                ("shared", "First Storey", 0.0, Path::new("storeys.json")),
                ("shared", "Last Storey", 9.0, Path::new("storeys.json")),
            ],
            "{case}"
        );
        let winner = snapshot.index().entity("shared").unwrap();
        assert_eq!(
            (winner.kind(), winner.record_path()),
            if add_asset {
                (EntityKind::Asset, Path::new("assets/shared/asset.json"))
            } else {
                (EntityKind::Storey, Path::new("storeys.json"))
            },
            "{case}"
        );
        assert!(snapshot.index().entity("collection-evidence").is_none());
        let report = validate_project(&snapshot);
        assert_eq!(report.status(), ValidationStatus::Invalid, "{case}");
        use ValidationSeverity::Error;
        let mut expected = vec![(
            Error,
            Some(Path::new("storeys.json")),
            expected_id,
            "Project Entity ID shared is already used by storeys.json",
        )];
        if add_asset {
            expected.push((
                Error,
                Some(Path::new("assets/shared/asset.json")),
                Some("shared"),
                "Project Entity ID shared is already used by storeys.json",
            ));
        }
        // `shared` is no ID form either (#453); that is not what this test is about.
        let duplicates = diagnostic_tuples(&report)
            .into_iter()
            .filter(|(_, _, _, message)| !message.contains("is neither a Main ID"))
            .collect::<Vec<_>>();
        assert_eq!(duplicates, expected, "{case}");
    }
}

#[test]
fn hosted_bounds_use_first_duplicate_geometry_while_validation_uses_last_duplicate_geometry() {
    let fixture = duplicate_host_fixture(LAST_HOST);
    let snapshot = load_project(fixture.path()).unwrap();
    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    use ValidationSeverity::Error;
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-001.json")),
                Some("window-001"),
                "window opening window-001 does not touch its host wall wall-001"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/a/wall-001.json"
            ),
        ]
    );
    let outputs = derive_project_outputs(&snapshot);
    assert_eq!(
        outputs
            .bounding_geometry()
            .iter()
            .map(|bounds| (
                bounds.entity_id(),
                bounds.object_type(),
                *bounds.bounding_box().min(),
                *bounds.bounding_box().max()
            ))
            .collect::<Vec<_>>(),
        [
            ("wall-001", "wall", [0.0, -0.25, 0.0], [8.0, 0.25, 4.0]),
            ("wall-001", "wall", [20.0, -1.0, 0.0], [21.0, 1.0, 1.0]),
            ("window-001", "window", [2.0, -0.25, 1.0], [4.0, 0.25, 3.0]),
        ]
    );
    assert_eq!(
        outputs
            .quantity_summaries()
            .iter()
            .map(|summary| (
                summary.entity_id(),
                summary.object_type(),
                summary
                    .quantities()
                    .iter()
                    .map(|(name, value)| (name.as_str(), *value))
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>(),
        [
            (
                "wall-001",
                "wall",
                vec![
                    ("count", 1.0),
                    ("grossSideArea", 32.0),
                    ("height", 4.0),
                    ("length", 8.0),
                    ("thickness", 0.5),
                    ("volume", 16.0)
                ]
            ),
            (
                "wall-001",
                "wall",
                vec![
                    ("count", 1.0),
                    ("grossSideArea", 1.0),
                    ("height", 1.0),
                    ("length", 1.0),
                    ("thickness", 2.0),
                    ("volume", 2.0)
                ]
            ),
            (
                "window-001",
                "window",
                vec![
                    ("count", 1.0),
                    ("frameHeight", 1.98),
                    ("frameShare", 0.1536),
                    ("frameWidth", 1.98),
                    ("glassArea", 3.3856),
                    ("height", 2.0),
                    ("hostCount", 1.0),
                    ("openingArea", 4.0),
                    ("revealAreaExterior", 2.0),
                    ("revealAreaInterior", 2.0),
                    ("roughArea", 4.0),
                    ("roughHeight", 2.0),
                    ("roughWidth", 2.0),
                    ("width", 2.0)
                ]
            ),
        ]
    );
    assert_eq!(outputs.generated_view_geometry().len(), 1);
    let view = &outputs.generated_view_geometry()[0];
    assert_eq!(view.entity_id(), "view-duplicate-host");
    assert_eq!(view.view_type(), "plan");
    assert_eq!(view.display_style(), Some("hiddenLine"));
    assert_eq!(view.object_references(), &["window-001", "wall-001"]);
    assert_eq!(view.projected_object_count(), 2);
    // Golden metadata captured from the unchanged public derivation API for
    // these exact fixture bytes. In particular, the opening and View hashes
    // include the first host record, despite the last host winning validation.
    // The hash of the window also holds the Storey of that host (#549).
    use DerivedOutputKind::{GeneratedViewGeometry, ObjectBoundingGeometry, QuantitySummary};
    assert_eq!(
        outputs
            .bounding_geometry()
            .iter()
            .map(|output| metadata_tuple(output.metadata()))
            .collect::<Vec<_>>(),
        [
            (
                "wall-001",
                ObjectBoundingGeometry,
                "6f5ef9528100baf0",
                "project-kernel-derived-outputs-v4",
                "wall-001:object-bounds:project-kernel-derived-outputs-v4:6f5ef9528100baf0"
            ),
            (
                "wall-001",
                ObjectBoundingGeometry,
                "e788bde32bd915ed",
                "project-kernel-derived-outputs-v4",
                "wall-001:object-bounds:project-kernel-derived-outputs-v4:e788bde32bd915ed"
            ),
            (
                "window-001",
                ObjectBoundingGeometry,
                "4c78a82f5a276207",
                "project-kernel-derived-outputs-v4",
                "window-001:object-bounds:project-kernel-derived-outputs-v4:4c78a82f5a276207"
            ),
        ]
    );
    assert_eq!(
        outputs
            .quantity_summaries()
            .iter()
            .map(|output| metadata_tuple(output.metadata()))
            .collect::<Vec<_>>(),
        [
            (
                "wall-001",
                QuantitySummary,
                "6f5ef9528100baf0",
                "project-kernel-derived-outputs-v4",
                "wall-001:quantity-summary:project-kernel-derived-outputs-v4:6f5ef9528100baf0"
            ),
            (
                "wall-001",
                QuantitySummary,
                "e788bde32bd915ed",
                "project-kernel-derived-outputs-v4",
                "wall-001:quantity-summary:project-kernel-derived-outputs-v4:e788bde32bd915ed"
            ),
            (
                "window-001",
                QuantitySummary,
                "4c78a82f5a276207",
                "project-kernel-derived-outputs-v4",
                "window-001:quantity-summary:project-kernel-derived-outputs-v4:4c78a82f5a276207"
            ),
        ]
    );
    assert_eq!(
        metadata_tuple(view.metadata()),
        (
            "view-duplicate-host",
            GeneratedViewGeometry,
            "004cd6902846ce83",
            "project-kernel-derived-outputs-v4",
            "view-duplicate-host:generated-view-geometry:project-kernel-derived-outputs-v4:004cd6902846ce83"
        )
    );
}

#[test]
fn role_of_the_last_duplicate_is_an_error_without_stopping_first_host_derivation() {
    let fixture = duplicate_host_fixture(LAST_HOST);
    let before = derive_project_outputs(&load_project(fixture.path()).unwrap());
    fixture.write(
        "objects/wall-001/object.json",
        LAST_HOST.replace("\"role\":\"block\"", "\"role\":\"subblock\""),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(
        snapshot
            .objects()
            .iter()
            .map(|object| (object.id(), object.role()))
            .collect::<Vec<_>>(),
        [
            ("wall-001", "block"),
            ("wall-001", "subblock"),
            ("window-001", "subblock")
        ]
    );
    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    use ValidationSeverity::Error;
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "wall objects must use role block"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "subblock wall-001 must declare references.hostRef"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/window-001.json")),
                Some("window-001"),
                "window opening window-001 does not touch its host wall wall-001"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/a/wall-001.json"
            ),
        ]
    );
    let outputs = derive_project_outputs(&snapshot);
    assert_eq!(outputs.bounding_geometry().len(), 3);
    assert_eq!(outputs.quantity_summaries().len(), 3);
    // These public values include metadata: changing the losing derivation
    // candidate's role affects neither the opening nor the View's input.
    for index in [0, 2] {
        assert_eq!(
            outputs.bounding_geometry()[index],
            before.bounding_geometry()[index]
        );
        assert_eq!(
            outputs.quantity_summaries()[index],
            before.quantity_summaries()[index]
        );
    }
    assert_eq!(
        outputs.generated_view_geometry(),
        before.generated_view_geometry()
    );
    assert_eq!(
        outputs.bounding_geometry()[2].bounding_box().min(),
        &[2.0, -0.25, 1.0]
    );
    assert_eq!(
        outputs.bounding_geometry()[2].bounding_box().max(),
        &[4.0, 0.25, 3.0]
    );
    assert_eq!(
        outputs.quantity_summaries()[2].quantity("hostCount"),
        Some(1.0)
    );
    assert_eq!(
        outputs.quantity_summaries()[2].quantity("openingArea"),
        Some(4.0)
    );
}

#[test]
fn cross_kind_host_collision_changes_index_based_quantity_but_preserves_object_based_lookups() {
    let fixture = duplicate_host_fixture(LAST_HOST);
    let before = derive_project_outputs(&load_project(fixture.path()).unwrap());
    fixture.write(
        "views/wall-001/view.json",
        HOST_VIEW.replace("view-duplicate-host", "wall-001"),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let winner = snapshot.index().entity("wall-001").unwrap();
    assert_eq!(
        (winner.kind(), winner.record_path()),
        (EntityKind::View, Path::new("views/wall-001/view.json"))
    );
    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    use ValidationSeverity::Error;
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-001.json")),
                Some("window-001"),
                "window opening window-001 does not touch its host wall wall-001"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/a/wall-001.json"
            ),
            (
                Error,
                Some(Path::new("views/wall-001/view.json")),
                Some("wall-001"),
                "Project Entity ID wall-001 is already used by objects/wall-001/object.json"
            ),
        ]
    );
    let outputs = derive_project_outputs(&snapshot);
    assert_eq!(outputs.bounding_geometry(), before.bounding_geometry());
    assert_eq!(
        outputs.bounding_geometry()[2].bounding_box().min(),
        &[2.0, -0.25, 1.0]
    );
    assert_eq!(
        outputs.bounding_geometry()[2].bounding_box().max(),
        &[4.0, 0.25, 3.0]
    );
    assert_eq!(outputs.quantity_summaries().len(), 3);
    assert_eq!(
        outputs.quantity_summaries()[..2],
        before.quantity_summaries()[..2]
    );
    let opening = &outputs.quantity_summaries()[2];
    assert_eq!(
        (opening.entity_id(), opening.object_type()),
        ("window-001", "window")
    );
    assert_eq!(
        opening
            .quantities()
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect::<Vec<_>>(),
        [
            ("count", 1.0),
            ("frameHeight", 1.98),
            ("frameShare", 0.1536),
            ("frameWidth", 1.98),
            ("glassArea", 3.3856),
            ("height", 2.0),
            ("hostCount", 0.0),
            ("openingArea", 4.0),
            ("revealAreaExterior", 2.0),
            ("revealAreaInterior", 2.0),
            ("roughArea", 4.0),
            ("roughHeight", 2.0),
            ("roughWidth", 2.0),
            ("width", 2.0)
        ]
    );
    // Current metadata still selects the first object host; the changed global
    // index kind changes hostCount without changing this exposed cache key.
    assert_eq!(
        opening.metadata(),
        before.quantity_summaries()[2].metadata()
    );
    assert_eq!(outputs.generated_view_geometry().len(), 2);
    assert_eq!(
        outputs.generated_view_geometry()[0],
        before.generated_view_geometry()[0]
    );
    let view = &outputs.generated_view_geometry()[1];
    assert_eq!(view.entity_id(), "wall-001");
    assert_eq!(view.view_type(), "plan");
    assert_eq!(view.display_style(), Some("hiddenLine"));
    assert_eq!(view.object_references(), &["window-001", "wall-001"]);
    assert_eq!(view.projected_object_count(), 2);
    assert_eq!(
        metadata_tuple(view.metadata()),
        (
            "wall-001",
            DerivedOutputKind::GeneratedViewGeometry,
            "e031eae468c52f79",
            "project-kernel-derived-outputs-v4",
            "wall-001:generated-view-geometry:project-kernel-derived-outputs-v4:e031eae468c52f79"
        )
    );
}
