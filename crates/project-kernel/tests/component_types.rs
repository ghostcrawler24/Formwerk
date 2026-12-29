//! Typen mit Überschreibung for every Component Kind whose module registers types (#550, ADR
//! 0015): a value resolves from the component before its type before the standard value. At
//! Seam A (ADR 0001), through the registry.

use std::collections::BTreeSet;

use project_kernel::{
    CadAttributeKind, ComponentKind, ParameterValue, ValueOrigin, component_module, load_project,
    object_parameters, parameter_origins,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A Component Kind with types: the kind of its types, and a length of them with its standard
/// value.
struct Typed {
    component: ComponentKind,
    types: CadAttributeKind,
    /// The object and the field below `parameters` of the length, e.g. `frame.width`.
    length: [&'static str; 2],
    standard: f64,
}

fn typed_kinds() -> [Typed; 2] {
    [
        Typed {
            component: ComponentKind::Window,
            types: CadAttributeKind::WindowType,
            length: ["frame", "width"],
            standard: 0.07,
        },
        Typed {
            component: ComponentKind::Door,
            types: CadAttributeKind::DoorType,
            length: ["leaf", "thickness"],
            standard: 0.04,
        },
    ]
}

#[test]
fn the_module_of_each_kind_with_types_registers_the_kind_of_its_types() {
    for kind in ComponentKind::KNOWN {
        let types = component_module(&kind)
            .expect("a known kind has a module")
            .types()
            .map(|types| types.kind());
        let expected = typed_kinds()
            .into_iter()
            .find(|typed| typed.component == kind)
            .map(|typed| typed.types);
        assert_eq!(types, expected, "{kind:?}");
    }
}

#[test]
fn a_value_comes_from_the_component_before_its_type_before_the_standard() {
    for typed in typed_kinds() {
        let kind = typed.component.record_text();
        let [object, field] = typed.length;
        let key = format!("{object}.{field}");
        let fixture = ProjectFixture::empty_project();
        // One with the value itself, one that takes it from its type, one whose type lacks it
        // and one without a type.
        let types = json!({
            "recordSchemaVersion": 1,
            "entries": [
                { "id": "type-with", "code": "X01", "name": "Mit",
                  "values": { object: { field: 0.055 } } },
                { "id": "type-without", "code": "X02", "name": "Ohne", "values": {} }
            ]
        });
        fixture.write(typed.types.record_path(), types.to_string());
        for (number, own, type_ref) in [
            (1, Some(0.045), Some("type-with")),
            (2, None, Some("type-with")),
            (3, None, Some("type-without")),
            (4, None, None),
        ] {
            let mut record = json!({
                "id": format!("{kind}-00{number}"),
                "recordSchemaVersion": 1,
                "type": kind,
                "role": "subblock",
                "name": kind,
                "references": { "hostRef": "wall-001" },
                "placement": { "coordinateFrame": "host" },
                "parameters": {
                    "opening": { "centerDistanceAlongHost": 1.0, "width": 1.0, "height": 1.0 }
                }
            });
            if let Some(own) = own {
                record["parameters"][object] = json!({ field: own });
            }
            if let Some(type_ref) = type_ref {
                record["references"]["typeRef"] = json!(type_ref);
            }
            fixture.write(
                &format!("objects/wall-001/{kind}-00{number}.json"),
                record.to_string(),
            );
        }

        let snapshot = load_project(fixture.path()).unwrap();
        let module = component_module(&typed.component).unwrap();
        let read = |number: usize| {
            let id = format!("{kind}-00{number}");
            let object = snapshot
                .objects()
                .iter()
                .find(|object| object.id() == id)
                .unwrap_or_else(|| panic!("{id} is loaded"));
            let json = snapshot
                .record(object.record_path())
                .unwrap()
                .json()
                .unwrap();
            module.read(&snapshot, json, &key)
        };
        let number = |value| Some(ParameterValue::Number(value));
        assert_eq!(read(1), number(0.045), "{kind}: its own value");
        assert_eq!(read(2), number(0.055), "{kind}: the value of its type");
        assert_eq!(read(3), number(typed.standard), "{kind}: the type lacks it");
        assert_eq!(read(4), number(typed.standard), "{kind}: without a type");

        let origin = |id: usize| {
            parameter_origins(&snapshot, &format!("{kind}-00{id}"))
                .unwrap()
                .into_iter()
                .find(|(origin_key, _)| *origin_key == key)
                .map(|(_, origin)| origin)
        };
        assert_eq!(origin(1), Some(ValueOrigin::Override), "{kind}");
        assert_eq!(origin(2), Some(ValueOrigin::Type), "{kind}");
        assert_eq!(origin(4), None, "{kind}");
        assert!(object_parameters(&snapshot, &format!("{kind}-001")).is_ok());
    }
}

#[test]
fn no_two_kinds_share_a_kind_of_types() {
    let types: Vec<String> = ComponentKind::KNOWN
        .iter()
        .filter_map(|kind| component_module(kind)?.types())
        .map(|types| format!("{:?}", types.kind()))
        .collect();
    assert_eq!(types.iter().collect::<BTreeSet<_>>().len(), types.len());
}
