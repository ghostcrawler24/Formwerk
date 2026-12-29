//! The Werkzeug-Muster (rule *Werkzeug-Muster* in `docs/plan.md`, #560) at Seam A (ADR 0001):
//! the module of every Component Kind with a tool has a parameter list, Kennwerte, values for
//! criteria and quantities. The checker knows no kind by name; the kinds come from the Tool
//! Registry of the UI. Names of faces and `describe_type` are checked in the test of the same
//! name of the orchestrator, the parts of the UI in `app/tests/tool-pattern.test.tsx`. Here too:
//! the files the recipe for a new tool (`docs/agents/neues-werkzeug.md`) names exist.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use project_kernel::{
    ComponentKind, ComponentModule, ComponentTypes, CriteriaValues, DerivedModel,
    ParameterDefinition, ProjectSnapshot, component_module, load_project,
};
use serde_json::Value;

#[path = "../../../tests/support/drawn_kinds.rs"]
mod drawn_kinds;
use drawn_kinds::{component_in_fixtures, drawn_kinds, repository};

/// A part of the Werkzeug-Muster that the module of a kind has.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    ParameterList,
    KeyValues,
    Criteria,
    Quantities,
}

impl Part {
    const ALL: [Part; 4] = [
        Part::ParameterList,
        Part::KeyValues,
        Part::Criteria,
        Part::Quantities,
    ];

    /// What the checker says without it.
    fn missing(self) -> &'static str {
        match self {
            Part::ParameterList => "Parameterliste fehlt",
            Part::KeyValues => "Kennwerte fehlen",
            Part::Criteria => "Werte für Kriterien fehlen",
            Part::Quantities => "Mengen fehlen",
        }
    }
}

/// What `module` lacks of the Werkzeug-Muster for the component `id` of its kind in
/// `snapshot`, a line each with the kind and the part. A kind with types has a value for
/// criteria in them (`typeRef`).
fn missing_parts(
    module: &dyn ComponentModule,
    snapshot: &ProjectSnapshot,
    id: &str,
) -> Vec<String> {
    let json = snapshot
        .first_object(id)
        .and_then(|object| snapshot.record(object.record_path()))
        .and_then(|record| record.json())
        .expect("the record of the component is JSON");
    Part::ALL
        .into_iter()
        .filter(|part| match part {
            Part::ParameterList => module.parameter_list().is_none_or(|list| list.is_empty()),
            Part::KeyValues => module.key_values(snapshot, json).is_empty(),
            Part::Criteria => {
                module.criteria_values(snapshot, json) == CriteriaValues::default()
                    && module.types().is_none()
            }
            Part::Quantities => module
                .quantities(snapshot, json, &DerivedModel::of(snapshot))
                .is_empty(),
        })
        .map(|part| {
            format!(
                "Bauteilart {}: {}",
                module.kind().record_text(),
                part.missing()
            )
        })
        .collect()
}

/// The module `of` rebuilt without the part `without`; what the checker does not ask stays at
/// the defaults.
struct Rebuilt {
    of: &'static dyn ComponentModule,
    without: Part,
}

impl ComponentModule for Rebuilt {
    fn kind(&self) -> ComponentKind {
        self.of.kind()
    }

    fn id_prefix(&self) -> &'static str {
        self.of.id_prefix()
    }

    fn rules(&self) -> &'static [&'static str] {
        self.of.rules()
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        if self.without == Part::ParameterList {
            return None;
        }
        self.of.parameter_list()
    }

    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        if self.without == Part::KeyValues {
            return Vec::new();
        }
        self.of.key_values(snapshot, json)
    }

    fn criteria_values<'j>(
        &self,
        snapshot: &ProjectSnapshot,
        json: &'j Value,
    ) -> CriteriaValues<'j> {
        if self.without == Part::Criteria {
            return CriteriaValues::default();
        }
        self.of.criteria_values(snapshot, json)
    }

    fn types(&self) -> Option<&'static ComponentTypes> {
        if self.without == Part::Criteria {
            return None;
        }
        self.of.types()
    }

    fn quantities(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        if self.without == Part::Quantities {
            return BTreeMap::new();
        }
        self.of.quantities(snapshot, json, derived)
    }
}

