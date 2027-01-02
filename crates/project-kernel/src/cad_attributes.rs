//! CAD Attributes: Layers, Pen Sets, Hatch Patterns, Surfaces, Building Materials,
//! Assemblies, Line Types, Criteria Sets, Layer Combinations and the types of windows and
//! doors, each kind in one Project
//! Record under `cad/` of the form `{ "recordSchemaVersion": 1, "entries": [ … ] }`. Every
//! entry is a Project Entity with its own ID, given out by the kernel through
//! `id-counters.json`.
//!
//! This module names the kinds and writes the standard set of a new project; validation
//! owns the rules for the entries and for the references to them.

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::component::component_module;
use crate::component::slab::outline::{has_old_outline, write_old_outline};
use crate::component::types::{StandardMaterials, all_types, standard_entries};
use crate::component_kind::ComponentKind;
use crate::general_material::{complete_general_material, general_entries};
use crate::id_counters::IdAssignment;
use crate::line_types::{complete_line_types, standard_line_types};
use crate::model_view_options::{model_view_options, supplied_model_view_options_entries};
use crate::pen_sets::{complete_pen_sets, supplied_pen_set_entries};
use crate::renovation_filters::{renovation_filters, supplied_renovation_filter_entries};
use crate::representation::string_field;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::{format_project_record, format_project_record_one_line_from};
use crate::{CadAttribute, ChangedRecord, ProjectSnapshot};

/// Whether the record at `path`, relative to the project folder, is one of CAD Attributes.
pub(crate) fn is_cad_record(path: &Path) -> bool {
    path.starts_with("cad")
}

/// Name of the one Layer of the standard set, on which new 3D Objects of every kind go.
const STANDARD_LAYER_NAME: &str = "Wand";

/// The names of the supplied textures a Surface may name as `builtin:<name>`. The UI
/// brings one picture for each; a Surface naming another is a Validation Error. The
/// pictures of `lochblech` and `gitterrost` have an alpha channel, whose transparent
/// pixels a Surface with `textureAlpha` cuts out (#188).
pub const BUILTIN_TEXTURES: [&str; 8] = [
    "beton",
    "ziegel",
    "putz",
    "holz",
    "daemmung",
    "metall",
    "lochblech",
    "gitterrost",
];

/// Kind of a CAD Attribute, one per file under `cad/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CadAttributeKind {
    Layer,
    PenSet,
    HatchPattern,
    Surface,
    BuildingMaterial,
    Assembly,
    /// How a line is drawn (#178), in `cad/line-types.json`; see `line_types.rs`.
    LineType,
    /// Saved criteria of *Suchen & Auswählen* (#161), in `cad/criteria.json`; not part of
    /// the standard set, a project without the file has none.
    CriteriaSet,
    /// Saved states of the Layers (#176), in `cad/layer-combinations.json`; not part of the
    /// standard set either.
    LayerCombination,
    /// Fenstertyp (#344), in `cad/window-types.json`: a code, a name and the values that
    /// the windows naming it in `references.typeRef` lack (see `component/types.rs`).
    WindowType,
    /// Türtyp (#344), in `cad/door-types.json`, like the Window Type for doors.
    DoorType,
    /// Umbau-Filter (#586), in `cad/renovation-filters.json`; see `renovation_filters.rs`.
    RenovationFilter,
    /// Modellansichtsoptionen (#588), in `cad/model-view-options.json`; see
    /// `model_view_options.rs`.
    ModelViewOptions,
    /// Override-Regel (#590), in `cad/override-rules.json`; see `override_rules.rs`. Not part of
    /// the standard set, a project without the file has none.
    OverrideRule,
}

