//! Doku für die KI (#286): the description of a type for the AI and other agents, as
//! Markdown, made from one source only. The fields come from the parameter definitions of
//! the Component Kinds, the CAD Attributes and the Project Settings (key, label, kind, unit,
//! bounds, condition, standard) and from the doc comments of the specta types, as in the
//! schema of `propose_change`; the rules from the module of each Component Kind
//! ([`project_kernel::ComponentModule::rules`]) and the doc comment of each command; the
//! terms from `GLOSSARY.md`, included when building.
//!
//! [`describe`] gives one description, by name, for the tool `describe_type`; [`known_names`]
//! the names it knows. Whoever documents the project elsewhere (an `AGENTS.md`) takes both.

use std::collections::BTreeMap;

use project_kernel::{
    ComponentKind, ParameterBound, ParameterCondition, ParameterDefinition, ParameterKind,
    ParameterSetting, ParameterValue, ProjectSnapshot, component_module, new_cad_attribute_values,
    parameter_list, parameter_record_path, project_settings_parameter_list,
    view_override_parameter_list,
};
use serde_json::Value;

use super::proposal::ProposedChange;
use super::schema::json_schema;
use crate::{CadAttributeKind, StoreyEntry};

/// The glossary of the repository: the terms, each an entry `**Term (Deutsch)**:` with its
/// lines up to the next empty one.
const GLOSSARY: &str = include_str!("../../../../GLOSSARY.md");

/// The name of the Project Settings in `project.json`.
const PROJECT: &str = "project";

/// The name of the Storeys in `storeys.json`.
const STOREYS: &str = "storeys";

/// The name of the Views in `views/`.
const VIEW: &str = "view";

/// The name of the Saved Views in `saved-views/`.
const SAVED_VIEW: &str = "savedView";

/// The name of the View Overrides in `views/<ID>/overrides/`.
const VIEW_OVERRIDE: &str = "viewOverride";

/// What a floor plan View is made of (#595), for `describe_type` and `AGENTS.md`; the term of
/// the glossary follows.
const VIEW_FIELDS: &str = "# `view`: Views

Jedes Geschoss hat genau eine View, seinen Grundriss, in `views/<ID>/view.json`. Formwerk legt sie
mit dem Geschoss an und löscht sie mit ihm; fehlt sie einem Geschoss doch, legt sie der Befehl
`createFloorPlanView` an. Wie eine View gezeichnet wird, steht nicht in ihr, sondern in ihren Saved
Views (`savedView`).

## Felder

- `id`: ID wie `view-001`
- `viewType`: `floorPlan`
- `name`: Text, der Name des Geschosses, solange er nicht geändert wird
- `storeyRef`: ID des Storey, das sie zeigt
";

/// What a Saved View is made of (#595), as [`VIEW_FIELDS`]: each field with the setting of the
/// commands that gives it.
const SAVED_VIEW_FIELDS: &str = "# `savedView`: Saved Views

Eine Saved View zeigt eine View mit eigenen Einstellungen, z. B. „Umbau 1:50“, in
`saved-views/<ID>.json`. Der Befehl `createSavedView` legt eine an, `changeSavedView` ändert ihre
Einstellungen. Sie ändert kein Bauteil; ein Eintrag, den sie nennt, muss im Projekt stehen.

## Felder

- `id`: ID wie `saved-view-001`
- `name`: Text
- `viewRef`: ID der View, die sie zeigt
- `scale`: Maßstab als Nenner, 50 für 1:50, Grenzen: > 0; Einstellung `scale`
- `region`: Ausschnitt mit `center` (`[x, y]`) und `width` in m; ohne ihn die ganze View;
  Einstellung `region`
- `penSetRef`: ID eines Stiftsets (`penSet`); ohne sie gilt das erste; Einstellung `combination`
- `layerCombinationRef`: ID einer Layer-Kombination (`layerCombination`): welche Layer sichtbar
  sind; ohne sie gilt die Sichtbarkeit der Layer im Projekt; Einstellung `combination`
- `renovationFilterRef`: ID eines Umbau-Filters (`renovationFilter`): welche Bauteile nach ihrem
  Umbau-Status (Bestand, Abbruch, Neu) erscheinen und wie; ohne sie gilt der erste, mitgeliefert
  „Alle“ ohne eigene Farben; Einstellung `combination`
