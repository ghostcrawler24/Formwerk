//! The body of a rail of a stair's handrail (#608) from the Project Kernel's [`StairRail`]: one
//! round prism per piece of its axis, cut at either end in the planes the kernel gives
//! ([`StairRail::cuts`]), so that two pieces share the ellipse of their mitre and the rail has no
//! gap at a turn or a change of slope.

use project_kernel::StairRail;

use crate::shaped::named_alike;
use crate::{Placement, Plane, Profile, Segment, Solid};

/// How far a piece reaches beyond its cuts before they are made (metres).
const SPARE: f64 = 0.01;

/// The solid of `rail`, a union of its pieces, all its faces named `name`.
pub(crate) fn rail_solid(rail: &StairRail, name: &str) -> Solid {
    let radius = rail.radius;
    let cuts = rail.cuts();
    // The axis the halves of the profile begin at, upwards from the first piece on. Mirrored at
    // each mitre it meets there that of the piece before, so that their edges meet, too.
    let mut x_axis = [0.0, 0.0, 1.0];
    let pieces = rail.path.windows(2).enumerate().map(|(index, ends)| {
        let along = minus(ends[1], ends[0]);
        let length = dot(along, along).sqrt();
        let direction = along.map(|part| part / length);
        if index == 0 && direction[0].hypot(direction[1]) < 1e-6 {
            // The rail begins upright, along that axis.
            x_axis = [1.0, 0.0, 0.0];
        }
        if index > 0 {
            let mitre = cuts[index];
            x_axis = minus(x_axis, scaled(mitre, 2.0 * dot(x_axis, mitre)));
        }
        x_axis = unit(minus(x_axis, scaled(direction, dot(x_axis, direction))));
        let placement = Placement {
            origin: ends[0],
            x_axis,
            y_axis: cross(direction, x_axis),
        };
        // How far a cut reaches along the piece beyond its corner at the edge of the profile.
        let [before, beyond] = [cuts[index], cuts[index + 1]].map(|cut| {
            let cosine = dot(cut, direction);
            radius * (1.0 / (cosine * cosine) - 1.0).max(0.0).sqrt() + SPARE
        });
        let profile = circle(-before, radius);
        let names = named_alike(&profile, name);
        let piece = Solid::Placed {
            solid: Box::new(Solid::Extrude {
                profile,
                vector: [0.0, 0.0, before + length + beyond],
                names,
            }),
            placement,
        };
        let trimmed = |solid: Solid, point: [f64; 3], normal: [f64; 3]| Solid::Trim {
            solid: Box::new(solid),
            plane: Plane { point, normal },
            name: name.to_string(),
        };
        let above = trimmed(piece, ends[0], scaled(cuts[index], -1.0));
        trimmed(above, ends[1], cuts[index + 1])
    });
    pieces
        .reduce(|first, second| Solid::Union(Box::new(first), Box::new(second)))
        .expect("the axis of a rail has at least two corners")
}

/// A circle of `radius` round the origin at the height `z`, as two halves from its point on the
/// x axis.
fn circle(z: f64, radius: f64) -> Profile {
    let half = |side: f64| Segment::Arc {
        through: [0.0, side * radius],
        end: [-side * radius, 0.0],
    };
    Profile {
        z,
        start: [radius, 0.0],
        segments: vec![half(1.0), half(-1.0)],
    }
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| a[axis] - b[axis])
}

fn scaled(vector: [f64; 3], factor: f64) -> [f64; 3] {
    vector.map(|part| part * factor)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(vector: [f64; 3]) -> [f64; 3] {
    scaled(vector, 1.0 / dot(vector, vector).sqrt())
}
