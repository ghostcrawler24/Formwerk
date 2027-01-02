use std::fs;
use std::io::ErrorKind;
use std::path::Path;

mod ai_access;
mod appearance;
mod axis_arc;
mod block_move;
mod branch_codes;
mod cad_attribute_change;
mod cad_attribute_table;
mod cad_attributes;
mod cad_validation;
mod change_application;
mod change_description;
mod change_summary;
mod changed_entities;
mod checked_objects;
mod clipboard;
mod comment_thread;
mod component;
mod component_copies;
mod component_kind;
mod component_list;
mod connection;
mod corner_join;
mod corner_move;
mod creation;
mod criteria;
mod deletion;
mod derivation;
mod derived_model;
mod derived_outputs;
mod door_creation;
mod file_stamp;
mod floor_plan_view;
mod freeform_migration;
mod general_material;
mod hashing;
mod hatch_orientation;
mod host_chain;
mod id_aliases;
mod id_counters;
mod id_migration;
mod id_rewrite;
mod id_scheme;
mod intersection_group;
mod layer_lock;
mod layer_states;
mod line_types;
mod merge;
mod model_view_options;
mod moving;
mod note;
mod numerical_interpretation;
mod object_parameters;
mod opening_creation;
mod opening_fit;
mod opening_flip;
mod opening_move;
mod opening_multiply;
mod opening_rehost;
mod opening_type_values;
mod override_rules;
mod parameter_schema;
mod part_promotion;
mod pen_sets;
mod plan_area;
mod plan_attributes;
pub mod plane;
pub mod polygon;
mod project_settings;
mod provenance;
mod record_diff;
mod record_files;
mod record_folder;
mod record_replacement;
mod reference_side_switch;
mod renovation_filters;
mod representation;
mod restoration;
mod saved_view;
mod side_surfaces;
mod slab_creation;
mod slab_cutout;
mod slab_edit;
mod slab_from_walls;
mod slab_polygon;
mod slab_slope;
mod snapshot_index;
mod snapshot_reads;
mod split_objects;
mod stair_creation;
mod storey_change;
mod storey_move;
mod surface_catalog;
mod transform;
mod validation;
mod view_migration;
mod view_override;
mod walking_line_edit;
mod wall_adjust;
mod wall_creation;
mod wall_curve;
mod wall_offset;
mod wall_split;
mod wall_trim;
mod window_creation;
mod writing;