impl CadAttributeKind {
    /// Every kind: those of the standard set in the order it gives out their IDs, then
    /// Criteria Sets, Layer Combinations, Window Types, Door Types, Umbau-Filters,
    /// Modellansichtsoptionen and Override-Regeln.
    pub const ALL: [CadAttributeKind; 14] = [
        CadAttributeKind::Layer,
        CadAttributeKind::PenSet,
        CadAttributeKind::HatchPattern,
        CadAttributeKind::Surface,
        CadAttributeKind::BuildingMaterial,
        CadAttributeKind::Assembly,
        CadAttributeKind::LineType,
        CadAttributeKind::CriteriaSet,
        CadAttributeKind::LayerCombination,
        CadAttributeKind::WindowType,
        CadAttributeKind::DoorType,
        CadAttributeKind::RenovationFilter,
        CadAttributeKind::ModelViewOptions,
        CadAttributeKind::OverrideRule,
    ];

    /// The kinds of the standard set of a new project, in the order it gives out their
    /// IDs; Line Types (#178) last, after the six of M3.
    pub(crate) const STANDARD: [CadAttributeKind; 7] = [
        CadAttributeKind::Layer,
        CadAttributeKind::PenSet,
        CadAttributeKind::HatchPattern,
        CadAttributeKind::Surface,
        CadAttributeKind::BuildingMaterial,
        CadAttributeKind::Assembly,
        CadAttributeKind::LineType,
    ];

    /// Path of the file of this kind, relative to the project folder (from its table, see
    /// `cad_attribute_table.rs`).
    pub fn record_path(self) -> &'static str {
        self.table().record_path
    }

    /// Prefix of the IDs the kernel gives out for this kind, e.g. `layer` for `layer-001`.
    pub fn id_prefix(self) -> &'static str {
        self.table().id_prefix
    }

    /// Name of the kind in messages, e.g. `Layer`.
    pub fn label(self) -> &'static str {
        self.table().label
    }

    /// What an entry of this kind can be used with, the values its field `useWith` may name
    /// (#181): a Hatch Pattern with drawings, the cut and covers, an Assembly with walls,
    /// slabs and roofs. None for the other kinds, which have no such field.
    pub fn uses(self) -> Vec<&'static str> {
        USES.iter()
            .filter(|(kind, _, _)| *kind == self)
            .map(|(_, use_with, _)| *use_with)
            .collect()
    }
}

/// Each use of „Verwenden mit“ (#181): the kind whose entries have it, its value in
/// `useWith` and the label of its switch in the parameter list, in the order of the list.
const USES: [(CadAttributeKind, &str, &str); 6] = [
    (
        CadAttributeKind::HatchPattern,
        "drafting",
        "Verwenden mit Zeichnungsschraffur",
    ),
    (
        CadAttributeKind::HatchPattern,
        "cut",
        "Verwenden mit Schnittschraffur",
    ),
    (
        CadAttributeKind::HatchPattern,
        "cover",
        "Verwenden mit Deckschraffur",
    ),
    (CadAttributeKind::Assembly, "wall", "Verwenden mit Wand"),
    (CadAttributeKind::Assembly, "slab", "Verwenden mit Decke"),
    (CadAttributeKind::Assembly, "roof", "Verwenden mit Dach"),
];

/// The label of the switch for the use `use_with`, e.g. „Verwenden mit Schnittschraffur“
/// for `cut` (see [`USES`]).
pub(crate) fn use_label(use_with: &str) -> &'static str {
    USES.iter()
        .find(|(_, value, _)| *value == use_with)
        .map_or("Verwenden mit", |(_, _, label)| label)
}

/// Whether the field `useWith` of an entry, `uses` (`None` if it has none), names the use
/// `use_with`: an entry without the field is for every use (#181).
pub(crate) fn lists_use(uses: Option<&Value>, use_with: &str) -> bool {
    match uses {
        None => true,
        Some(uses) => uses
            .as_array()
            .is_some_and(|uses| uses.iter().any(|value| value.as_str() == Some(use_with))),
    }
}

/// Schichtart of a layer of an Assembly, its field `kind` (#179). At an L corner and a T
/// joint a core layer wins against a finish whatever their intersection priorities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerKind {
    /// Kern (`core`), e.g. the masonry.
    Core,
    /// Andere Schicht (`other`), e.g. the insulation.
    Other,
    /// Endbearbeitung (`finish`), e.g. the plaster.
    Finish,
}

