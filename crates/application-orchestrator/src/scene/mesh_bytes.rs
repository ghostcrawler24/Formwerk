//! The binary format of display meshes (#619): the answer of the command `meshes(keys)`, and
//! what the disk cache is to hold. The UI reads it in `app/src/backend/MeshBytes.ts`, the Golden
//! File `app/tests/parity/meshes.bin` keeps both together.
//!
//! Everything is little endian, one after the other:
//!
//! 1. the identifier [`IDENTIFIER`], `FWMB`
//! 2. the version of the format as u32, [`VERSION`]
//! 3. the length of the header in bytes as u32, without the filling
//! 4. the header, JSON in UTF-8 ([`Header`]), then zeros up to the next multiple of 4 bytes
//! 5. the numbers, 4 bytes each: of each mesh, in the order of the header, its positions and
//!    normals (f32), its indices (u32) and its model edges (f32); then of each floor plan its
//!    positions (f32) and indices (u32)
//!
//! There are two kinds of layers: the meshes of the bodies in 3D (`meshes` in the header, by Mesh
//! Key) and the triangles of the floor plan of a component, the kind „Plan“ (`plans`, by
//! Plan-Geometrie-Schlüssel, #662). These have two coordinates per vertex, counted from the
//! `anchor`, which stands in the header as f64, and no normals and edges; the header names their
//! `areas` only where an outline has cut-outs (#664). Without any plan, the header
//! does not name `plans`: the bytes of bodies are what they were before there were plans, and a
//! reader from then refuses the others as too long.
//!
//! So every section starts at a multiple of 4 bytes, and the UI lays its typed arrays on the
//! bytes without copying them. The sections follow each other without a gap up to the end; bytes
//! that do not fit this are refused. Whoever changes the format so that an older reader would take
//! the bytes for something else raises [`VERSION`].

use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::mesh_store::{FoundMeshes, MeshGeometry};
use super::plan_geometry::{PlanGeometry, PlanPolygon};
use super::types::SceneFaceGroup;

/// What the bytes start with.
const IDENTIFIER: [u8; 4] = *b"FWMB";

/// The version of the format, the only one it reads.
const VERSION: u32 = 1;

/// The bytes before the header: identifier, version and length of the header.
const BEFORE_HEADER: usize = 12;

/// The bytes of a number.
const NUMBER: usize = 4;

/// The JSON header.
#[derive(Serialize, Deserialize)]
struct Header<'a> {
    meshes: Vec<HeaderMesh<'a>>,
    /// The keys asked for that nobody knows.
    missing: Cow<'a, [String]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    plans: Vec<HeaderPlan<'a>>,
}

/// A mesh in the header.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeaderMesh<'a> {
    mesh_key: Cow<'a, str>,
    groups: Cow<'a, [SceneFaceGroup]>,
    positions: Section,
    normals: Section,
    indices: Section,
    edges: Section,
}

/// The floor plan of a component in the header.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeaderPlan<'a> {
    geometry_key: Cow<'a, str>,
    anchor: [f64; 2],
    fills: Cow<'a, [PlanPolygon]>,
    outlines: Cow<'a, [PlanPolygon]>,
    /// Only if they are not the `outlines`.
    #[serde(default, skip_serializing_if = "<[PlanPolygon]>::is_empty")]
    areas: Cow<'a, [PlanPolygon]>,
    positions: Section,
    indices: Section,
}

/// Where the numbers of a section lie, both counted in numbers: `offset` from the first number
/// after the header.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Section {
    offset: usize,
    length: usize,
}

/// Why bytes are no meshes. The text is for the user, like that of the other errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshBytesError {
    /// They do not start with the identifier.
    UnknownFormat,
    /// They have another version of the format.
    OtherVersion { found: u32 },
    /// They end before the header or the numbers do.
    Truncated,
    /// The header cannot be read or its lengths do not fit together; `reason` says what.
    Damaged { reason: String },
}

impl fmt::Display for MeshBytesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFormat => formatter.write_str("Das sind keine Mesh-Daten von Formwerk."),
            Self::OtherVersion { found } => write!(
                formatter,
                "Die Mesh-Daten haben die Formatversion {found}, lesbar ist nur {VERSION}."
            ),
            Self::Truncated => formatter.write_str("Die Mesh-Daten sind unvollständig."),
            Self::Damaged { reason } => {
                write!(formatter, "Die Mesh-Daten sind beschädigt: {reason}.")
            }
        }
    }
}

impl Error for MeshBytesError {}