- `modelViewOptionsRef`: ID von Modellansichtsoptionen (`modelViewOptions`): wie genau der Plan die
  Bauteile zeichnet; ohne sie gelten die ersten; Einstellung `combination`
- `overrideRuleRefs`: Liste von IDs der Override-Regeln (`overrideRule`), die Bauteile nach
  Kriterien anders zeichnen; bei Widerspruch gewinnt die spätere; Einstellung `overrideRules`
- `display.style`: eins von `hiddenLine` (Standard, mit Flächen und Schraffuren), `wireframe` (nur
  Linien); Einstellung `style`
- `penSet`, `layerCombination`, `renovationFilter`, `modelViewOptions`, `overrideRules`: eigene
  Werte nur für diese Saved View statt des Verweises, mit den Feldern eines solchen Eintrags;
  Einstellung `own` mit `kind` und nur den Werten, die sich ändern (bei `overrideRule` alle Werte
  jeder Regel)
";

/// What a View Override is made of (#596), as [`VIEW_FIELDS`]; the fields of the drawing follow
/// ([`view_override`]).
const VIEW_OVERRIDE_FIELDS: &str = "# `viewOverride`: View Overrides

Ein View Override zeichnet ein Bauteil in einer View anders als in den übrigen, in
`views/<View-ID>/overrides/<ID>.json`. Er gilt in allen Saved Views dieser View und geht vor
Stiftset, Umbau-Filter und Override-Regeln. Der Befehl `setViewOverride` legt ihn an oder ändert
ihn, `resetViewOverrides` entfernt ihn. Je View hat ein Bauteil einen, und nur in der View seines
Geschosses.

Er ändert nur die Darstellung, nie die Geometrie: Lage, Maße und Form gelten in jeder View und
werden am Bauteil selbst geändert. Jedes andere Feld lehnt Formwerk ab. Ein Bauteil, das für die KI
gesperrt ist (AI Access) oder auf einem gesperrten Layer liegt, behält auch seine Darstellung.

## Felder

- `id`: ID wie `override-001`
- `overrideType`: `graphical`
- `references.viewRef`: ID der View
- `references.targetObjectRef`: ID des Bauteils

Unter `parameters`, je nur wenn der View Override sie hat; ohne Wert (`null` in `setViewOverride`)
gilt wieder, was darunter liegt:

";

/// What blocks every command of `propose_change`, beside what its own description says
/// (see [`project_kernel::ChangeDescription`]: none of them is exempt from the locks but
/// [`VIEW_COMMANDS`]).
const BLOCKED_COMMAND: &str = "Formwerk blockiert jeden Befehl, nach dem das Projekt einen \
     Validation Error hat oder der ein Bauteil ändert, das für die KI gesperrt ist (AI Access) \
     oder auf einem gesperrten Layer liegt.";

/// The commands for Views and Saved Views, which change no component: the locks leave them alone,
/// and an error the project has already does not block them.
const VIEW_COMMANDS: [&str; 3] = ["createSavedView", "changeSavedView", "createFloorPlanView"];

/// What blocks each of [`VIEW_COMMANDS`].
const BLOCKED_VIEW_COMMAND: &str = "Formwerk blockiert den Befehl auch, wenn das Projekt danach \
     einen Validation Error hat, den es vorher nicht hatte. Er ändert kein Bauteil: Sperren für \
     die KI (AI Access) und gesperrte Layer betreffen ihn nicht.";

/// The names under which [`describe`] gives [`IDS`], in any case.
const IDS_NAMES: [&str; 2] = ["ids", "branchId"];

/// The two forms of an ID (#462, ADR 0019), for `describe_type` and as the section „IDs“ of
/// `AGENTS.md`.
pub(crate) const IDS: &str = "# IDs

Jede Project Entity hat eine stabile ID in einer von zwei Formen:

- **Main ID** `<Präfix>-NNN`, z. B. `wall-015`: auf `main`, fortlaufend je Präfix über
  `id-counters.json`, nie wiederverwendet.
- **Branch ID** `<Präfix>~<Branch Code>-<Zufall>`, z. B. `wall~DV-7f3k9q`: was in einem Branch
  außer `main` neu entsteht. Der **Branch Code** (z. B. `DV`) steht je Branch in
  `branch-codes.json`; der Zufall sind sechs Zeichen aus `0–9` und `a–z` ohne `i`, `l`, `o`, `u`.
  `id-counters.json` bleibt dabei unberührt.

