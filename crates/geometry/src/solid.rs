//! Neutral description of a solid as a tree of general operations (ADR 0006): what a
//! [`GeometryEngine`](crate::GeometryEngine) tessellates. It carries no CAD-kernel types,
//! and arcs stay exact arcs until the engine triangulates them. Every face of a solid has
//! a name (ADR 0007).

use std::f64::consts::TAU;

/// A solid as a tree of operations. Each face an extrusion makes carries a name, and so
/// does the cut face of a trim; the faces of a union, difference, trim or placed solid keep the
/// names of the faces they lie on.
#[derive(Debug, Clone, PartialEq)]
pub enum Solid {
    /// A closed horizontal [`Profile`] swept along `vector` (metres): straight up for an
    /// upright wall, oblique for a leaning one. The vector points upwards (positive z).
    /// Its faces are named after `names`.
    Extrude {
        profile: Profile,
        vector: [f64; 3],
        names: FaceNames,
    },
    /// Everything inside either solid.
    Union(Box<Solid>, Box<Solid>),
    /// Everything inside the first solid and outside the second. Where the second cuts
    /// into the first, the faces carry the second solid's names.
    Difference(Box<Solid>, Box<Solid>),
    /// The part of `solid` behind `plane`, on the side its normal points away from: a cut
    /// with a plane. Where the plane cuts through the solid it makes one new face, the cut
    /// face, named `name`; its normal is the plane's. The faces the plane cuts keep their
    /// names, and a plane that misses the solid keeps all of it.
    Trim {
        solid: Box<Solid>,
        plane: Plane,
        name: String,
    },
    /// `solid` built in the coordinates of `placement` and placed with it (#439): what lies at
    /// x, y, z in them lies at the origin plus x times the x axis, y times the y axis and z
    /// times the z axis. So a profile upright in a wall, such as the arch of a window, is a
    /// horizontal profile of an extrusion in them. Its faces keep their names.
    Placed {
        solid: Box<Solid>,
        placement: Placement,
    },
}

/// Where the coordinates of a [`Solid::Placed`] lie in project coordinates (metres): an origin
/// and two axes, unit vectors at right angles; the z axis is their cross product, so the
/// coordinates are right-handed like the project's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub origin: [f64; 3],
    pub x_axis: [f64; 3],
    pub y_axis: [f64; 3],
}

impl Placement {
    /// The z axis: the cross product of the x axis and the y axis.
    pub fn z_axis(&self) -> [f64; 3] {
        let ([ax, ay, az], [bx, by, bz]) = (self.x_axis, self.y_axis);
        [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
    }

    /// The direction `vector` in the placed coordinates in project coordinates.
    pub fn vector(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let z_axis = self.z_axis();
        [0, 1, 2].map(|axis| x * self.x_axis[axis] + y * self.y_axis[axis] + z * z_axis[axis])
    }

    /// The point `point` in the placed coordinates in project coordinates.
    pub fn point(&self, point: [f64; 3]) -> [f64; 3] {
        let offset = self.vector(point);
        [0, 1, 2].map(|axis| self.origin[axis] + offset[axis])
    }

    /// The direction `vector` in project coordinates in the placed coordinates.
    pub fn local_vector(&self, vector: [f64; 3]) -> [f64; 3] {
        let dot = |axis: [f64; 3]| vector[0] * axis[0] + vector[1] * axis[1] + vector[2] * axis[2];
        [dot(self.x_axis), dot(self.y_axis), dot(self.z_axis())]
    }

    /// The point `point` in project coordinates in the placed coordinates.
    pub fn local_point(&self, point: [f64; 3]) -> [f64; 3] {
        self.local_vector([0, 1, 2].map(|axis| point[axis] - self.origin[axis]))
    }

    /// The placement `inner`, given in these placed coordinates, in project coordinates: of a
    /// placed solid inside a placed solid.
    pub fn then(&self, inner: &Placement) -> Placement {
        Placement {
            origin: self.point(inner.origin),
            x_axis: self.vector(inner.x_axis),
            y_axis: self.vector(inner.y_axis),
        }
    }
}

/// A plane through `point` with the normal `normal` in project coordinates (metres). The
/// normal may have any length but zero; it points to the plane's front, the side a
/// [`Solid::Trim`] cuts away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// A point on the plane.
    pub point: [f64; 3],
    /// Normal of the plane, towards its front.
    pub normal: [f64; 3],
}