impl LayerKind {
    /// Every kind, in the order the editor offers them.
    pub const ALL: [LayerKind; 3] = [LayerKind::Core, LayerKind::Other, LayerKind::Finish];

    /// Value of the field `kind`: `core`, `other` or `finish`.
    pub fn value(self) -> &'static str {
        match self {
            LayerKind::Core => "core",
            LayerKind::Other => "other",
            LayerKind::Finish => "finish",
        }
    }

    /// The kind whose [`LayerKind::value`] is `value`.
    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }
}

/// The entries of `kind` in `snapshot`, in the order of their file. A project without the file of
/// the Umbau-Filters or the Modellansichtsoptionen has the supplied ones all the same (#586, #588).
pub fn cad_attributes_of(snapshot: &ProjectSnapshot, kind: CadAttributeKind) -> Vec<CadAttribute> {
    match kind {
        CadAttributeKind::RenovationFilter => renovation_filters(snapshot),
        CadAttributeKind::ModelViewOptions => model_view_options(snapshot),
        _ => snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == kind)
            .cloned()
            .collect(),
    }
}

/// The entry of `kind` in `snapshot` that applies with `chosen` chosen: that one if the project
/// has it, else the first; `None` without an entry.
pub(crate) fn chosen_or_first(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
    chosen: Option<&str>,
) -> Option<CadAttribute> {
    let mut entries = cad_attributes_of(snapshot, kind);
    let index = entries
        .iter()
        .position(|entry| Some(entry.id()) == chosen)
        .unwrap_or(0);
    (index < entries.len()).then(|| entries.swap_remove(index))
}

