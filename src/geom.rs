//! Vector maths and the convex polyhedra the dice are cut from.
//!
//! Every die is the intersection of half-spaces `n · x <= rho`, one per face, all faces at the
//! same distance `rho` (the inradius) from the centre. The face normals fix the shape; vertices,
//! face outlines and edges are found here from the normals alone.

pub type V3 = [f64; 3];
pub type V2 = [f64; 2];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> V3 {
    let n = norm(a);
    if n < 1e-15 {
        a
    } else {
        scale(a, 1.0 / n)
    }
}
/// The part of `v` that lies in the plane with normal `n` (unit).
pub fn project_to_plane(v: V3, n: V3) -> V3 {
    sub(v, scale(n, dot(v, n)))
}

/// A 3x3 rotation as rows.
#[derive(Clone, Copy, Debug)]
pub struct Mat3(pub [[f64; 3]; 3]);

impl Mat3 {
    pub fn identity() -> Self {
        Mat3([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
    }
    pub fn apply(&self, v: V3) -> V3 {
        let m = &self.0;
        [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
    }
    /// The rotation taking unit vector `a` onto unit vector `b` (Rodrigues).
    pub fn rotate_onto(a: V3, b: V3) -> Self {
        let a = unit(a);
        let b = unit(b);
        let c = dot(a, b);
        if c > 1.0 - 1e-12 {
            return Self::identity();
        }
        if c < -1.0 + 1e-12 {
            // Half turn about any axis square to a.
            let helper = if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            let k = unit(cross(a, helper));
            // R = 2 k k^T - I
            let mut m = [[0.0; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] = 2.0 * k[i] * k[j] - if i == j { 1.0 } else { 0.0 };
                }
            }
            return Mat3(m);
        }
        let v = cross(a, b);
        let vx = [[0.0, -v[2], v[1]], [v[2], 0.0, -v[0]], [-v[1], v[0], 0.0]];
        let mut vx2 = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                vx2[i][j] = (0..3).map(|k| vx[i][k] * vx[k][j]).sum();
            }
        }
        let f = 1.0 / (1.0 + c);
        let mut m = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] = if i == j { 1.0 } else { 0.0 } + vx[i][j] + vx2[i][j] * f;
            }
        }
        Mat3(m)
    }
}

/// One flat face of a polyhedron.
#[derive(Clone, Debug)]
pub struct Face {
    /// Outward unit normal.
    pub normal: V3,
    /// Corners, counter-clockwise seen from outside.
    pub verts: Vec<V3>,
    /// Mean of the corners (on the face plane).
    pub centroid: V3,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub a: V3,
    pub b: V3,
    pub faces: [usize; 2],
}

impl Edge {
    pub fn midpoint(&self) -> V3 {
        scale(add(self.a, self.b), 0.5)
    }
}

#[derive(Clone, Debug)]
pub struct Poly {
    pub rho: f64,
    pub faces: Vec<Face>,
    pub vertices: Vec<V3>,
    pub edges: Vec<Edge>,
}

fn solve3(n: [V3; 3], d: f64) -> Option<V3> {
    let det = dot(n[0], cross(n[1], n[2]));
    if det.abs() < 1e-9 {
        return None;
    }
    // Cramer: x = d (n1×n2 + n2×n0 + n0×n1) / det
    let s = add(add(cross(n[1], n[2]), cross(n[2], n[0])), cross(n[0], n[1]));
    Some(scale(s, d / det))
}

