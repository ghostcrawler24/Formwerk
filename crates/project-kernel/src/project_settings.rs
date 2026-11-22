//! The Project Settings (Projekt-Einstellungen) in `project.json`: the project name `name`
//! and the object `settings` with `units`, `projectInfo`, `referenceElevation` and
//! `minimumSlope` (#314, the least slope of a flat roof in per cent), `minimumDoorClearWidth`
//! (#347) and `pocketClearance` (#443, the clearance of a wall pocket), and
//! „Projekt-Einstellungen ändern“ (`ChangeProjectSettings`).
//!
//! Missing fields take the defaults (m, m², m³ with 2 decimals, degrees with 1, reference
//! elevation 0, minimum slope 1.5 %); a value the kernel does not know is a Validation Error. Like the Main Node
//! of a tool, the settings are described as a parameter list, whose keys are their paths
//! below `settings` (`units.length`), except `name`, the project name at the top. Lengths are
//! stored in metres whatever the length unit is, so a new unit changes no component record.

use serde_json::Value;

use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, ParameterSchema, SchemaField};
use crate::validation::ValidationDiagnostic;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

const PROJECT_RECORD: &str = "project.json";

/// The most decimals a unit may be shown with.
const MAX_DECIMALS: u32 = 6;

/// The Project Settings of a project, with the defaults for what `project.json` lacks or
/// holds an invalid value for (which validation reports).
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectSettings {
    /// The project name, `name` of `project.json`.
    pub name: String,
    /// `settings.projectInfo.address`.
    pub address: Option<String>,
    /// `settings.projectInfo.client`, the Bauherr.
    pub client: Option<String>,
    /// `settings.referenceElevation`: the height of ±0.00 above sea level, in metres.
    pub reference_elevation: f64,
    pub units: ProjectUnits,
    /// `settings.minimumSlope` (#314): the least slope of a flat roof in per cent below which
    /// validation warns; 1.5 by default.
    pub minimum_slope: f64,
    /// `settings.minimumDoorClearWidth` (#347): the least clear width of a door in metres
    /// below which validation gives the hint „schmale Tür“; 0.80 by default.
    pub minimum_door_clear_width: f64,
    /// `settings.pocketClearance` (#443): the clearance of a wall pocket on either side of the
    /// leaf of a pocket door in metres, by which the pocket is thicker than the leaf; 0.01 by
    /// default.
    pub pocket_clearance: f64,
}

/// The default of `settings.minimumSlope`, in per cent.
const MINIMUM_SLOPE: f64 = 1.5;

/// The default of `settings.minimumDoorClearWidth`, in metres.
const MINIMUM_DOOR_CLEAR_WIDTH: f64 = 0.8;

/// The default of `settings.pocketClearance`, in metres.
const POCKET_CLEARANCE: f64 = 0.01;

/// `settings.units`: the units lengths, areas, volumes and angles are entered and shown
/// in, each with its decimals. Stored is always m, m², m³ and degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectUnits {
    pub length: LengthUnit,
    pub length_decimals: u32,
    pub area: AreaUnit,
    pub area_decimals: u32,
    pub volume: VolumeUnit,
    pub volume_decimals: u32,
    pub angle: AngleUnit,
    pub angle_decimals: u32,
}

impl Default for ProjectUnits {
    fn default() -> Self {
        Self {
            length: LengthUnit::Metre,
            length_decimals: 2,
            area: AreaUnit::SquareMetre,
            area_decimals: 2,
            volume: VolumeUnit::CubicMetre,
            volume_decimals: 2,
            angle: AngleUnit::Degree,
            angle_decimals: 1,
        }
    }
}

/// Defines a unit enum with its keys in `project.json` and its labels.
macro_rules! unit {
    ($(#[$doc:meta])* $name:ident { $($variant:ident => $key:literal, $label:literal;)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant,)+
        }

        impl $name {
            const ALL: &'static [$name] = &[$($name::$variant,)+];

            /// The value in `project.json`, e.g. `cm`.
            pub fn key(self) -> &'static str {
                match self {
                    $($name::$variant => $key,)+
                }
            }

            fn label(self) -> &'static str {
                match self {
                    $($name::$variant => $label,)+
                }
            }

            fn parse(key: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|unit| unit.key() == key)
            }
        }
    };
}

