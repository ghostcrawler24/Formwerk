//! Modul pro Bauteilart (#261): everything the kernel knows about the 3D Objects of one
//! Component Kind stands in its module, behind one interface, [`ComponentModule`]: the
//! parameter list and its standard values, reading and writing values, the check and its
//! rules as sentences, bounding box and quantities. [`component_module`] is the registry of
//! all kinds; validation, the Derived Outputs and the parameter list ask it, and know no kind
//! themselves.
//!
//! A new kind is a module here and a line in [`component_module`] (its variant and text in
//! `component_kind.rs`, whose `match` the compiler holds to it). Window and door share
//! `opening/`, wall and slab „Dicke oder Aufbau“ (`thickness.rs`) and
//! pen and Line Type of the contour (`contour.rs`); `shape.rs` holds the
//! box arithmetic of bounding boxes and quantities, `cache_inputs.rs` what several kinds have
//! in their cache keys, `types.rs` the types of a kind (Typen mit Überschreibung); the description of every kind stands
//! once in `description.rs`. See ADR 0010.

pub(crate) mod cache_inputs;
pub(crate) mod contour;
pub(crate) mod description;
pub(crate) mod door;
mod freeform;
mod generic_object;
pub(crate) mod opening;
mod part;
pub(crate) mod placement;
pub(crate) mod renovation;
mod shape;
pub(crate) mod slab;
pub(crate) mod stair;
mod thickness;
pub(crate) mod types;
pub(crate) mod wall;
pub(crate) mod window;

use std::collections::BTreeMap;

use serde_json::Value;

use cache_inputs::{CacheInput, hosted_ids, hosted_inputs, met_inputs, record_inputs};
use types::ComponentTypes;

use crate::component_kind::{ComponentKind, ComponentRole};
use crate::derived_outputs::BoundingBox;
use crate::model_view_options::PlanDisplay;
use crate::object_parameters::{ParameterDefinition, ParameterSetting, ParameterValue};
use crate::plan_area::PlanPart;
use crate::polygon::Vertex;
use crate::representation::string_field;
use crate::side_surfaces::SurfaceSide;
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, DerivedModel, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// What the criteria of „Nach Kriterien auswählen“ (`criteria.rs`) compare of a component that
/// only its kind can say; a value the component does not have is `None`, no Building Material
/// an empty list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CriteriaValues<'j> {
    /// Its height in metres, with a Top Storey the one that follows from it.
    pub height: Option<f64>,
    /// Its total thickness in metres.
    pub thickness: Option<f64>,
    /// The IDs of its own Building Material or of those of the layers of its Assembly.
    pub materials: Vec<String>,
    /// Its function, e.g. `floor` of a slab.
    pub function: Option<&'j str>,
}

/// What the kernel knows about the 3D Objects of one Component Kind. A kind without a
/// parameter list, a check or derived values of its own keeps the defaults: none of them.
pub trait ComponentModule: Sync {
    /// The kind whose 3D Objects the module describes.
    fn kind(&self) -> ComponentKind;

    /// The prefix the ID of every 3D Object of the kind begins with, before the hyphen, e.g.
    /// `wall` for `wall-007`; the key of its counter in `id-counters.json`. An ID that does
    /// not begin with it is the Validation Error `idPrefixMismatch`.
    fn id_prefix(&self) -> &'static str;