impl Poly {
    /// The convex polyhedron `n_i · x <= rho` for every (unit) normal.
    pub fn from_normals(normals: &[V3], rho: f64) -> Poly {
        let normals: Vec<V3> = normals.iter().map(|n| unit(*n)).collect();
        let eps = 1e-7 * rho.max(1.0);
        let mut vertices: Vec<V3> = Vec::new();
        let m = normals.len();
        for i in 0..m {
            for j in i + 1..m {
                for k in j + 1..m {
                    if let Some(p) = solve3([normals[i], normals[j], normals[k]], rho) {
                        if normals.iter().all(|n| dot(*n, p) <= rho + eps)
                            && !vertices.iter().any(|q| norm(sub(*q, p)) < 1e-5 * rho)
                        {
                            vertices.push(p);
                        }
                    }
                }
            }
        }
        let mut faces = Vec::with_capacity(m);
        for n in &normals {
            let mut vs: Vec<V3> = vertices
                .iter()
                .copied()
                .filter(|v| (dot(*n, *v) - rho).abs() < 1e-5 * rho)
                .collect();
            let c = scale(vs.iter().fold([0.0; 3], |acc, v| add(acc, *v)), 1.0 / vs.len() as f64);
            let (u, w) = plane_basis(*n);
            vs.sort_by(|a, b| {
                let da = sub(*a, c);
                let db = sub(*b, c);
                let ta = dot(da, w).atan2(dot(da, u));
                let tb = dot(db, w).atan2(dot(db, u));
                ta.partial_cmp(&tb).unwrap()
            });
            faces.push(Face { normal: *n, verts: vs, centroid: c });
        }
        let mut edges: Vec<Edge> = Vec::new();
        for (fi, f) in faces.iter().enumerate() {
            let k = f.verts.len();
            for i in 0..k {
                let a = f.verts[i];
                let b = f.verts[(i + 1) % k];
                if let Some(e) = edges.iter_mut().find(|e| {
                    (norm(sub(e.a, b)) < 1e-6 * rho && norm(sub(e.b, a)) < 1e-6 * rho)
                        || (norm(sub(e.a, a)) < 1e-6 * rho && norm(sub(e.b, b)) < 1e-6 * rho)
                }) {
                    e.faces[1] = fi;
                } else {
                    edges.push(Edge { a, b, faces: [fi, usize::MAX] });
                }
            }
        }
        Poly { rho, faces, vertices, edges }
    }

    pub fn circumradius(&self) -> f64 {
        self.vertices.iter().map(|v| norm(*v)).fold(0.0, f64::max)
    }

    /// Thickness of the solid measured along face `f`'s normal: face to the farthest point
    /// on the other side (2 rho for a die with parallel opposite faces).
    pub fn thickness_along(&self, f: usize) -> f64 {
        let n = self.faces[f].normal;
        self.rho + self.vertices.iter().map(|v| -dot(n, *v)).fold(f64::MIN, f64::max)
    }

    /// Index of the face whose normal is opposite face `f`'s, if any.
    pub fn opposite(&self, f: usize) -> Option<usize> {
        let n = self.faces[f].normal;
        self.faces.iter().position(|g| dot(g.normal, n) < -1.0 + 1e-6)
    }

    /// The largest edge setback a fillet of `radius` makes on any face: how far in from the
    /// sharp edge the flat part of the face begins.
    pub fn fillet_setback(&self, radius: f64) -> f64 {
        self.edges
            .iter()
            .filter(|e| e.faces[1] != usize::MAX)
            .map(|e| {
                let c = dot(self.faces[e.faces[0]].normal, self.faces[e.faces[1]].normal).clamp(-1.0, 1.0);
                radius * (c.acos() / 2.0).tan()
            })
            .fold(0.0, f64::max)
    }
}

/// Two unit vectors (u, w) spanning the plane with normal n, with u × w = n.
pub fn plane_basis(n: V3) -> (V3, V3) {
    let helper = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let w = unit(project_to_plane(helper, n));
    let u = cross(w, n);
    (u, w)
}

/// A face's own 2D frame: origin on the face plane, `right` and `up` in the plane with
/// right × up = outward normal (so a sketch on it extrudes outward with a positive distance).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub origin: V3,
    pub right: V3,
    pub up: V3,
    pub normal: V3,
}

impl Frame {
    /// Frame on a plane with normal `n` whose `up` points along `up_hint` projected into it.
    pub fn new(origin: V3, n: V3, up_hint: V3) -> Frame {
        let n = unit(n);
        let mut up = project_to_plane(up_hint, n);
        if norm(up) < 1e-9 {
            up = plane_basis(n).1;
        }
        let up = unit(up);
        let right = cross(up, n);
        Frame { origin, right, up, normal: n }
    }
    pub fn to_2d(&self, p: V3) -> V2 {
        let d = sub(p, self.origin);
        [dot(d, self.right), dot(d, self.up)]
    }
    pub fn to_3d(&self, p: V2) -> V3 {
        add(self.origin, add(scale(self.right, p[0]), scale(self.up, p[1])))
    }
    /// The same frame moved `d` along the normal (negative: into the die).
    pub fn offset(&self, d: f64) -> Frame {
        Frame { origin: add(self.origin, scale(self.normal, d)), ..*self }
    }
    pub fn transformed(&self, r: &Mat3, t: V3) -> Frame {
        Frame {
            origin: add(r.apply(self.origin), t),
            right: r.apply(self.right),
            up: r.apply(self.up),
            normal: r.apply(self.normal),
        }
    }
}