unit!(
    /// The unit of lengths (`m`, `cm`, `mm`).
    LengthUnit {
        Metre => "m", "m";
        Centimetre => "cm", "cm";
        Millimetre => "mm", "mm";
    }
);
unit!(
    /// The unit of areas; in M3 only `m2`.
    AreaUnit {
        SquareMetre => "m2", "m²";
    }
);
unit!(
    /// The unit of volumes; in M3 only `m3`.
    VolumeUnit {
        CubicMetre => "m3", "m³";
    }
);
unit!(
    /// The unit of angles; in M3 only `deg`.
    AngleUnit {
        Degree => "deg", "Grad";
    }
);

/// The parameter list of the Project Settings, in the order of the dialog.
pub fn project_settings_parameter_list() -> Vec<ParameterDefinition> {
    project_settings_schema().parameter_list()
}

/// The fields of the Project Settings in `project.json`: each at its key below `settings`,
/// except `name`, the project name at the top. Removing the last field of an object, e.g.
/// of `settings.projectInfo`, leaves the object.
fn project_settings_schema() -> ParameterSchema {
    let fields = project_settings_definitions()
        .into_iter()
        .map(|definition| {
            let path = match definition.key.as_str() {
                "name" => "name".to_string(),
                key => format!("settings.{key}"),
            };
            SchemaField::new(definition).at(&path)
        })
        .collect();
    ParameterSchema::new("the Project Settings", fields).with_empty_objects(EmptyObjects::Keep)
}

/// The definition of each of the Project Settings, in the order of the dialog.
fn project_settings_definitions() -> Vec<ParameterDefinition> {
    let parameter = ParameterDefinition::new;
    let info = |key: &str, label: &str| ParameterDefinition {
        optional: true,
        ..parameter(key, label, ParameterGroup::ProjectInfo, ParameterKind::Text)
    };
    let choice = |options: Vec<ParameterOption>| ParameterKind::Choice(options);
    let decimals = |key: &str| ParameterDefinition {
        min: Some(ParameterBound {
            value: 0.0,
            inclusive: true,
        }),
        max: Some(ParameterBound {
            value: f64::from(MAX_DECIMALS),
            inclusive: true,
        }),
        ..parameter(
            key,
            "Nachkommastellen",
            ParameterGroup::Units,
            ParameterKind::Integer,
        )
    };
    vec![
        parameter(
            "name",
            "Projektname",
            ParameterGroup::ProjectInfo,
            ParameterKind::Text,
        ),
        info("projectInfo.address", "Adresse"),
        info("projectInfo.client", "Bauherr"),
        parameter(
            "units.length",
            "Länge",
            ParameterGroup::Units,
            choice(options(LengthUnit::ALL, LengthUnit::key, LengthUnit::label)),
        ),
        decimals("units.lengthDecimals"),
        parameter(
            "units.area",
            "Fläche",
            ParameterGroup::Units,
            choice(options(AreaUnit::ALL, AreaUnit::key, AreaUnit::label)),
        ),
        decimals("units.areaDecimals"),
        parameter(
            "units.volume",
            "Volumen",
            ParameterGroup::Units,
            choice(options(VolumeUnit::ALL, VolumeUnit::key, VolumeUnit::label)),
        ),
        decimals("units.volumeDecimals"),
        parameter(
            "units.angle",
            "Winkel",
            ParameterGroup::Units,
            choice(options(AngleUnit::ALL, AngleUnit::key, AngleUnit::label)),
        ),
        decimals("units.angleDecimals"),
        parameter(
            "referenceElevation",
            "Bezugshöhe ±0.00 über Meer",
            ParameterGroup::Elevation,
            ParameterKind::Length,
        ),
        ParameterDefinition {
            min: Some(ParameterBound {
                value: 0.0,
                inclusive: true,
            }),
            ..parameter(
                "minimumSlope",
                "Mindestgefälle Flachdach (%)",
                ParameterGroup::Slope,
                ParameterKind::Number,
            )
        },
        ParameterDefinition {
            min: Some(ParameterBound {
                value: 0.0,
                inclusive: true,
            }),
            ..parameter(
                "minimumDoorClearWidth",
                "Mindestbreite Tür, lichtes Maß",
                ParameterGroup::General,
                ParameterKind::Length,
            )
        },
        ParameterDefinition {
            min: Some(ParameterBound {
                value: 0.0,
                inclusive: true,
            }),
            ..parameter(
                "pocketClearance",
                "Spiel Wandtasche je Seite",
                ParameterGroup::General,
                ParameterKind::Length,
            )
        },
    ]
}