impl Plane {
    /// Distance of `point` from the plane in metres: positive in front of it, negative
    /// behind it. Not a number for a plane whose normal has no length.
    pub fn signed_distance(&self, point: [f64; 3]) -> f64 {
        let [nx, ny, nz] = self.normal;
        let offset = [0, 1, 2].map(|axis| point[axis] - self.point[axis]);
        (offset[0] * nx + offset[1] * ny + offset[2] * nz) / (nx * nx + ny * ny + nz * nz).sqrt()
    }
}

/// The names of the faces of an extrusion ([`Solid::Extrude`]): neutral texts the engine
/// carries through to the groups of the display mesh (ADR 0007). The engine knows no
/// building element; `geometry` names the faces of a wall's layers after its Element Sides
/// ([`WallBody::layer_solids`](crate::WallBody::layer_solids)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceNames {
    /// Name of the face each segment of the profile sweeps, one per segment, in their
    /// order.
    pub edges: Vec<String>,
    /// Name of the face that closes the extrusion at the bottom, the profile itself.
    pub bottom: String,
    /// Name of the face that closes the extrusion at the top, the profile moved by the
    /// vector.
    pub top: String,
}

impl Solid {
    /// The names of the solid's faces, each once, in the order they first appear: every
    /// extrusion with the names of its edges in order, then its bottom and its top; the
    /// first solid of a union or difference before the second; the trimmed solid before
    /// the cut face of a trim. The groups of a display mesh follow this order.
    pub fn face_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        self.collect_face_names(&mut names);
        names
    }

    fn collect_face_names<'a>(&'a self, names: &mut Vec<&'a str>) {
        match self {
            Self::Extrude {
                names: face_names, ..
            } => {
                let all = face_names
                    .edges
                    .iter()
                    .chain([&face_names.bottom, &face_names.top]);
                for name in all {
                    if !names.contains(&name.as_str()) {
                        names.push(name);
                    }
                }
            }
            Self::Union(first, second) | Self::Difference(first, second) => {
                first.collect_face_names(names);
                second.collect_face_names(names);
            }
            Self::Trim { solid, name, .. } => {
                solid.collect_face_names(names);
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            Self::Placed { solid, .. } => solid.collect_face_names(names),
        }
    }
}

/// A closed 2D outline of line and arc segments in the horizontal plane at height `z`:
/// it starts at `start`, every segment runs from the end of the one before it to its own
/// `end`, and the last segment ends at `start` again. It may run clockwise or
/// counter-clockwise. Coordinates are project coordinates in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Height of the plane the profile lies in.
    pub z: f64,
    /// Point the first segment starts from and the last one ends at.
    pub start: [f64; 2],
    /// The segments in order.
    pub segments: Vec<Segment>,
}

/// One segment of a [`Profile`], starting where the segment before it ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    /// A straight line to `end`.
    Line { end: [f64; 2] },
    /// The circular arc that passes `through` on its way to `end`.
    Arc { through: [f64; 2], end: [f64; 2] },
}

impl Segment {
    /// The point the segment ends at.
    pub fn end(&self) -> [f64; 2] {
        match *self {
            Self::Line { end } | Self::Arc { end, .. } => end,
        }
    }
}