Kommt ein Objekt mit Branch ID zum ersten Mal nach `main` (Merge, *Auswahl in main übernehmen*),
bekommt es die nächste Main ID: Ordner, `id` und alle Verweise wechseln einmal, die Branch ID
bleibt im Feld `branchId` direkt nach `id` stehen, und die Zuordnung Branch ID → Main ID steht in
den Dateien unter `provenance/merge/` (`mainIds`). Danach ändert sich die ID nur noch in zwei
Fällen: Wurde auf `main` gleichzeitig gearbeitet, rücken die eigenen, noch nicht gepushten Objekte
nach. Und eine Freiform aus einem älteren Projekt, damals ein Objekt (`genericObject`) mit
`parameters.kind` `primitive`, stellt Formwerk beim Öffnen auf die Art `freeform` um: Aus
`generic-001` wird z. B. `freeform-001`, auch das steht in `mainIds`. Texte (Kommentare, Notizen,
Commit-Texte) behalten die alte ID, wie sie geschrieben wurde.

Die KI in Formwerk nimmt in Befehlen, `read_component` und `select_by_criteria` die Main ID oder
eine frühere ID (die Branch ID, bei einer umgestellten Freiform die alte `generic-001`) und
antwortet mit der aktuellen ID. Neue IDs vergibt Formwerk nach den
Regeln des aktuellen Branch: Die KI gibt keine ID vor. Erfinde keine ID und schreibe keine um,
weder `id` noch `branchId` noch einen Verweis.
";

/// The description of the type `name` as Markdown: a Component Kind (`wall` …), a kind of
/// CAD Attribute (`layer` …), `project`, `storeys`, `view`, `savedView`, `viewOverride`, a command
/// of `propose_change` (`createWall` …), the two forms of an ID ([`IDS`], as `ids` or `branchId`)
/// or a term of the glossary, in English or German, in any case. The standard values come from
/// `snapshot` where there is one, e.g. the Layer of a new wall.
/// An unknown name is an error with the list of the known ones.
pub(crate) fn describe(name: &str, snapshot: Option<&ProjectSnapshot>) -> Result<String, String> {
    if let Some(kind) = ComponentKind::KNOWN
        .iter()
        .find(|kind| kind.record_text() == name)
    {
        return Ok(component(kind, snapshot));
    }
    if let Some(kind) = attribute_kinds()
        .into_iter()
        .find(|(attribute, _)| attribute == name)
    {
        return Ok(attribute(&kind.0, kind.1, snapshot));
    }
    if name == PROJECT {
        return Ok(project());
    }
    if name == STOREYS {
        return Ok(storeys());
    }
    if name == VIEW {
        return Ok(with_term(VIEW_FIELDS, "View"));
    }
    if name == SAVED_VIEW {
        return Ok(with_term(SAVED_VIEW_FIELDS, "Saved View"));
    }
    if name == VIEW_OVERRIDE {
        return Ok(view_override());
    }
    let commands = json_schema::<ProposedChange>();
    if let Some(variant) = variants(&commands).find(|(command, _)| *command == name) {
        return Ok(command(variant.0, variant.1, &commands));
    }
    if IDS_NAMES
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name.trim()))
    {
        return Ok(IDS.to_string());
    }
    term(name).map(str::to_string).ok_or_else(|| unknown(name))
}

/// A group of the names [`describe`] knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameGroup {
    ComponentKinds,
    AttributeKinds,
    /// `project`, `storeys`, `view`, `savedView` and `viewOverride`.
    Project,
    /// The commands of `propose_change`.
    Commands,
    /// The terms of the glossary.
    Terms,
}

impl NameGroup {
    /// Its title in the list of the known names.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::ComponentKinds => "Bauteilarten",
            Self::AttributeKinds => "Attributarten",
            Self::Project => "Projekt",
            Self::Commands => "Befehle von propose_change",
            Self::Terms => "Begriffe",
        }
    }
}