/// Distance from point p to the line through a and b (2D).
pub fn dist_to_line(p: V2, a: V2, b: V2) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = (dx * dx + dy * dy).sqrt();
    ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / l
}

/// Smallest distance from p to the edges of a convex polygon (positive inside).
pub fn inset_distance(p: V2, poly: &[V2]) -> f64 {
    let k = poly.len();
    let mut best = f64::MAX;
    for i in 0..k {
        let a = poly[i];
        let b = poly[(i + 1) % k];
        // signed: polygon is counter-clockwise, inside is to the left
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l = (dx * dx + dy * dy).sqrt();
        let s = (dx * (p[1] - a[1]) - dy * (p[0] - a[0])) / l;
        best = best.min(s);
    }
    best
}

/// The centre of the largest circle inside a convex polygon, and its radius.
pub fn chebyshev_center(poly: &[V2]) -> (V2, f64) {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in poly {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let mut best = ([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], f64::MIN);
    let mut span = [hi[0] - lo[0], hi[1] - lo[1]];
    let mut centre = best.0;
    for _ in 0..6 {
        let steps = 24;
        for i in 0..=steps {
            for j in 0..=steps {
                let p = [
                    centre[0] - span[0] / 2.0 + span[0] * i as f64 / steps as f64,
                    centre[1] - span[1] / 2.0 + span[1] * j as f64 / steps as f64,
                ];
                let d = inset_distance(p, poly);
                if d > best.1 + 1e-12 {
                    best = (p, d);
                }
            }
        }
        centre = best.0;
        span = [span[0] / 6.0, span[1] / 6.0];
    }
    best
}

/// Counter-clockwise convex polygon moved inward by `d` on every side.
pub fn inset_polygon(poly: &[V2], d: f64) -> Vec<V2> {
    let k = poly.len();
    let lines: Vec<(V2, V2)> = (0..k)
        .map(|i| {
            let a = poly[i];
            let b = poly[(i + 1) % k];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let l = (dx * dx + dy * dy).sqrt();
            let nrm = [-dy / l, dx / l]; // inward (left) normal
            ([a[0] + nrm[0] * d, a[1] + nrm[1] * d], [dx / l, dy / l])
        })
        .collect();
    (0..k)
        .map(|i| {
            let (p1, d1) = lines[(i + k - 1) % k];
            let (p2, d2) = lines[i];
            // p1 + t d1 = p2 + s d2
            let det = d1[0] * (-d2[1]) - d1[1] * (-d2[0]);
            let rx = p2[0] - p1[0];
            let ry = p2[1] - p1[1];
            let t = (rx * (-d2[1]) - ry * (-d2[0])) / det;
            [p1[0] + t * d1[0], p1[1] + t * d1[1]]
        })
        .collect()
}

pub fn polygon_area(poly: &[V2]) -> f64 {
    let k = poly.len();
    (0..k)
        .map(|i| {
            let a = poly[i];
            let b = poly[(i + 1) % k];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotate_onto_maps() {
        for a in [[1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, -1.0, 0.2]] {
            let r = Mat3::rotate_onto(a, [0.0, 0.0, -1.0]);
            let m = r.apply(unit(a));
            assert!(norm(sub(m, [0.0, 0.0, -1.0])) < 1e-9, "{a:?} -> {m:?}");
        }
    }

    #[test]
    fn chebyshev_square() {
        let sq = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let (c, r) = chebyshev_center(&sq);
        assert!((c[0] - 1.0).abs() < 1e-3 && (c[1] - 1.0).abs() < 1e-3 && (r - 1.0).abs() < 1e-3);
    }

    #[test]
    fn inset_square() {
        let sq = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let i = inset_polygon(&sq, 0.5);
        assert!((polygon_area(&i) - 1.0).abs() < 1e-9);
    }
}