impl ProjectSettings {
    /// The value of each parameter of [`project_settings_parameter_list`], in its order;
    /// `None` for no address or client.
    pub fn values(&self) -> Vec<ParameterSetting> {
        let text = |text: &str| Some(ParameterValue::Text(text.to_string()));
        let number = |number: f64| Some(ParameterValue::Number(number));
        let units = &self.units;
        [
            ("name", text(&self.name)),
            (
                "projectInfo.address",
                self.address.as_deref().and_then(text),
            ),
            ("projectInfo.client", self.client.as_deref().and_then(text)),
            ("units.length", text(units.length.key())),
            (
                "units.lengthDecimals",
                number(f64::from(units.length_decimals)),
            ),
            ("units.area", text(units.area.key())),
            ("units.areaDecimals", number(f64::from(units.area_decimals))),
            ("units.volume", text(units.volume.key())),
            (
                "units.volumeDecimals",
                number(f64::from(units.volume_decimals)),
            ),
            ("units.angle", text(units.angle.key())),
            (
                "units.angleDecimals",
                number(f64::from(units.angle_decimals)),
            ),
            ("referenceElevation", number(self.reference_elevation)),
            ("minimumSlope", number(self.minimum_slope)),
            (
                "minimumDoorClearWidth",
                number(self.minimum_door_clear_width),
            ),
            ("pocketClearance", number(self.pocket_clearance)),
        ]
        .into_iter()
        .map(|(key, value)| ParameterSetting {
            key: key.to_string(),
            value,
        })
        .collect()
    }
}

/// The Project Settings of `snapshot`, each missing or invalid value replaced by its
/// default.
pub fn project_settings(snapshot: &ProjectSnapshot) -> ProjectSettings {
    let schema = project_settings_schema();
    let json = snapshot
        .record(PROJECT_RECORD)
        .and_then(ProjectRecord::json);
    let read = |key: &str| json.and_then(|json| schema.read(json, key));
    let text = |key: &str| match read(key) {
        Some(ParameterValue::Text(text)) => Some(text),
        _ => None,
    };
    let decimals = |key: &str, default: u32| {
        let key = format!("units.{key}");
        match (read(&key), schema.definition(&key)) {
            (Some(ParameterValue::Number(number)), Some(definition)) => {
                decimals_of(number, definition)
            }
            _ => None,
        }
        .unwrap_or(default)
    };
    let unit = |key: &str| text(&format!("units.{key}"));
    let default = ProjectUnits::default();
    ProjectSettings {
        name: text("name").unwrap_or_default(),
        address: text("projectInfo.address"),
        client: text("projectInfo.client"),
        reference_elevation: match read("referenceElevation") {
            Some(ParameterValue::Number(number)) => number,
            _ => 0.0,
        },
        units: ProjectUnits {
            length: unit("length")
                .as_deref()
                .and_then(LengthUnit::parse)
                .unwrap_or(default.length),
            length_decimals: decimals("lengthDecimals", default.length_decimals),
            area: unit("area")
                .as_deref()
                .and_then(AreaUnit::parse)
                .unwrap_or(default.area),
            area_decimals: decimals("areaDecimals", default.area_decimals),
            volume: unit("volume")
                .as_deref()
                .and_then(VolumeUnit::parse)
                .unwrap_or(default.volume),
            volume_decimals: decimals("volumeDecimals", default.volume_decimals),
            angle: unit("angle")
                .as_deref()
                .and_then(AngleUnit::parse)
                .unwrap_or(default.angle),
            angle_decimals: decimals("angleDecimals", default.angle_decimals),
        },
        minimum_slope: match read("minimumSlope") {
            Some(ParameterValue::Number(number)) if number >= 0.0 && number.is_finite() => number,
            _ => MINIMUM_SLOPE,
        },
        minimum_door_clear_width: match read("minimumDoorClearWidth") {
            Some(ParameterValue::Number(number)) if number >= 0.0 && number.is_finite() => number,
            _ => MINIMUM_DOOR_CLEAR_WIDTH,
        },
        pocket_clearance: match read("pocketClearance") {
            Some(ParameterValue::Number(number)) if number >= 0.0 && number.is_finite() => number,
            _ => POCKET_CLEARANCE,
        },
    }
}

/// `number` as a count of decimals: a whole number within the bounds of `definition`, from
/// 0 to [`MAX_DECIMALS`].
fn decimals_of(number: f64, definition: &ParameterDefinition) -> Option<u32> {
    (number.fract() == 0.0 && definition.allows(number)).then_some(number as u32)
}