pub use ai_access::{AiAccess, AiLock, LockedForAi, objects_locked_for_ai};
pub use appearance::Appearance;
pub use axis_arc::AxisArc;
pub use block_move::MoveIntoBlock;
pub use branch_codes::{
    BRANCH_CODES_RECORD, branch_code_of, branch_codes, branch_codes_text_with, parse_branch_codes,
    suggest_branch_code,
};
pub use cad_attribute_change::{
    CadAttributeEdit, cad_attribute_parameter_list, cad_attribute_record_path,
    cad_attribute_usages, cad_attribute_values, new_cad_attribute_values, objects_on_hidden_layers,
    objects_on_layers_hidden_in, objects_on_locked_layers, objects_on_wireframe_layers, own_values,
    supplied_cad_attribute_values,
};
pub use cad_attributes::{
    BUILTIN_TEXTURES, CadAttributeKind, LayerKind, cad_attributes_of, wall_layer,
};
pub use change_application::{
    ChangeCheck, ChangeOutcome, ChangeSource, ChangeStatus, ChangedRecord, NewSlab, NewWall,
    ProjectChange, apply_change, apply_change_from, apply_change_to, apply_change_with_report,
    apply_change_with_scheme, check_change, check_change_with_report, complete_loaded_project,
};
pub use change_description::{ChangeDescription, new_errors};
pub use change_summary::{
    ChangeEntry, ChangeOperation, ChangeRecordPaths, ChangeSummary, WarningReference,
    summarize_checked_change, summarize_project_change, summarize_project_change_with_runs,
};
pub use clipboard::Clipboard;
pub use comment_thread::{
    CommentEntry, CommentIssueLink, CommentReply, CommentResolution, CommentThread, NewComment,
    NewCommentEntry,
};
pub use component::cache_inputs::CacheInput;
pub use component::description::{
    MAX_CHARACTERS as MAX_DESCRIPTION_CHARACTERS, object_description,
};
pub use component::opening::Protrusion;
pub use component::opening::corner::OpeningCorner;
pub use component::opening::details::{
    OpeningDetail, opening_detail_of_mesh_group, opening_details, promoted_details,
};
pub use component::opening::reveal::OpeningReveal;
pub use component::opening::shape::{OpeningShape, OutlineKind, ShapeOutline};
pub use component::opening::typed::{
    DivisionBar, DivisionField, DoorFrame, DoorFrameKind, DoorKind, DoorLeaf, DoorParts,
    FieldHinge, FieldOperation, LeafCutout, LeafKind, LeafPanels, OpeningKind, OpeningParameters,
    Sliding, SlidingKind, SwingArc, SwingSymbol, WallPocket, WallSide, WindowDivision, WindowFrame,
    WindowGlazing, WindowParts, WindowSill, derive_opening_parameters,
};
pub use component::renovation::{
    PLAN_COLORS as RENOVATION_PLAN_COLORS, objects_with_renovation_status,
    plan_status as renovation_plan_status,
};
pub use component::slab::cover_hatch::{CoverHatch, CoverHatchOrientation};
pub use component::slab::outline::{OutlinePoint, vertices as outline_vertices};
pub use component::slab::slopes::SlabSlope;
pub use component::slab::typed::{SlabParameters, derive_slab_parameters};
pub use component::stair::flight::{FlightEdge, StairFlight, WoundStep};
pub use component::stair::flight_parts::StairWedge;
pub use component::stair::handrail::StairRail;
pub use component::stair::layout::{
    StairForm, StairLanding, StairLayout, StairLayoutError, StairRise, StairRun, StairShape,
    StairStep, WalkingLineSide,
};
pub use component::stair::parts::{StairFace, StairLevel, StairPart, StairSection};
pub use component::stair::spiral::{SpiralTurn, StairColumn, StairSpiral};
pub use component::stair::typed::{
    StairConstruction, StairHandrail, StairMaterial, StairParameters, StairPlate, StairSides,
    StairStringer, StairTread, derive_stair_parameters,
};
pub use component::types::{ComponentTypes, ValueOrigin, parameter_origins};
pub use component::wall::fields::wall_fields;
pub use component::{ComponentModule, CriteriaValues, component_module};
pub use component_kind::{ComponentKind, ComponentRole};
pub use connection::{WallConnections, WallEnd, WallEndRef};
pub use corner_move::CornerMove;
pub use creation::create_project;
pub use criteria::{Criterion, criterion_fields, select_by_criteria};
pub use derivation::{
    DerivedOutputKind, DerivedOutputMetadata, Emission, ReferenceSide, Surface, WallLayer,
    WallParameters, derive_surfaces, derive_wall_parameters,
};
pub use derived_model::{DerivedAgain, DerivedModel};
pub use derived_outputs::{
    BoundingBox, DerivedProjectOutputs, GeneratedViewGeometry, ObjectBoundingGeometry,
    QuantitySummary, component_quantities, derive_project_outputs,
};
pub use door_creation::NewDoor;
pub use freeform_migration::{
    freeform_ids, has_old_freeforms, is_old_freeform, migrate_freeforms,
    migrate_freeforms_in_folder, with_freeforms_as_in, with_migrated_freeforms,
};
pub use hatch_orientation::{HatchFrame, HatchOrientation};
pub use host_chain::HostChain;
pub use id_aliases::{IdAlias, id_aliases};
pub use id_migration::migrate_to_branch_ids;
pub use id_rewrite::{OldId, rename_ids, renamed_id_line, with_renamed_ids};
pub use id_scheme::{
    BRANCH_ID_ALPHABET, BRANCH_ID_RANDOM_LENGTH, IdForm, IdRandom, IdScheme, is_branch_code,
    is_branch_id,
};
pub use intersection_group::JoinBody;
pub use layer_states::LayerStates;
pub use line_types::{Dash, LineType, LineTypeKind, LineTypeScale, derive_line_types};
pub use merge::{ArrivalInMain, IdMove, MainId, arrive_in_main};
pub use merge::{
    MergeAnswer, MergeError, MergeFix, MergeInfo, MergeItem, MergeItemKind, MergeItemStatus,
    MergeLog, MergeLogKind, MergeMark, MergeOutcome, MergePreview, MergeResult, MergeResultEntry,
    MergeResultOperation, MergeSession, MergeSide, MergeState, ParameterConflict, Renumbering,
    TakeOver, base_with_take_overs, current_id, read_merge_logs, resolve_old_id,
    revert_merge_outcome, write_merge_outcome,
};
pub use merge::{MergePart, OtherFiles};
pub use model_view_options::{ModelViewSettings, PlanDisplay, model_view_options};
pub use note::{NewNote, Note, NoteEdit};
pub use object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, TableGrid, applicable_settings,
    check_tool_setting, object_parameter_list, object_parameters, parameter_list,
    parameter_record_path, preset_parameter_list, surfaces_by_side, tool_standard_values,
};
pub use opening_creation::OpeningAnchor;
pub use opening_flip::{OpeningFlip, OpeningFlipKind};
pub use opening_move::OpeningMove;
pub use opening_multiply::MultiplyOpening;
pub use opening_rehost::OpeningRehost;
pub use opening_type_values::{OpeningTypeSave, OpeningTypeValue};
pub use override_rules::OverrideRule;
pub use parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};
pub use part_promotion::{PartPromotion, details_of_opening};
pub use pen_sets::colors_by_renovation_status;
pub use plan_area::PlanPart;
pub use plan_attributes::{
    CutFill, HatchKind, HatchLine, HatchPattern, HatchScale, Pen, derive_cut_fills,
    derive_hatch_patterns, derive_pens,
};
pub use project_settings::{
    AngleUnit, AreaUnit, LengthUnit, ProjectSettings, ProjectUnits, VolumeUnit, project_settings,
    project_settings_parameter_list,
};
pub use provenance::{
    InvalidProvenanceLine, ProvenanceDecision, ProvenanceEntry, ProvenanceMode, ProvenancePatch,
    ProvenanceResult, ProvenanceResultEntry, ProvenanceTokens, write_ai_provenance,
    write_ai_provenance_to,
};
pub use record_diff::{ParameterChange, ParameterState};
pub use record_files::{LoadedRecords, RecordFiles};
pub use record_replacement::RecordReplacement;
pub use renovation_filters::{
    renovation_filter, renovation_filter_appearances, renovation_filters, statuses_hidden_by,
};
pub use representation::load_other_files;
pub use representation::{
    AGENT_SCHEMA_FOLDER, AnnotationObject, Asset, CadAttribute, EntityKind, Object3d, ProjectIndex,
    ProjectIndexEntry, ProjectKernelError, ProjectMetadata, ProjectRecord, ProjectSnapshot,
    ProvenanceLog, Storey, View, ViewOverride, is_project_record, load_project,
};
pub use restoration::RecordRestoration;
pub use saved_view::{
    DisplayStyle, NewSavedView, SavedView, SavedViewCombination, SavedViewEdit, SavedViewSetting,
    SavedViewSettings, ViewRegion, saved_view_of,
};
pub use side_surfaces::SurfaceSide;
pub use slab_cutout::NewSlabCutout;
pub use slab_edit::{EdgeAngleSetting, OutlineOperation, OutlineRing, SlabOutlineEdit};
pub use slab_from_walls::{SlabFromWalls, WallEdge};
pub use slab_slope::{NewSlope, SlabSlopeEdit, SlopeOperation};
pub use stair_creation::NewStair;
pub use storey_change::StoreyEntry;
pub use transform::{ObjectTransform, Transformation};
pub use validation::{
    ValidationDiagnostic, ValidationReport, ValidationRuns, ValidationSeverity, ValidationStatus,
    validate_project,
};
pub use view_migration::{
    ViewIds, migrate_views, migrate_views_in_folder, needs_view_migration, with_views_as_in,
};
pub use view_override::{
    ViewOverrideReset, ViewOverrideSetting, view_of_component, view_override_appearances,
    view_override_parameter_list, view_override_record_path, view_override_values,
};
pub use walking_line_edit::{WalkingLineEdit, WalkingLineOperation};
pub use wall_adjust::{WallAdjust, parallel_to_target};
pub use wall_creation::WallChain;
pub use wall_curve::WallCurve;
pub use wall_split::WallSplit;
pub use wall_trim::WallTrim;
pub use window_creation::NewWindow;