    /// The roles a component of the kind may have; which one it has says its record. Only a
    /// Block, only a Subblock for a kind that always sits in a host, or both (ADR 0022).
    fn roles(&self) -> &'static [ComponentRole] {
        &[ComponentRole::Block]
    }

    /// Its checks across records as short German sentences for the AI and other agents, e.g.
    /// „Die Öffnung muss ganz in ihrer Wand liegen.“ (#286): what blocks a change of one of
    /// its components besides its own fields. Every kind names at least one.
    fn rules(&self) -> &'static [&'static str];

    /// The parameter list of the kind, in the order of the dialog; `None` for a
    /// kind without a parameter list of its own. The description, which every kind has, is no
    /// part of it: [`crate::parameter_list`] adds it (`description.rs`).
    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        None
    }

    /// The parameter list of the component `json`: that of its kind, but for a kind whose
    /// components have different parameters, e.g. a `part` only those of its detail.
    fn parameter_list_of(&self, _json: &Value) -> Option<Vec<ParameterDefinition>> {
        self.parameter_list()
    }

    /// Whether the components of the kind have their Layer, Storey and Renovation Status from
    /// their host and none of their own, and an AI lock of the host holds for them too, since
    /// they are part of it: a promoted detail (ADR 0022). Whoever asks for one of these asks
    /// `host_chain::attribute_holder` whose record says it.
    fn inherits_from_host(&self) -> bool {
        false
    }

    /// The sides of a component of the kind that can have a Surface of their own
    /// (`parameters.sideSurfaces.<side>`, see `side_surfaces.rs`), in the order of the
    /// parameter list and of the record (#478); none for a kind without.
    fn surface_sides(&self) -> &'static [SurfaceSide] {
        &[]
    }

    /// Where the value of the parameter `key` of [`ComponentModule::parameter_list`] stands in
    /// the record of a component, with dots, e.g. `parameters.height`; `None` for a parameter
    /// that is no field of the record but follows from others (`structure` of the wall), for a
    /// key that is no parameter and for a kind without a parameter list.
    fn record_path(&self, _key: &str) -> Option<String> {
        None
    }

    /// The Kennwerte of the component `json`, in the order of the overview of the AI (#284):
    /// the few values worth having at a glance, by name, lengths in metres rounded to the
    /// millimetre; a value unreadable in the record is left out. None for a kind without.
    fn key_values(&self, _snapshot: &ProjectSnapshot, _json: &Value) -> Vec<(&'static str, Value)> {
        Vec::new()
    }

    /// What the criteria compare of the component `json` beside the fields every kind has.
    fn criteria_values<'j>(
        &self,
        _snapshot: &ProjectSnapshot,
        _json: &'j Value,
    ) -> CriteriaValues<'j> {
        CriteriaValues::default()
    }

    /// Whether components of the kind can be connected to one another
    /// (`references.connections`, see `connection.rs`): their connections go over to copies
    /// and follow a component taken over from another branch.
    fn has_connections(&self) -> bool {
        false
    }

    /// The IDs of the Assets the component `json` refers to.
    fn asset_references(&self, _json: &Value) -> Vec<String> {
        Vec::new()
    }

    /// „Spiegeln“ of the component `json` beyond its points and directions in plan, which are
    /// mirrored already, and its connections: what depends on the order of its points or on
    /// a side, e.g. the bulges of an outline.
    fn mirror(&self, _json: &mut Value) {}

    /// The component `values` of `snapshot`, its record with the values of its promoted details
    /// (`part`, ADR 0022), once its host is mirrored; `host` is the record of the host
    /// before. `None` if it stays as it is, also where a value it needs is unreadable.
    fn mirror_hosted(
        &self,
        _snapshot: &ProjectSnapshot,
        _values: &Value,
        _host: &Value,
    ) -> Option<Value> {
        None
    }

    /// The fields of a criterion („Nach Kriterien auswählen“) that a component of the kind has
    /// a value for, beside those every component has, e.g. `host` of a window; see
    /// [`crate::criterion_fields`]. None for a kind without.
    fn criteria(&self) -> &'static [&'static str] {
        &[]
    }

    /// The standard value of each parameter of [`ComponentModule::parameter_list`] in
    /// `snapshot`, in its order, `None` for none: what a new component starts with without
    /// Werkzeug-Voreinstellungen. `None` for a kind without a parameter list.
    fn standard_values(&self, _snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
        None
    }

    /// Whether a new component whose Assembly of the Werkzeug-Voreinstellungen is not for the
    /// kind gets the thickness of the presets; else, and without one, the standard thickness.
    fn keeps_preset_thickness(&self) -> bool {
        false
    }

    /// What its lines of the Line Type `key` do without one of their own, as the end of a
    /// notice, e.g. „haben den Linientyp ihres Aufbaus“; `None` if they are solid then.
    fn without_line_type(&self, _key: &str) -> Option<&'static str> {
        None
    }

    /// The value of the parameter `key` in `json`, the record of a component of the kind;
    /// `None` where the record has none.
    fn read(
        &self,
        _snapshot: &ProjectSnapshot,
        _json: &Value,
        _key: &str,
    ) -> Option<ParameterValue> {
        None
    }

    /// „Einstellungen ändern“ for the components `entity_ids` of the kind, whose settings
    /// fit the parameter list already: their records with `settings` written, and of every
    /// other component the change moves along, each changed record once. A setting that
    /// does not apply after the change is a [`ProjectKernelError::InvalidChange`].
    fn write(
        &self,
        _snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        _settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        Err(ProjectKernelError::invalid_change(format!(
            "{} has no parameter list",
            entity_ids.first().map_or("", String::as_str)
        )))
    }

    /// The Validation Errors of `record`, whose JSON is `json`, a 3D Object of the kind, in
    /// the order the checks run.
    fn validate(
        &self,
        _snapshot: &ProjectSnapshot,
        _record: &ProjectRecord,
        _json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        Vec::new()
    }

    /// The bounding box of the component `json` in project coordinates; `None` if its values
    /// are unreadable or the kind has none.
    fn bounding_box(&self, _snapshot: &ProjectSnapshot, _json: &Value) -> Option<BoundingBox> {
        None
    }

    /// Where the component `json` lies in plan, for whether it is cut against a component of
    /// another kind (#316, `intersection_group.rs`): its outline as a ring and then its
    /// cut-outs, empty where they cannot be read. `None` for a kind that is cut against no
    /// other.
    fn join_plan(&self, _snapshot: &ProjectSnapshot, _json: &Value) -> Option<Vec<Vec<Vertex>>> {
        None
    }

    /// The types of the kind (Typen mit Überschreibung, ADR 0015, `types.rs`): the kind of CAD
    /// Attribute that holds them and the access to its field table, which decides which fields
    /// a type has. A value then resolves from the component before its type before the standard
    /// value of the field. `None` for a kind without types.
    fn types(&self) -> Option<&'static ComponentTypes> {
        None
    }

    /// The kinds a component of this kind is cut against where its foot or head lies in one of
    /// them (#316, `intersection_group.rs`); each is cut against it in turn, without naming
    /// this kind itself. Both kinds need a [`ComponentModule::join_plan`]. None for a kind
    /// whose foot and head are cut by no other.
    fn cut_against(&self) -> &'static [ComponentKind] {
        &[]
    }

    /// What the shape of the component `json` depends on beside its own Project Record, in the
    /// order of the cache key (ADR 0004, #549): what every component that follows its shape
    /// has in its key with its record, e.g. a slab it is cut against, a wall that hosts it.
    /// By default the CAD Attributes, Storeys and Layer its record names.
    fn shape_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        record_inputs(snapshot, json)
    }

    /// Whether a Subblock of the kind changes the shape of its host, e.g. a window by its hole in
    /// the wall (#640): it is then in the cache key of the host, and in those of the hosts
    /// above as long as each of them changes the shape of its own.
    fn shapes_host(&self) -> bool {
        false
    }

    /// Everything the cache key of the typed parameters of the component `json` holds after
    /// its own Project Record, in its order (ADR 0004, #549): the key changes when one of them
    /// changes and with no other. `partners` are the IDs of the components it is cut against
    /// ([`crate::JoinBody`]). By default its [`ComponentModule::shape_inputs`], the
    /// partners with theirs and what in it changes its shape
    /// ([`ComponentModule::shapes_host`]).
    fn cache_inputs(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        partners: &[String],
    ) -> Vec<CacheInput> {
        let mut inputs = self.shape_inputs(snapshot, json);
        inputs.extend(met_inputs(snapshot, partners));
        inputs.extend(hosted_inputs(snapshot, json));
        inputs
    }

    /// The IDs of the components among the [`ComponentModule::cache_inputs`] of the component
    /// `json` that no record names, but a search in the project finds, e.g. the openings a wall
    /// hosts: after a change of any record the search may find others, so the derived model
    /// asks again and derives the component where the answer is another one (#631,
    /// [`crate::DerivedModel::after`]). The answers are only compared with each other. Where
    /// several searches make one, an empty ID stands between what each found, so that a component
    /// another search finds now is another answer. `None` for a component nothing is searched
    /// for. By default what in it changes its shape, like the default of
    /// [`ComponentModule::cache_inputs`]: a module with its own inputs there names here whatever
    /// of them is searched for.
    fn searched_components(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<String>> {
        Some(hosted_ids(snapshot, string_field(json, "id")?))
    }

    /// What [`ComponentModule::cache_inputs`] is for the typed parameters, for the cache keys of
    /// its bounding box and its quantities
    /// ([`crate::derive_project_outputs`]): by default its CAD Attributes and
    /// its hosts up to its topmost Block.
    fn output_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        cache_inputs::output_inputs(snapshot, json)
    }

    /// Where the body of the component `json` lies in plan (#520), for the criteria
    /// `insideArea` and `touchesArea`: one part or more, none where its values are unreadable.
    /// The rectangle of its bounding box for a kind that does not know better.
    fn plan_parts(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
        self.bounding_box(snapshot, json)
            .iter()
            .map(PlanPart::of_box)
            .collect()
    }

    /// How detailed the floor plan can draw the components of the kind (#589), in the order of
    /// the choice the Modellansichtsoptionen offer for it (`model_view_options.rs`);
    /// [`PlanDisplay::Detailed`] is among them and the standard. The lines of each stage make
    /// the geometry. None for a kind that is always drawn the same.
    fn plan_displays(&self) -> &'static [PlanDisplay] {
        &[]
    }

    /// The quantities of the component `json` by name, e.g. `length` and `volume` of a wall,
    /// rounded to 1e-6, beside the `count` every 3D Object has. What needs typed parameters
    /// takes them from `derived`, the derived model of `snapshot`.
    fn quantities(
        &self,
        _snapshot: &ProjectSnapshot,
        _json: &Value,
        _derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        BTreeMap::new()
    }

    /// Whether the Bauteil-Liste shows the [`ComponentModule::quantities`] of the kind.
    fn lists_quantities(&self) -> bool {
        false
    }
}

/// The module of the Component Kind `kind`, the registry of all kinds; `None` for an unknown
/// one ([`ComponentKind::Other`]).
pub fn component_module(kind: &ComponentKind) -> Option<&'static dyn ComponentModule> {
    match kind {
        ComponentKind::Wall => Some(&wall::Wall),
        ComponentKind::Slab => Some(&slab::Slab),
        ComponentKind::Window => Some(&window::Window),
        ComponentKind::Door => Some(&door::Door),
        ComponentKind::Freeform => Some(&freeform::Freeform),
        ComponentKind::GenericObject => Some(&generic_object::GenericObject),
        ComponentKind::Part => Some(&part::Part),
        ComponentKind::Stair => Some(&stair::Stair),
        ComponentKind::Other(_) => None,
    }
}