/// The Validation Errors of `settings` in `project.json` (`json`): every value the kernel
/// does not know. Missing fields and fields it does not know are no error. The units and the
/// bounds of the decimals are those of the parameter list.
pub(crate) fn validate_project_settings(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let mut error = |message: String| {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            message,
        ));
    };
    let Some(settings) = json.get("settings") else {
        return;
    };
    let Some(settings) = settings.as_object() else {
        error("settings must be an object".to_string());
        return;
    };

    if let Some(units) = settings.get("units") {
        match units.as_object() {
            None => error("settings.units must be an object".to_string()),
            Some(units) => {
                let schema = project_settings_schema();
                for key in ["length", "area", "volume", "angle"] {
                    let keys: Vec<&str> = match schema.definition(&format!("units.{key}")) {
                        Some(ParameterDefinition {
                            kind: ParameterKind::Choice(options),
                            ..
                        }) => options.iter().map(|option| option.value.as_str()).collect(),
                        _ => continue,
                    };
                    if let Some(value) = units.get(key)
                        && !value.as_str().is_some_and(|value| keys.contains(&value))
                    {
                        error(format!(
                            "settings.units.{key} must be one of {}",
                            keys.join(", ")
                        ));
                    }
                }
                for key in [
                    "lengthDecimals",
                    "areaDecimals",
                    "volumeDecimals",
                    "angleDecimals",
                ] {
                    let Some(definition) = schema.definition(&format!("units.{key}")) else {
                        continue;
                    };
                    if units.get(key).is_some_and(|value| {
                        value
                            .as_f64()
                            .and_then(|number| decimals_of(number, definition))
                            .is_none()
                    }) {
                        error(format!(
                            "settings.units.{key} must be a whole number {}",
                            definition.bounds_text()
                        ));
                    }
                }
            }
        }
    }

    if let Some(info) = settings.get("projectInfo") {
        match info.as_object() {
            None => error("settings.projectInfo must be an object".to_string()),
            Some(info) => {
                for key in ["address", "client"] {
                    if info.get(key).is_some_and(|value| !value.is_string()) {
                        error(format!("settings.projectInfo.{key} must be a text"));
                    }
                }
            }
        }
    }

    if settings
        .get("referenceElevation")
        .is_some_and(|value| !value.as_f64().is_some_and(f64::is_finite))
    {
        error("settings.referenceElevation must be a finite number".to_string());
    }

    if settings.get("minimumSlope").is_some_and(|value| {
        !value
            .as_f64()
            .is_some_and(|number| number >= 0.0 && number.is_finite())
    }) {
        error("settings.minimumSlope must be a number of at least 0".to_string());
    }

    if settings.get("minimumDoorClearWidth").is_some_and(|value| {
        !value
            .as_f64()
            .is_some_and(|number| number >= 0.0 && number.is_finite())
    }) {
        error("settings.minimumDoorClearWidth must be a number of at least 0".to_string());
    }

    if settings.get("pocketClearance").is_some_and(|value| {
        !value
            .as_f64()
            .is_some_and(|number| number >= 0.0 && number.is_finite())
    }) {
        error("settings.pocketClearance must be a number of at least 0".to_string());
    }
}

/// The units `all` as options of a choice.
fn options<U: Copy>(
    all: &[U],
    key: fn(U) -> &'static str,
    label: fn(U) -> &'static str,
) -> Vec<ParameterOption> {
    all.iter()
        .map(|unit| ParameterOption::new(key(*unit), label(*unit)))
        .collect()
}

/// „Projekt-Einstellungen ändern“: `project.json` with the parameters of `settings` set and
/// every other field as it was, unknown ones and their order included; none if nothing
/// changes. `None` removes a field. An unknown key, a value of the wrong kind or an empty
/// project name is an invalid change; a value the list allows but the project may not have
/// (e.g. 9 decimals) is written, and validation blocks it.
pub(crate) fn change_project_settings(
    snapshot: &ProjectSnapshot,
    settings: &[ParameterSetting],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let schema = project_settings_schema();
    for setting in settings {
        schema.check(setting)?;
    }
    let record = snapshot.record(PROJECT_RECORD);
    let Some(mut json) = record.and_then(ProjectRecord::json).cloned() else {
        return Err(ProjectKernelError::invalid_change(
            "project.json is missing or no valid JSON".to_string(),
        ));
    };
    for setting in settings {
        schema.write(&mut json, setting);
    }
    let text = format_project_record(&json);
    if record.is_some_and(|record| record.text() == text) {
        return Ok(Vec::new());
    }
    Ok(vec![ChangedRecord::new(
        snapshot,
        PROJECT_RECORD,
        Some(text),
    )])
}