pub fn validate_project_path(
    source: impl AsRef<Path>,
) -> Result<ValidationReport, ProjectKernelError> {
    let snapshot = load_project(source)?;
    Ok(validate_project(&snapshot))
}

/// Required Project Records (`project.json`, `storeys.json`) that the folder `source`
/// lacks, in the order [`validate_project`] reports them. A folder that lacks any of them
/// is no Formwerk project. Only these paths are looked up, so the question is cheap for
/// any folder; whether the records are valid is up to validation.
pub fn missing_required_records(
    source: impl AsRef<Path>,
) -> Result<Vec<&'static str>, ProjectKernelError> {
    let root = source.as_ref();
    representation::require_directory(root)?;

    let mut missing = Vec::new();
    for relative_path in validation::REQUIRED_PROJECT_RECORDS {
        let path = root.join(relative_path);
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => missing.push(relative_path),
            Err(error) if error.kind() == ErrorKind::NotFound => missing.push(relative_path),
            Err(source) => return Err(ProjectKernelError::ReadPath { path, source }),
        }
    }
    Ok(missing)
}

pub fn format_project_record_path(path: &Path) -> String {
    let components = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .filter(|component| !component.is_empty())
        .collect::<Vec<_>>();

    if components.is_empty() {
        ".".to_string()
    } else {
        components.join("/")
    }
}