fn damaged(reason: impl Into<String>) -> MeshBytesError {
    MeshBytesError::Damaged {
        reason: reason.into(),
    }
}

impl FoundMeshes {
    /// The meshes in the binary format, see the module.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut count = 0;
        let mut section = |length: usize| {
            let offset = count;
            count += length;
            Section { offset, length }
        };
        let header = Header {
            meshes: self
                .meshes
                .iter()
                .map(|(mesh_key, geometry)| HeaderMesh {
                    mesh_key: mesh_key.into(),
                    groups: (&geometry.groups).into(),
                    positions: section(geometry.positions.len()),
                    normals: section(geometry.normals.len()),
                    indices: section(geometry.indices.len()),
                    edges: section(geometry.edges.len()),
                })
                .collect(),
            missing: (&self.missing).into(),
            plans: self
                .plans
                .iter()
                .map(|(geometry_key, geometry)| HeaderPlan {
                    geometry_key: geometry_key.into(),
                    anchor: geometry.anchor,
                    fills: (&geometry.fills).into(),
                    outlines: (&geometry.outlines).into(),
                    areas: (&geometry.areas).into(),
                    positions: section(geometry.positions.len()),
                    indices: section(geometry.indices.len()),
                })
                .collect(),
        };
        let header = serde_json::to_vec(&header).expect("the header serializes");
        let header_length = u32::try_from(header.len()).expect("the header is below 4 GB");
        let first_number = first_number(header.len());

        let mut bytes = Vec::with_capacity(first_number + count * NUMBER);
        bytes.extend(IDENTIFIER);
        bytes.extend(VERSION.to_le_bytes());
        bytes.extend(header_length.to_le_bytes());
        bytes.extend(header);
        bytes.resize(first_number, 0);
        for (_, geometry) in &self.meshes {
            write_numbers(&mut bytes, &geometry.positions, f32::to_le_bytes);
            write_numbers(&mut bytes, &geometry.normals, f32::to_le_bytes);
            write_numbers(&mut bytes, &geometry.indices, u32::to_le_bytes);
            write_numbers(&mut bytes, &geometry.edges, f32::to_le_bytes);
        }
        for (_, geometry) in &self.plans {
            write_numbers(&mut bytes, &geometry.positions, f32::to_le_bytes);
            write_numbers(&mut bytes, &geometry.indices, u32::to_le_bytes);
        }
        bytes
    }

    /// The meshes in `bytes`, written by [`Self::to_bytes`]; an error for everything else. Until
    /// the disk cache (M28) reads its files with it, only tests do; the UI has its own reader.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, MeshBytesError> {
        let before_header = |index: usize| -> Result<[u8; 4], MeshBytesError> {
            let word = bytes.chunks_exact(4).nth(index);
            Ok(word
                .ok_or(MeshBytesError::Truncated)?
                .try_into()
                .expect("a chunk has 4 bytes"))
        };
        if before_header(0)? != IDENTIFIER {
            return Err(MeshBytesError::UnknownFormat);
        }
        let version = u32::from_le_bytes(before_header(1)?);
        if version != VERSION {
            return Err(MeshBytesError::OtherVersion { found: version });
        }
        let header_length = u32::from_le_bytes(before_header(2)?) as usize;
        let (Some(header), Some(numbers)) = (
            bytes.get(BEFORE_HEADER..BEFORE_HEADER + header_length),
            bytes.get(first_number(header_length)..),
        ) else {
            return Err(MeshBytesError::Truncated);
        };
        let header: Header =
            serde_json::from_slice(header).map_err(|error| damaged(error.to_string()))?;

        let mut numbers = Numbers { numbers, read: 0 };
        let meshes = header
            .meshes
            .into_iter()
            .map(|mesh| {
                let geometry = MeshGeometry {
                    positions: numbers.read(mesh.positions, f32::from_le_bytes)?,
                    normals: numbers.read(mesh.normals, f32::from_le_bytes)?,
                    indices: numbers.read(mesh.indices, u32::from_le_bytes)?,
                    groups: mesh.groups.into_owned(),
                    edges: numbers.read(mesh.edges, f32::from_le_bytes)?,
                };
                check_lengths(&mesh.mesh_key, &geometry)?;
                Ok((mesh.mesh_key.into_owned(), Arc::new(geometry)))
            })
            .collect::<Result<_, MeshBytesError>>()?;
        let plans = header
            .plans
            .into_iter()
            .map(|plan| {
                let geometry = PlanGeometry {
                    anchor: plan.anchor,
                    positions: numbers.read(plan.positions, f32::from_le_bytes)?,
                    indices: numbers.read(plan.indices, u32::from_le_bytes)?,
                    fills: plan.fills.into_owned(),
                    outlines: plan.outlines.into_owned(),
                    areas: plan.areas.into_owned(),
                };
                check_plan(&plan.geometry_key, &geometry)?;
                Ok((plan.geometry_key.into_owned(), Arc::new(geometry)))
            })
            .collect::<Result<_, MeshBytesError>>()?;
        numbers.finish()?;
        Ok(Self {
            meshes,
            plans,
            missing: header.missing.into_owned(),
        })
    }
}