/// The names [`describe`] knows, by group: Component Kinds, kinds of CAD Attribute,
/// `project`, `storeys`, `view`, `savedView` and `viewOverride`, the commands of `propose_change`
/// and the terms of the glossary (with the German name in brackets).
pub(crate) fn known_names() -> Vec<(NameGroup, Vec<String>)> {
    let commands = json_schema::<ProposedChange>();
    vec![
        (
            NameGroup::ComponentKinds,
            ComponentKind::KNOWN
                .iter()
                .map(|kind| kind.record_text().to_string())
                .collect(),
        ),
        (
            NameGroup::AttributeKinds,
            attribute_kinds()
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
        ),
        (
            NameGroup::Project,
            [PROJECT, STOREYS, VIEW, SAVED_VIEW, VIEW_OVERRIDE]
                .map(str::to_string)
                .to_vec(),
        ),
        (
            NameGroup::Commands,
            variants(&commands)
                .map(|(command, _)| command.to_string())
                .collect(),
        ),
        (
            NameGroup::Terms,
            terms().map(|(heading, _)| heading.to_string()).collect(),
        ),
    ]
}

/// The list of the known names for the unknown `name`.
fn unknown(name: &str) -> String {
    let mut text = format!("„{name}“ ist kein bekannter Name. Bekannt sind:\n");
    for (group, names) in known_names() {
        let names: Vec<String> = if group == NameGroup::Terms {
            names
        } else {
            names.iter().map(|name| format!("`{name}`")).collect()
        };
        text.push_str(&format!("- {}: {}\n", group.title(), names.join(", ")));
    }
    text
}

/// A Component Kind: its fields from its parameter list, as read_component
/// reads them (with the description, which every kind has), each with the path of its value
/// in the record and the standard value of a new component in `snapshot`, and its rules.
fn component(kind: &ComponentKind, snapshot: Option<&ProjectSnapshot>) -> String {
    let mut text = match kind.own_name() {
        None => format!("# Bauteilart `{}`\n\n", kind.record_text()),
        Some(name) => format!("# Bauteilart `{}` ({name})\n\n", kind.record_text()),
    };
    let (Some(module), Some(list)) = (component_module(kind), parameter_list(kind.record_text()))
    else {
        return text;
    };
    text.push_str("## Felder\n\n");
    let standards = snapshot
        .and_then(|snapshot| module.standard_values(snapshot))
        .unwrap_or_default();
    text.push_str(&field_list(&list, &standards, Some(kind.record_text())));
    if module.parameter_list().is_none() {
        text.push_str(
            "\nDie übrigen Felder (Lage, Maße …) stehen nur im Record; read_component liest \
             nur die Beschreibung und den Umbau-Status, den Record liest read_project_file.\n",
        );
    }
    text.push_str("\n## Regeln\n\n");
    for rule in module.rules() {
        text.push_str(&format!("- {rule}\n"));
    }
    text
}

/// The kinds of CAD Attribute by their name, as the specta type of the orchestrator names
/// them (e.g. `penSet`), with the kind of the kernel.
fn attribute_kinds() -> Vec<(String, project_kernel::CadAttributeKind)> {
    let schema = json_schema::<CadAttributeKind>();
    schema["enum"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|name| {
            let kind: CadAttributeKind = serde_json::from_value(name.clone()).ok()?;
            Some((name.as_str()?.to_string(), kind.into()))
        })
        .collect()
}

/// A kind of CAD Attribute: its file, its IDs and the fields of an entry, with the values
/// of a new entry in `snapshot`, and the term of the glossary for it where there is one, e.g.
/// what a Window Type holds and how a window overrides it (#434).
fn attribute(
    name: &str,
    kind: project_kernel::CadAttributeKind,
    snapshot: Option<&ProjectSnapshot>,
) -> String {
    let standards = snapshot
        .map(|snapshot| new_cad_attribute_values(snapshot, kind))
        .unwrap_or_default();
    let text = format!(
        "# Attributart `{name}` ({})\n\nDie Einträge stehen in `{}`, unter `entries`, mit IDs wie \
         `{}-001`.\n\n## Felder eines Eintrags\n\n{}",
        kind.label(),
        kind.record_path(),
        kind.id_prefix(),
        field_list(
            &project_kernel::cad_attribute_parameter_list(kind),
            &standards,
            None
        )
    );
    with_term(&text, kind.label())
}

/// `text` with the entry of the glossary for the term `name` at its end, where there is one.
fn with_term(text: &str, name: &str) -> String {
    match term(name) {
        Some(entry) => format!("{text}\n## Begriff\n\n{entry}\n"),
        None => text.to_string(),
    }
}

/// The View Overrides in `views/<ID>/overrides/`.
fn view_override() -> String {
    let fields = field_list(&view_override_parameter_list(), &[], None);
    with_term(&format!("{VIEW_OVERRIDE_FIELDS}{fields}"), "View Override")
}