/// The files of the standard set with their texts, in the order of
/// [`CadAttributeKind::STANDARD`]; the IDs come from `ids`.
///
/// With `with_types` also the Window and Door Types (#346), the glass of their glazing (#302)
/// the Umbau-Filters (#586) and the
/// Modellansichtsoptionen (#588), which only a new project gets, after the others so that no ID
/// of them moves; „CAD-Attribute ergänzen“ gives an old project none.
pub(crate) fn standard_set(
    ids: &mut IdAssignment<'_>,
    with_types: bool,
) -> Vec<(CadAttributeKind, String)> {
    let layer = ids.next_id("layer");
    let pen_sets = supplied_pen_set_entries(ids);
    let hatches = [(); 6].map(|()| ids.next_id("hatch"));
    let surfaces = [(); 5].map(|()| ids.next_id("surface"));
    let materials = [(); 5].map(|()| ids.next_id("material"));
    let assemblies = [(); 2].map(|()| ids.next_id("assembly"));
    let line_types = standard_line_types(ids);
    // The supplied Umbau-Filters name Line Types of these.
    let line_type_entries = line_types.clone();
    let [
        solid_black,
        solid_light,
        diagonal,
        cross,
        diagonal_dense,
        horizontal,
    ] = &hatches;
    let [concrete, masonry, insulation, plaster, timber] = &materials;

    let layers = vec![json!({ "id": layer, "name": STANDARD_LAYER_NAME, "visible": true })];

    let solid = |id: &str, name: &str, pen: u32| {
        json!({
            "id": id, "name": name, "kind": "solid", "scale": "paper",
            "foregroundPen": pen, "backgroundPen": null, "opacity": 100
        })
    };
    let lines = |id: &str, name: &str, families: Value| {
        json!({
            "id": id, "name": name, "kind": "lines", "lines": families, "scale": "paper",
            "foregroundPen": 1, "backgroundPen": 9, "opacity": 100
        })
    };
    let family =
        |angle: f64, spacing: f64| json!({ "angle": angle, "spacing": spacing, "offset": 0.0 });
    let mut hatch_patterns = vec![
        solid(solid_black, "Vollfläche schwarz", 1),
        solid(solid_light, "Vollfläche hell", 10),
        lines(diagonal, "Schraffur 45°", json!([family(45.0, 2.0)])),
        lines(
            cross,
            "Kreuzschraffur 45°",
            json!([family(45.0, 1.5), family(135.0, 1.5)]),
        ),
        lines(
            diagonal_dense,
            "Schraffur 135° eng",
            json!([family(135.0, 1.0)]),
        ),
        lines(horizontal, "Linien 0°", json!([family(0.0, 1.0)])),
    ];

    // Each with the supplied texture of its Building Material, one picture covering
    // `size` metres, so that „voll gerendert“ shows textures at once.
    let surface =
        |id: &str, name: &str, color: &str, texture: &str, size: [f64; 2], roughness: f64| {
            json!({
                "id": id, "name": name, "color": color, "texture": format!("builtin:{texture}"),
                "textureSize": size, "roughness": roughness, "metalness": 0.0,
                "transparency": 0.0
            })
        };
    let mut surface_entries = vec![
        surface(&surfaces[0], "Beton", "#a6a6a6", "beton", [1.0, 1.0], 0.9),
        surface(
            &surfaces[1],
            "Mauerwerk",
            "#b5651d",
            "ziegel",
            [0.5, 0.25],
            0.9,
        ),
        surface(
            &surfaces[2],
            "Dämmung",
            "#f2e394",
            "daemmung",
            [0.5, 0.5],
            1.0,
        ),
        surface(&surfaces[3], "Putz", "#f5f5f0", "putz", [1.0, 1.0], 0.8),
        surface(&surfaces[4], "Holz", "#c49a6c", "holz", [1.0, 1.0], 0.6),
    ];

    // The pen of the cut: the light pen 10 of „Standard“ for „Vollfläche hell“ (Putz), so
    // that plaster is not drawn black; pen 1 for the others.
    let material =
        |id: &str, name: &str, hatch: &str, surface: &str, priority: u32, physical: [f64; 3]| {
            let pen = if hatch == solid_light { 10 } else { 1 };
            json!({
                "id": id, "name": name, "cutHatchRef": hatch, "cutForegroundPen": pen,
                "cutBackgroundPen": 9, "surfaceRef": surface, "priority": priority,
                "physical": {
                    "conductivity": physical[0], "density": physical[1], "heatCapacity": physical[2]
                }
            })
        };
    let mut material_entries = vec![
        material(
            concrete,
            "Beton",
            cross,
            &surfaces[0],
            900,
            [2.3, 2400.0, 1000.0],
        ),
        material(
            masonry,
            "Mauerwerk",
            diagonal,
            &surfaces[1],
            800,
            [0.44, 1400.0, 1000.0],
        ),
        material(
            insulation,
            "Dämmung",
            horizontal,
            &surfaces[2],
            400,
            [0.035, 20.0, 1450.0],
        ),
        material(
            plaster,
            "Putz",
            solid_light,
            &surfaces[3],
            200,
            [0.87, 1600.0, 1000.0],
        ),
        material(
            timber,
            "Holz",
            diagonal_dense,
            &surfaces[4],
            600,
            [0.13, 500.0, 1600.0],
        ),
    ];

    // „Allgemein“ (#214) follows the others, so that no ID of them moves.
    let (general_hatch, general_surface, general_material) = general_entries(ids);
    hatch_patterns.push(general_hatch);
    surface_entries.push(general_surface);
    material_entries.push(general_material);

    // „Glas“ (#302, US 71) of the glazing of the Window and Door Types: a Surface 80 %
    // transparent, without texture, and its Building Material, after „Allgemein“ so that no ID
    // moves; only a new project, which gets the types, gets it.
    if with_types {
        let surface = ids.next_id(CadAttributeKind::Surface.id_prefix());
        let material_id = ids.next_id(CadAttributeKind::BuildingMaterial.id_prefix());
        surface_entries.push(json!({
            "id": surface, "name": "Glas", "color": "#d6eaf0", "texture": null,
            "textureSize": [1.0, 1.0], "roughness": 0.05, "metalness": 0.0,
            "transparency": 0.8
        }));
        material_entries.push(material(
            &material_id,
            "Glas",
            solid_light,
            &surface,
            300,
            [1.0, 2500.0, 750.0],
        ));
    }
    let materials: StandardMaterials = material_entries
        .iter()
        .filter_map(|entry| {
            let field = |name| Some(string_field(entry, name)?.to_string());
            Some((field("name")?, field("id")?))
        })
        .collect();

    let layer_of = |material: &str, thickness: f64, kind: LayerKind| json!({ "materialRef": material, "thickness": thickness, "kind": kind.value() });
    let assembly_entries = vec![
        json!({
            "id": assemblies[0], "name": "Außenwand verputzt",
            "layers": [
                layer_of(plaster, 0.015, LayerKind::Finish),
                layer_of(masonry, 0.175, LayerKind::Core),
                layer_of(insulation, 0.16, LayerKind::Other),
                layer_of(plaster, 0.01, LayerKind::Finish),
            ]
        }),
        json!({
            "id": assemblies[1], "name": "Innenwand",
            "layers": [
                layer_of(plaster, 0.01, LayerKind::Finish),
                layer_of(masonry, 0.115, LayerKind::Core),
                layer_of(plaster, 0.01, LayerKind::Finish),
            ]
        }),
    ];

    let mut files = [
        layers,
        pen_sets,
        hatch_patterns,
        surface_entries,
        material_entries,
        assembly_entries,
        line_types,
    ]
    .into_iter()
    .zip(CadAttributeKind::STANDARD)
    .map(|(entries, kind)| (kind, cad_file_text(kind, &entries)))
    .collect::<Vec<_>>();
    if with_types {
        for types in all_types() {
            let entries = standard_entries(types, &materials, ids);
            files.push((types.kind(), cad_file_text(types.kind(), &entries)));
        }
        let kind = CadAttributeKind::RenovationFilter;
        let filters = supplied_renovation_filter_entries(&line_type_entries, || {
            ids.next_id(kind.id_prefix())
        });
        files.push((kind, cad_file_text(kind, &filters)));
        let kind = CadAttributeKind::ModelViewOptions;
        let options = supplied_model_view_options_entries(|| ids.next_id(kind.id_prefix()));
        files.push((kind, cad_file_text(kind, &options)));
    }
    files
}