/// The module of `kind`, and a component of it in the fixtures.
fn example(kind: &ComponentKind) -> (&'static dyn ComponentModule, ProjectSnapshot, String) {
    let module = component_module(kind).expect("a known kind has a module");
    let (project, id) = component_in_fixtures(kind);
    let snapshot = load_project(repository().join("fixtures").join(project))
        .expect("a valid fixture should load");
    (module, snapshot, id)
}

#[test]
fn the_module_of_every_kind_with_a_tool_has_every_part_of_the_werkzeug_muster() {
    let missing: Vec<String> = drawn_kinds()
        .iter()
        .flat_map(|kind| {
            let (module, snapshot, id) = example(kind);
            missing_parts(module, &snapshot, &id)
        })
        .collect();

    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn a_kind_without_a_part_is_named_with_that_part_alone() {
    let (door, snapshot, id) = example(&ComponentKind::Door);

    for (without, message) in [
        (Part::ParameterList, "Bauteilart door: Parameterliste fehlt"),
        (Part::KeyValues, "Bauteilart door: Kennwerte fehlen"),
        (
            Part::Criteria,
            "Bauteilart door: Werte für Kriterien fehlen",
        ),
        (Part::Quantities, "Bauteilart door: Mengen fehlen"),
    ] {
        let rebuilt = Rebuilt { of: door, without };
        assert_eq!(missing_parts(&rebuilt, &snapshot, &id), [message]);
    }
}

/// The paths of the repository `text` names, a document in `docs/agents/`: a text in backticks
/// with a file extension or a trailing `/` below a folder, and the target of a link; a path with
/// a placeholder (`<art>`) or a pattern, a command and a web address are none. Backticks give
/// paths from the root folder, links from the folder of the document.
fn named_paths(text: &str) -> Vec<String> {
    let is_path = |name: &str| {
        let extensions = ["rs", "ts", "tsx", "md", "json", "toml", "sh"];
        let has_extension = Path::new(name)
            .extension()
            .is_some_and(|extension| extensions.iter().any(|known| extension == *known));
        has_extension || name.ends_with('/')
    };
    let in_backticks = text
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|name| !name.contains([' ', '<', '*', '…']) && is_path(name))
        .map(str::to_string);
    let linked = text
        .split("](")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .filter_map(|(target, _)| target.split('#').next())
        .filter(|target| !target.is_empty() && !target.contains("://"))
        .map(|target| format!("docs/agents/{target}"));
    in_backticks.chain(linked).collect()
}

fn missing_files(text: &str) -> Vec<String> {
    named_paths(text)
        .into_iter()
        .filter(|path| !repository().join(path).exists())
        .collect()
}

#[test]
fn every_file_the_recipe_for_a_new_tool_names_exists() {
    let recipe = fs::read_to_string(repository().join("docs/agents/neues-werkzeug.md"))
        .expect("the recipe should be readable");

    assert!(
        named_paths(&recipe)
            .iter()
            .any(|path| path == "crates/project-kernel/src/component/mod.rs"),
        "the recipe names the registry of the modules"
    );
    assert_eq!(missing_files(&recipe), Vec::<String>::new());
}

#[test]
fn a_file_of_the_recipe_that_does_not_exist_is_named() {
    let recipe = "In `crates/project-kernel/src/gibt_es_nicht.rs` und `docs/plan.md`, siehe \
                  [Regeln](fehlt.md#regeln) und [Ablauf](workflow.md); neu ist \
                  `crates/project-kernel/src/component/<art>/mod.rs`.";

    assert_eq!(
        missing_files(recipe),
        [
            "crates/project-kernel/src/gibt_es_nicht.rs",
            "docs/agents/fehlt.md"
        ]
    );
}