/// The Project Settings in `project.json`.
fn project() -> String {
    format!(
        "# `{PROJECT}`: Projekt-Einstellungen\n\nDie Felder stehen in `project.json`, unter \
         `settings`, ausser `name` oben.\n\n## Felder\n\n{}",
        field_list(&project_settings_parameter_list(), &[], None)
    )
}

/// The Storeys in `storeys.json`, with the fields of a Storey as the command
/// `changeStoreys` takes them.
fn storeys() -> String {
    let schema = json_schema::<StoreyEntry>();
    format!(
        "# `{STOREYS}`: Storeys\n\nDie Storeys stehen in `storeys.json`, unter `storeys`; \
         geändert werden sie mit dem Befehl `changeStoreys`, der die ganze neue Liste nimmt.\n\n\
         ## Felder eines Storey\n\n{}",
        properties(&schema, 0)
    )
}

/// The command `name` of `propose_change`, the variant `variant` of the schema `commands`:
/// its doc comment, what blocks it, its fields and the types they name.
fn command(name: &str, variant: &Value, commands: &Value) -> String {
    let mut text = format!("# Befehl `{name}` von propose_change\n\n");
    if let Some(description) = variant["description"].as_str() {
        text.push_str(&format!("{description}\n\n"));
    }
    let blocked = if VIEW_COMMANDS.contains(&name) {
        BLOCKED_VIEW_COMMAND
    } else {
        BLOCKED_COMMAND
    };
    text.push_str(&format!("{blocked}\n\n## Felder\n\n"));
    text.push_str(&properties(variant, 0));
    let mut named = Vec::new();
    references(variant, commands, &mut named);
    if !named.is_empty() {
        text.push_str("\n## Typen\n");
        for name in named {
            let definition = &commands["$defs"][&name];
            text.push_str(&format!("\n### `{name}`\n\n"));
            if let Some(description) = definition["description"].as_str() {
                text.push_str(&format!("{description}\n\n"));
            }
            text.push_str(&properties(definition, 0));
        }
    }
    for example in super::commands::examples_of(name) {
        text.push('\n');
        text.push_str(&super::examples::describe(example));
    }
    text
}

/// The variants of the schema of [`ProposedChange`], each by the value of its `type`.
fn variants(commands: &Value) -> impl Iterator<Item = (&str, &Value)> {
    commands["oneOf"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|variant| Some((variant["properties"]["type"]["const"].as_str()?, variant)))
}

/// Adds to `named` the names of the types under `$defs` of `commands` that `schema`
/// references, and those they reference, each once, in the order they are met.
fn references(schema: &Value, commands: &Value, named: &mut Vec<String>) {
    match schema {
        Value::Object(object) => {
            if let Some(name) = object
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix("#/$defs/"))
                && !named.iter().any(|known| known == name)
            {
                named.push(name.to_string());
                references(&commands["$defs"][name], commands, named);
            }
            for value in object.values() {
                references(value, commands, named);
            }
        }
        Value::Array(values) => {
            for value in values {
                references(value, commands, named);
            }
        }
        _ => {}
    }
}

/// The properties of the object `schema` as a list, indented by `depth`, or its variants for
/// a `oneOf`/`anyOf`, or its choice.
fn properties(schema: &Value, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    let mut text = String::new();
    if let Some(object) = schema["properties"].as_object() {
        let required: Vec<&str> = schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for (key, property) in object {
            let need = if property.get("const").is_some() {
                ""
            } else if required.contains(&key.as_str()) {
                " (Pflicht)"
            } else {
                " (optional)"
            };
            text.push_str(&format!(
                "{indent}- `{key}`{need}: {}{}\n",
                summary(property),
                described(property)
            ));
        }
    } else if let Some(variants) = schema["oneOf"].as_array().or(schema["anyOf"].as_array()) {
        for variant in variants {
            let tag = variant["properties"]
                .as_object()
                .and_then(|object| object.values().find_map(|value| value["const"].as_str()));
            match tag {
                Some(tag) => text.push_str(&format!(
                    "{indent}- Variante `{tag}`{}\n{}",
                    described(variant),
                    properties(variant, depth + 1)
                )),
                None => text.push_str(&format!(
                    "{indent}- {}{}\n",
                    summary(variant),
                    described(variant)
                )),
            }
        }
    } else {
        text.push_str(&format!("{indent}- {}\n", summary(schema)));
    }
    text
}