/// The changed records that add the standard set to `snapshot`, which has none of its
/// files; the IDs come from `ids`.
pub(crate) fn standard_set_records(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
    with_types: bool,
) -> Vec<ChangedRecord> {
    standard_set(ids, with_types)
        .into_iter()
        .map(|(kind, text)| ChangedRecord::new(snapshot, kind.record_path(), Some(text)))
        .collect()
}

/// ID of the Layer for new 3D Objects and for those without one: [`STANDARD_LAYER_NAME`],
/// else the first Layer; `None` if the project has no Layer.
pub fn wall_layer(snapshot: &ProjectSnapshot) -> Option<String> {
    let layers = || {
        snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::Layer)
    };
    layers()
        .find(|layer| layer.name() == STANDARD_LAYER_NAME)
        .or_else(|| layers().next())
        .map(|layer| layer.id().to_string())
}

/// „CAD-Attribute ergänzen“ for a project from M1 or M2: the standard set if the project has
/// none of the files under `cad/`, and `layerRef` with [`wall_layer`] for every 3D
/// Object without one, beside its `references`, and every slab in the old format as an outline
/// (US 78, see [`write_old_outline`]); for a project from M3 the Line Types of the
/// standard set if it has no `cad/line-types.json` (#178) and `kind` in place of `core` of
/// every Assembly layer ([`complete_layer_kinds`]); then `id-counters.json` if IDs were
/// given out. Nothing for a project that has all of it. Other fields of a record keep
/// their order.
///
/// Whether or not the files were there, every Pen Set gets the pens 1–255 it lacks (#184)
/// and the project the supplied Pen Set „Umbau“ if it has none that colours by the Renovation
/// Status (#327, see [`complete_pen_sets`]).
pub(crate) fn complete_cad_attributes(snapshot: &ProjectSnapshot) -> Vec<ChangedRecord> {
    let mut ids = IdAssignment::new(snapshot);
    let has_cad_files = CadAttributeKind::STANDARD
        .into_iter()
        .any(|kind| snapshot.record(kind.record_path()).is_some());
    let mut records = if has_cad_files {
        Vec::new()
    } else {
        standard_set_records(snapshot, &mut ids, false)
    };
    let layer = wall_layer(&snapshot.after_changes(&records));

    for record in snapshot.object_records() {
        let Some(json) = record.json() else {
            continue;
        };
        // A promoted detail has the Layer of its host and none of its own (ADR 0022).
        let inherits = component_module(&ComponentKind::of_record(json))
            .is_some_and(|module| module.inherits_from_host());
        let lacks_layer = layer.is_some() && !inherits && json.get("layerRef").is_none();
        if !lacks_layer && !has_old_outline(json) {
            continue;
        }
        let mut json = json.clone();
        let Some(fields) = json.as_object_mut() else {
            continue;
        };
        let mut completed = false;
        if let Some(layer) = layer.as_deref().filter(|_| lacks_layer) {
            let index = fields
                .keys()
                .position(|key| key == "references" || key == "placement")
                .unwrap_or(fields.len());
            fields.shift_insert(index, "layerRef".to_string(), Value::from(layer));
            completed = true;
        }
        completed |= write_old_outline(&mut json);
        if completed {
            records.push(ChangedRecord::new(
                snapshot,
                record.relative_path(),
                Some(format_project_record(&json)),
            ));
        }
    }
    records.extend(complete_line_types(snapshot, &mut ids, &records));
    records.extend(complete_general_material(snapshot, &mut ids, &records));
    records.extend(complete_layer_kinds(snapshot));
    records.extend(complete_pen_sets(snapshot, &mut ids));
    records.extend(ids.changed_record());
    records
}