/// Where the first number lies after a header of `header_length` bytes.
fn first_number(header_length: usize) -> usize {
    (BEFORE_HEADER + header_length).next_multiple_of(NUMBER)
}

/// Appends `values`, each as `to_bytes` gives it. The place for all is made at once, which
/// lets the compiler copy them in blocks.
fn write_numbers<T: Copy>(bytes: &mut Vec<u8>, values: &[T], to_bytes: fn(T) -> [u8; NUMBER]) {
    let start = bytes.len();
    bytes.resize(start + values.len() * NUMBER, 0);
    for (place, &value) in bytes[start..].chunks_exact_mut(NUMBER).zip(values) {
        place.copy_from_slice(&to_bytes(value));
    }
}

/// The numbers after the header, read section by section.
struct Numbers<'a> {
    numbers: &'a [u8],
    /// How many are read already.
    read: usize,
}

impl Numbers<'_> {
    /// The numbers of `section`, which must be the next one.
    fn read<T>(
        &mut self,
        section: Section,
        from_bytes: fn([u8; NUMBER]) -> T,
    ) -> Result<Vec<T>, MeshBytesError> {
        if section.offset != self.read {
            return Err(damaged("Die Abschnitte schließen nicht aneinander an"));
        }
        // `None` also for a length beyond every file.
        let end = self.read.checked_add(section.length);
        let numbers = end
            .and_then(|end| end.checked_mul(NUMBER))
            .and_then(|end| self.numbers.get(self.read * NUMBER..end))
            .ok_or(MeshBytesError::Truncated)?;
        self.read += section.length;
        Ok(numbers
            .chunks_exact(NUMBER)
            .map(|number| from_bytes(number.try_into().expect("a chunk has 4 bytes")))
            .collect())
    }

    /// Checks that no number is left.
    fn finish(self) -> Result<(), MeshBytesError> {
        if self.numbers.len() == self.read * NUMBER {
            Ok(())
        } else {
            Err(damaged("Nach dem letzten Mesh folgen weitere Bytes"))
        }
    }
}

/// Checks that the lengths of `geometry` make whole vertices, triangles and segments.
fn check_lengths(mesh_key: &str, geometry: &MeshGeometry) -> Result<(), MeshBytesError> {
    let MeshGeometry {
        positions,
        normals,
        indices,
        groups,
        edges,
    } = geometry;
    let grouped = |group: &SceneFaceGroup| {
        let end = u64::from(group.start) + u64::from(group.count);
        end <= indices.len() as u64
    };
    if positions.len() % 3 == 0
        && normals.len() == positions.len()
        && indices.len() % 3 == 0
        && edges.len() % 6 == 0
        && groups.iter().all(grouped)
    {
        Ok(())
    } else {
        Err(damaged(format!(
            "Die Längen des Mesh „{mesh_key}“ passen nicht zusammen"
        )))
    }
}

/// Checks that the lengths of `geometry` make whole points and triangles and that its polygons lie
/// in them.
fn check_plan(geometry_key: &str, geometry: &PlanGeometry) -> Result<(), MeshBytesError> {
    let PlanGeometry {
        anchor: _,
        positions,
        indices,
        fills,
        outlines,
        areas,
    } = geometry;
    let vertices = positions.len() / 2;
    let within = |start: u32, count: u32, length: usize| {
        u64::from(start) + u64::from(count) <= length as u64
    };
    let lies_in = |polygon: &PlanPolygon| {
        within(polygon.first_vertex, polygon.vertex_count, vertices)
            && within(polygon.start, polygon.count, indices.len())
            && polygon.count % 3 == 0
    };
    if positions.len() % 2 == 0
        && indices.len() % 3 == 0
        && (areas.is_empty() || areas.len() == outlines.len())
        && fills.iter().chain(outlines).chain(areas).all(lies_in)
    {
        Ok(())
    } else {
        Err(damaged(format!(
            "Die Längen des Grundrisses „{geometry_key}“ passen nicht zusammen"
        )))
    }
}