/// The description of `schema` after a dash, if it has one.
fn described(schema: &Value) -> String {
    schema["description"]
        .as_str()
        .map(|description| format!(" – {description}"))
        .unwrap_or_default()
}

/// What `schema` holds, in a few words.
fn summary(schema: &Value) -> String {
    if let Some(reference) = schema["$ref"].as_str() {
        return format!("`{}`", reference.trim_start_matches("#/$defs/"));
    }
    if let Some(value) = schema.get("const") {
        return format!("`{value}`");
    }
    if let Some(options) = schema["enum"].as_array() {
        let options: Vec<String> = options.iter().map(|option| format!("`{option}`")).collect();
        return format!("eins von {}", options.join(", "));
    }
    if let Some(variants) = schema["anyOf"].as_array() {
        let variants: Vec<String> = variants.iter().map(summary).collect();
        return variants.join(" oder ");
    }
    if schema.get("oneOf").is_some() {
        return "eine der Varianten".to_string();
    }
    match schema["type"].as_str() {
        Some("string") => "Text".to_string(),
        Some("number") => "Zahl".to_string(),
        Some("integer") => "ganze Zahl".to_string(),
        Some("boolean") => "true oder false".to_string(),
        Some("null") => "null".to_string(),
        Some("object") => "Objekt".to_string(),
        Some("array") => {
            let items = summary(&schema["items"]);
            match (schema["minItems"].as_u64(), schema["maxItems"].as_u64()) {
                (Some(min), Some(max)) if min == max => format!("Liste aus {min} × {items}"),
                _ => format!("Liste von {items}"),
            }
        }
        _ => "beliebig".to_string(),
    }
}

/// The parameters of `list` as a list, each with its kind, unit, bounds, condition and its
/// standard value among `standards`; for the list of the Component Kind `tool` also with the
/// path of its value in the record.
fn field_list(
    list: &[ParameterDefinition],
    standards: &[ParameterSetting],
    tool: Option<&str>,
) -> String {
    let standards: BTreeMap<&str, &ParameterValue> = standards
        .iter()
        .filter_map(|setting| Some((setting.key.as_str(), setting.value.as_ref()?)))
        .collect();
    let mut text = String::new();
    for parameter in list {
        let place = tool.map(|tool| match parameter_record_path(tool, &parameter.key) {
            Some(path) => format!(", im Record `{path}`"),
            None => ", kein Feld des Records (folgt aus anderen Feldern)".to_string(),
        });
        field(
            parameter,
            standards.get(parameter.key.as_str()).copied(),
            place.as_deref().unwrap_or_default(),
            0,
            &mut text,
        );
    }
    text
}