/// `kind` in place of `core` for every layer of an Assembly with `core` `true` or `false` and
/// without `kind`, as M3 wrote them (#179): `true` becomes `core`, `false` `other`. Every
/// other field keeps its order; `None` if no layer has `core`.
fn complete_layer_kinds(snapshot: &ProjectSnapshot) -> Option<ChangedRecord> {
    let path = CadAttributeKind::Assembly.record_path();
    let mut json = snapshot.record(path)?.json()?.clone();
    let layers = json
        .get_mut("entries")?
        .as_array_mut()?
        .iter_mut()
        .filter_map(|entry| entry.get_mut("layers")?.as_array_mut())
        .flatten()
        .filter_map(Value::as_object_mut);
    let mut changed = false;
    for layer in layers {
        let (Some(index), Some(core), false) = (
            layer.keys().position(|key| key == "core"),
            layer.get("core").and_then(Value::as_bool),
            layer.contains_key("kind"),
        ) else {
            continue;
        };
        let kind = if core {
            LayerKind::Core
        } else {
            LayerKind::Other
        };
        layer.shift_remove("core");
        layer.shift_insert(index, "kind".to_string(), Value::from(kind.value()));
        changed = true;
    }
    changed.then(|| ChangedRecord::new(snapshot, path, Some(format_project_record(&json))))
}

/// Text of a CAD Attribute file of `kind` with `entries`.
pub(crate) fn cad_file_text(kind: CadAttributeKind, entries: &[Value]) -> String {
    cad_record_text(
        kind,
        &CadFileJson {
            record_schema_version: RECORD_SCHEMA_VERSION,
            entries,
        },
    )
}

/// Text of the CAD Attribute file of `kind` with the content `json`, in the format of a
/// Project Record; in `cad/pen-sets.json` each pen on one line (#184).
pub(crate) fn cad_record_text(kind: CadAttributeKind, json: &impl Serialize) -> String {
    match kind {
        CadAttributeKind::PenSet => format_project_record_one_line_from(json, 5),
        _ => format_project_record(json),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CadFileJson<'a> {
    record_schema_version: i64,
    entries: &'a [Value],
}