/// Circle through three points: centre and radius, or `None` if the points lie on one
/// line.
pub fn circle_through(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> Option<([f64; 2], f64)> {
    let [bx, by] = [b[0] - a[0], b[1] - a[1]];
    let [cx, cy] = [c[0] - a[0], c[1] - a[1]];
    let denominator = 2.0 * (bx * cy - by * cx);
    if denominator == 0.0 || !denominator.is_finite() {
        return None;
    }
    let (b_squared, c_squared) = (bx * bx + by * by, cx * cx + cy * cy);
    let ux = (cy * b_squared - by * c_squared) / denominator;
    let uy = (bx * c_squared - cx * b_squared) / denominator;
    let centre = [a[0] + ux, a[1] + uy];
    Some((centre, ux.hypot(uy)))
}

/// An arc worked out from its three points: centre, radius, the angle of its start seen
/// from the centre and the signed angle it sweeps (positive counter-clockwise).
struct ArcGeometry {
    centre: [f64; 2],
    radius: f64,
    start_angle: f64,
    sweep: f64,
}

impl ArcGeometry {
    fn new(start: [f64; 2], through: [f64; 2], end: [f64; 2]) -> Option<Self> {
        let (centre, radius) = circle_through(start, through, end)?;
        let angle = |[x, y]: [f64; 2]| (y - centre[1]).atan2(x - centre[0]);
        let start_angle = angle(start);
        let counter_clockwise = |to: [f64; 2]| (angle(to) - start_angle).rem_euclid(TAU);
        let (to_through, to_end) = (counter_clockwise(through), counter_clockwise(end));
        let sweep = if to_through < to_end {
            to_end
        } else {
            to_end - TAU
        };
        Some(Self {
            centre,
            radius,
            start_angle,
            sweep,
        })
    }

    fn point(&self, angle: f64) -> [f64; 2] {
        [
            self.centre[0] + self.radius * angle.cos(),
            self.centre[1] + self.radius * angle.sin(),
        ]
    }
}

impl Profile {
    /// A profile of straight lines through `corners`, closed back to the first corner.
    pub fn polygon(z: f64, corners: &[[f64; 2]]) -> Self {
        Self {
            z,
            start: corners.first().copied().unwrap_or_default(),
            segments: corners
                .iter()
                .skip(1)
                .chain(corners.first())
                .map(|&end| Segment::Line { end })
                .collect(),
        }
    }

    /// Each segment with the point it starts from.
    pub fn edges(&self) -> impl Iterator<Item = ([f64; 2], Segment)> + '_ {
        let starts = std::iter::once(self.start).chain(self.segments.iter().map(Segment::end));
        starts.zip(self.segments.iter().copied())
    }

    /// Whether the last segment ends exactly where the first one starts.
    pub fn is_closed(&self) -> bool {
        self.segments
            .last()
            .is_some_and(|segment| segment.end() == self.start)
    }

    /// Signed area enclosed by the closed profile in square metres: positive if it runs
    /// counter-clockwise seen from above, negative if clockwise. Arcs count exactly.
    pub fn area(&self) -> f64 {
        self.edges()
            .map(|(from, segment)| {
                let to = segment.end();
                let chord = (from[0] * to[1] - to[0] * from[1]) / 2.0;
                let bulge = match segment {
                    Segment::Line { .. } => 0.0,
                    Segment::Arc { through, end } => ArcGeometry::new(from, through, end)
                        .map_or(0.0, |arc| {
                            arc.radius * arc.radius / 2.0 * (arc.sweep - arc.sweep.sin())
                        }),
                };
                chord + bulge
            })
            .sum()
    }

    /// The same outline running the other way round.
    pub fn reversed(&self) -> Self {
        let points: Vec<[f64; 2]> = self.edges().map(|(from, _)| from).collect();
        Self {
            z: self.z,
            start: self.start,
            segments: self
                .segments
                .iter()
                .zip(&points)
                .rev()
                .map(|(segment, &from)| match *segment {
                    Segment::Line { .. } => Segment::Line { end: from },
                    Segment::Arc { through, .. } => Segment::Arc { through, end: from },
                })
                .collect(),
        }
    }

    /// Corners of the profile with every arc split into chords no farther than
    /// `chord_tolerance` from the arc, starting at `start`, without repeating it at the
    /// end. The chords' corners lie on the arc.
    pub fn polyline(&self, chord_tolerance: f64) -> Vec<[f64; 2]> {
        let mut corners = Vec::new();
        for (from, segment) in self.edges() {
            corners.push(from);
            if let Segment::Arc { through, end } = segment {
                let Some(arc) = ArcGeometry::new(from, through, end) else {
                    continue;
                };
                // A chord over the angle φ lies r · (1 − cos(φ / 2)) from the arc.
                let largest_step = 2.0 * (1.0 - (chord_tolerance / arc.radius).min(1.0)).acos();
                let steps = (arc.sweep.abs() / largest_step).ceil().max(1.0) as usize;
                corners.extend((1..steps).map(|step| {
                    arc.point(arc.start_angle + arc.sweep * step as f64 / steps as f64)
                }));
            }
        }
        corners
    }
}