/// Adds the line of `parameter`, indented by `depth`, with its place in the record `place`
/// (after its label) and its standard value `standard`, and the lines of its columns, if it
/// is a table.
fn field(
    parameter: &ParameterDefinition,
    standard: Option<&ParameterValue>,
    place: &str,
    depth: usize,
    text: &mut String,
) {
    let mut parts = vec![kind_text(parameter)];
    if parameter.optional {
        parts.push("darf leer sein".to_string());
    }
    let bounds: Vec<String> = [
        parameter.min.map(|min| bound(min, ">", "≥")),
        parameter.max.map(|max| bound(max, "<", "≤")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !bounds.is_empty() {
        parts.push(format!("Grenzen: {}", bounds.join(", ")));
    }
    if let Some(standard) = standard {
        parts.push(format!("Standard: {}", value_text(standard)));
    }
    if let Some(condition) = &parameter.condition {
        parts.push(condition_text(condition));
    }
    text.push_str(&format!(
        "{}- `{}` ({}){place}: {}\n",
        "  ".repeat(depth),
        parameter.key,
        parameter.label,
        parts.join("; ")
    ));
    if let ParameterKind::Table(columns) = &parameter.kind {
        for column in columns {
            field(column, None, "", depth + 1, text);
        }
    }
}

/// What the parameter holds, with its unit.
fn kind_text(parameter: &ParameterDefinition) -> String {
    match &parameter.kind {
        ParameterKind::Length => "Länge in m".to_string(),
        ParameterKind::Angle => "Winkel in Grad".to_string(),
        ParameterKind::Number => "Zahl".to_string(),
        ParameterKind::Integer => "ganze Zahl".to_string(),
        ParameterKind::Choice(options) => {
            let options: Vec<String> = options
                .iter()
                .map(|option| format!("`{}` ({})", option.value, option.label))
                .collect();
            format!("eins von {}", options.join(", "))
        }
        ParameterKind::CadAttribute(kind) => match &parameter.use_with {
            Some(use_with) => format!("ID eines Eintrags {} für {use_with}", kind.label()),
            None => format!("ID eines Eintrags {}", kind.label()),
        },
        ParameterKind::Storey => "ID eines Storey".to_string(),
        ParameterKind::Switch => "true oder false".to_string(),
        ParameterKind::Text => "Text".to_string(),
        ParameterKind::Color => "Farbe `#rrggbb`".to_string(),
        ParameterKind::Table(_) => format!(
            "Tabelle, eine Zeile je {} mit diesen Spalten",
            parameter.row_label.as_deref().unwrap_or("Zeile")
        ),
        ParameterKind::CriterionValue => {
            "Wert eines Kriteriums, Zahl oder Text je nach Feld".to_string()
        }
        ParameterKind::Pen => "Nummer eines Stifts, ganze Zahl".to_string(),
    }
}

/// A bound as `> 0` or `≥ 1`, with `open` or `closed` for whether the bound itself is
/// allowed.
fn bound(bound: ParameterBound, open: &str, closed: &str) -> String {
    let sign = if bound.inclusive { closed } else { open };
    format!("{sign} {}", bound.value)
}

/// When a parameter applies, e.g. `nur mit structure = thickness` or `nur ohne topStorey`.
fn condition_text(condition: &ParameterCondition) -> String {
    let key = &condition.key;
    match (condition.values.as_slice(), condition.negated) {
        ([None], false) => format!("nur ohne {key}"),
        ([None], true) => format!("nur mit {key}"),
        (values, negated) => {
            let values: Vec<String> = values
                .iter()
                .map(|value| value.as_ref().map_or("leer".to_string(), value_text))
                .collect();
            let sign = if negated { "≠" } else { "=" };
            format!("nur mit {key} {sign} {}", values.join(" oder "))
        }
    }
}

/// A value as in the record, a table by its number of rows.
fn value_text(value: &ParameterValue) -> String {
    match value {
        ParameterValue::Number(number) => number.to_string(),
        ParameterValue::Text(text) => text.clone(),
        ParameterValue::Switch(switch) => switch.to_string(),
        ParameterValue::Rows(rows) => format!("{} Zeilen", rows.len()),
    }
}

/// The entry of the term `name` in the glossary, by its heading or one of its names, in
/// any case.
fn term(name: &str) -> Option<&'static str> {
    let name = name.trim().to_lowercase();
    terms()
        .find(|(heading, _)| term_names(heading).any(|term| term.to_lowercase() == name))
        .map(|(_, entry)| entry)
}

/// The names of the term with `heading`: the heading, and its parts, e.g. „Component Kind“
/// and „Bauteilart“ of „Component Kind (Bauteilart)“, „Addressable“ and „Non-Addressable“
/// of „Addressable / Non-Addressable“.
fn term_names(heading: &str) -> impl Iterator<Item = &str> {
    let (english, german) = match heading.split_once(" (") {
        Some((english, german)) => (english, german.strip_suffix(')')),
        None => (heading, None),
    };
    std::iter::once(heading)
        .chain(english.split(" / "))
        .chain(german)
        .map(str::trim)
}

/// The terms of the glossary, each by its heading (`**Heading**:`) with its entry, the
/// lines from the heading up to the next empty line or heading.
fn terms() -> impl Iterator<Item = (&'static str, &'static str)> {
    let heading = |line: &'static str| {
        line.strip_prefix("**")?
            .split_once("**:")
            .map(|(heading, _)| heading)
    };
    let mut entries = Vec::new();
    let mut entry: Option<(&str, usize)> = None;
    let mut offset = 0;
    for line in GLOSSARY.split_inclusive('\n') {
        let next = heading(line);
        if line.trim().is_empty() || next.is_some() {
            if let Some((name, start)) = entry.take() {
                entries.push((name, GLOSSARY[start..offset].trim_end()));
            }
            entry = next.map(|name| (name, offset));
        }
        offset += line.len();
    }
    if let Some((name, start)) = entry {
        entries.push((name, GLOSSARY[start..].trim_end()));
    }
    entries.into_iter()
}
