//! Where everything goes: the die's shape and size, which value sits on which face, and the
//! 2D content (text, pips, SVG symbols, markers, frame panels) of each label, all worked out
//! here without the host so it can be unit tested.

use crate::geom::*;
use crate::params::*;

const PHI: f64 = 1.618_033_988_749_895;
const D10_TILT: f64 = 0.75;

/// Face normals of each die, in a canonical orientation (not yet laid flat).
pub fn normals(kind: Kind) -> Vec<V3> {
    match kind {
        Kind::D4 => {
            let s = (8.0f64).sqrt() / 3.0;
            let mut v = vec![[0.0, 0.0, -1.0]];
            for deg in [90.0f64, 210.0, 330.0] {
                let t = deg.to_radians();
                v.push([s * t.cos(), s * t.sin(), 1.0 / 3.0]);
            }
            v
        }
        Kind::D6 => vec![
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
        ],
        Kind::D8 => {
            let mut v = Vec::new();
            for x in [1.0, -1.0] {
                for y in [1.0, -1.0] {
                    for z in [1.0, -1.0] {
                        v.push([x, y, z]);
                    }
                }
            }
            v
        }
        // Pentagonal trapezohedron with face normals (cos θ, sin θ, ±tilt). A tilt of 1/2 is the
        // dual of the uniform antiprism, 2.2 times as tall as it is thick; 3/4 gives the
        // proportions of a usual d10 (about 1.2 times as tall as it is wide).
        Kind::D10 | Kind::D100 => (0..10)
            .map(|k| {
                let t = (36.0 * k as f64).to_radians();
                [t.cos(), t.sin(), if k % 2 == 0 { D10_TILT } else { -D10_TILT }]
            })
            .collect(),
        // Dodecahedron: face normals are the icosahedron's vertices.
        Kind::D12 => {
            let mut v = Vec::new();
            for a in [1.0, -1.0] {
                for b in [PHI, -PHI] {
                    v.push([0.0, a, b]);
                    v.push([a, b, 0.0]);
                    v.push([b, 0.0, a]);
                }
            }
            v
        }
        // Icosahedron: face normals are the dodecahedron's vertices.
        Kind::D20 => {
            let mut v = Vec::new();
            for x in [1.0, -1.0] {
                for y in [1.0, -1.0] {
                    for z in [1.0, -1.0] {
                        v.push([x, y, z]);
                    }
                }
            }
            let ip = 1.0 / PHI;
            for a in [ip, -ip] {
                for b in [PHI, -PHI] {
                    v.push([0.0, a, b]);
                    v.push([a, b, 0.0]);
                    v.push([b, 0.0, a]);
                }
            }
            v
        }
    }
}

/// What is drawn for one label, in the label's own 2D frame (origin at its centre, y up).
#[derive(Clone, Debug)]
pub enum Content {
    Text {
        text: String,
        height: f64,
        /// Marker shapes (dot or underline) as an SVG document, if any.
        marker_svg: Option<Svg>,
    },
    /// Pips as one SVG document of circles.
    Pips(Svg),
    /// A user symbol: SVG markup, or a path to an .svg file.
    Symbol { source: SymbolSource, height: f64 },
}

#[derive(Clone, Debug)]
pub enum SymbolSource {
    Markup(String),
    File(String),
}

/// An SVG document in mm whose user units are sketch millimetres; insert it with
/// `at` = [-extent, extent] and `align: origin` so sketch (x, y) = svg (x, -y).
#[derive(Clone, Debug)]
pub struct Svg {
    pub doc: String,
    pub extent: f64,
}

#[derive(Clone, Debug)]
pub struct Label {
    pub face: usize,
    pub value_index: usize,
    pub text: String,
    /// On the face plane, origin at the label centre (world coordinates).
    pub frame: Frame,
    pub radius: f64,
    pub content: Content,
}

#[derive(Clone, Debug)]
pub struct Panel {
    pub face: usize,
    pub frame: Frame,
    pub svg: Svg,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub kind: Kind,
    pub poly: Poly,
    pub rot: Mat3,
    pub shift: V3,
    pub center: V3,
    pub circumradius: f64,
    /// World bounding box of the sharp die (min, max).
    pub bbox: (V3, V3),
    pub across_faces: f64,
    pub across_corners: f64,
    /// Trim planes (origin, outward normal), world coordinates.
    pub planes: Vec<(V3, V3)>,
    pub edge_midpoints: Vec<V3>,
    pub sphere_radius: Option<f64>,
    pub panels: Vec<Panel>,
    pub labels: Vec<Label>,
    /// For every face, the values shown on it, as text.
    pub face_values: Vec<Vec<String>>,
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Values

pub fn value_number(kind: Kind, idx: usize, one_to_ten: bool) -> u32 {
    match kind {
        Kind::D10 => {
            if one_to_ten {
                idx as u32 + 1
            } else {
                idx as u32
            }
        }
        Kind::D100 => idx as u32 * 10,
        _ => idx as u32 + 1,
    }
}

pub fn roman(mut v: u32) -> String {
    let table = [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut s = String::new();
    for (n, r) in table {
        while v >= n {
            s.push_str(r);
            v -= n;
        }
    }
    s
}

pub fn value_text(kind: Kind, idx: usize, p: &Params) -> String {
    let v = value_number(kind, idx, p.d10_one_to_ten);
    match p.numbering {
        Numbering::Roman => match (kind, v) {
            (Kind::D10, 0) => "X".into(),
            (Kind::D100, 0) => "C".into(),
            _ => roman(v),
        },
        _ => match kind {
            Kind::D100 => format!("{v:02}"),
            _ => v.to_string(),
        },
    }
}

pub fn pip_count(kind: Kind, idx: usize, p: &Params) -> usize {
    let v = value_number(kind, idx, p.d10_one_to_ten);
    if v == 0 {
        10
    } else {
        v as usize
    }
}

// ---------------------------------------------------------------------------------------------
// Arrangement

/// A small deterministic generator, so a seed always gives the same die.
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x2545_F491_4F6C_DD1D) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }
}

fn spiral_key(n: V3) -> (i64, f64) {
    // top to bottom, then round the vertical axis
    ((-n[2] * 1e6).round() as i64, n[1].atan2(n[0]))
}

/// Faces in reading order: from the top down, round the axis.
pub fn face_order(poly: &Poly) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..poly.faces.len()).collect();
    idx.sort_by(|&a, &b| spiral_key(poly.faces[a].normal).partial_cmp(&spiral_key(poly.faces[b].normal)).unwrap());
    idx
}

/// The value index on each face (or, for a d4, at each vertex).
pub fn arrange(kind: Kind, poly: &Poly, p: &Params) -> Vec<usize> {
    let count = if kind == Kind::D4 { poly.vertices.len() } else { poly.faces.len() };
    let mut out = vec![usize::MAX; count];
    match p.arrangement {
        Arrangement::Sequential | Arrangement::Randomized if kind != Kind::D4 => {
            for (i, f) in face_order(poly).into_iter().enumerate() {
                out[f] = i;
            }
            if p.arrangement == Arrangement::Randomized {
                Rng::new(p.seed).shuffle(&mut out);
            }
        }
        _ if kind == Kind::D4 => {
            out = (0..count).collect();
            if p.arrangement == Arrangement::Randomized {
                Rng::new(p.seed).shuffle(&mut out);
            }
        }
        _ => {
            // Conventional: opposite faces add up to the same total.
            let n = poly.faces.len();
            if matches!(kind, Kind::D10 | Kind::D100) {
                // Odd values round the top, even ones round the bottom (each opposite its
                // complement), as on the usual d10.
                let mut top: Vec<usize> = (0..n).filter(|&f| poly.faces[f].normal[2] > 0.0).collect();
                top.sort_by(|&a, &b| spiral_key(poly.faces[a].normal).partial_cmp(&spiral_key(poly.faces[b].normal)).unwrap());
                let odd = [1usize, 7, 3, 9, 5];
                for (i, f) in top.into_iter().enumerate() {
                    out[f] = odd[i % 5];
                    if let Some(o) = poly.opposite(f) {
                        out[o] = n - 1 - odd[i % 5];
                    }
                }
            } else {
                let mut next = 0usize;
                for f in face_order(poly) {
                    if out[f] != usize::MAX {
                        continue;
                    }
                    out[f] = next;
                    if let Some(o) = poly.opposite(f) {
                        out[o] = n - 1 - next;
                    }
                    next += 1;
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Content

/// Estimated advance of a character in units of cap height (Liberation Sans-like proportions).
fn char_width(c: char) -> f64 {
    match c {
        '0'..='9' => 0.77,
        'I' => 0.39,
        'V' | 'X' => 0.93,
        'L' => 0.78,
        'C' => 1.0,
        '.' => 0.39,
        _ => 0.9,
    }
}

/// Estimated ink width of a line of text of cap height 1.
pub fn text_width(s: &str) -> f64 {
    let w: f64 = s.chars().map(char_width).sum();
    (w - 0.1).max(0.3)
}

fn fmt(x: f64) -> String {
    let s = format!("{:.4}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// Wrap shapes drawn in sketch coordinates (y up) into an SVG document.
pub fn svg_doc(body: &str, extent: f64) -> Svg {
    let e = extent.max(1.0).ceil() + 1.0;
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{w}mm\" viewBox=\"{m} {m} {w} {w}\">{body}</svg>",
        w = fmt(2.0 * e),
        m = fmt(-e),
    );
    Svg { doc, extent: e }
}

pub fn svg_circle(c: V2, r: f64) -> String {
    format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>", fmt(c[0]), fmt(-c[1]), fmt(r))
}

pub fn svg_rect(x0: f64, y0: f64, x1: f64, y1: f64) -> String {
    // corners in sketch coordinates
    format!(
        "<path d=\"M {} {} L {} {} L {} {} L {} {} Z\"/>",
        fmt(x0),
        fmt(-y0),
        fmt(x1),
        fmt(-y0),
        fmt(x1),
        fmt(-y1),
        fmt(x0),
        fmt(-y1)
    )
}

/// A counter-clockwise convex polygon with its corners rounded to `radius`, as an SVG path.
pub fn svg_rounded_polygon(poly: &[V2], radius: f64) -> String {
    let k = poly.len();
    if radius <= 1e-6 {
        let mut d = String::new();
        for (i, p) in poly.iter().enumerate() {
            d.push_str(&format!("{} {} {} ", if i == 0 { "M" } else { "L" }, fmt(p[0]), fmt(-p[1])));
        }
        d.push('Z');
        return format!("<path d=\"{d}\"/>");
    }
    let len = |a: V2, b: V2| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let mut starts = Vec::with_capacity(k);
    let mut ends = Vec::with_capacity(k);
    let mut radii = Vec::with_capacity(k);
    for i in 0..k {
        let p = poly[i];
        let prev = poly[(i + k - 1) % k];
        let next = poly[(i + 1) % k];
        let lp = len(prev, p);
        let ln = len(next, p);
        let e1 = [(prev[0] - p[0]) / lp, (prev[1] - p[1]) / lp];
        let e2 = [(next[0] - p[0]) / ln, (next[1] - p[1]) / ln];
        let theta = (e1[0] * e2[0] + e1[1] * e2[1]).clamp(-1.0, 1.0).acos();
        let mut t = radius / (theta / 2.0).tan();
        let tmax = 0.49 * lp.min(ln);
        let mut r = radius;
        if t > tmax {
            t = tmax;
            r = t * (theta / 2.0).tan();
        }
        starts.push([p[0] + e1[0] * t, p[1] + e1[1] * t]);
        ends.push([p[0] + e2[0] * t, p[1] + e2[1] * t]);
        radii.push(r);
    }
    let mut d = format!("M {} {} ", fmt(ends[0][0]), fmt(-ends[0][1]));
    for j in 1..=k {
        let i = j % k;
        d.push_str(&format!("L {} {} ", fmt(starts[i][0]), fmt(-starts[i][1])));
        d.push_str(&format!(
            "A {r} {r} 0 0 0 {} {} ",
            fmt(ends[i][0]),
            fmt(-ends[i][1]),
            r = fmt(radii[i])
        ));
    }
    d.push('Z');
    format!("<path d=\"{d}\"/>")
}

/// Pip centres for n pips, in units of the grid step (classic layouts up to 9, rings above).
pub fn pip_layout(n: usize) -> (Vec<V2>, f64) {
    let g = |pts: &[(i32, i32)]| pts.iter().map(|&(x, y)| [x as f64, y as f64]).collect::<Vec<V2>>();
    let pts = match n {
        1 => g(&[(0, 0)]),
        2 => g(&[(-1, 1), (1, -1)]),
        3 => g(&[(-1, 1), (0, 0), (1, -1)]),
        4 => g(&[(-1, 1), (1, 1), (-1, -1), (1, -1)]),
        5 => g(&[(-1, 1), (1, 1), (0, 0), (-1, -1), (1, -1)]),
        6 => g(&[(-1, 1), (-1, 0), (-1, -1), (1, 1), (1, 0), (1, -1)]),
        7 => g(&[(-1, 1), (-1, 0), (-1, -1), (0, 0), (1, 1), (1, 0), (1, -1)]),
        8 => g(&[(-1, 1), (0, 1), (1, 1), (-1, 0), (1, 0), (-1, -1), (0, -1), (1, -1)]),
        9 => g(&[(-1, 1), (0, 1), (1, 1), (-1, 0), (0, 0), (1, 0), (-1, -1), (0, -1), (1, -1)]),
        _ => {
            let outer = ((n as f64) * 0.6).round() as usize;
            let inner = n - outer;
            let mut v = Vec::new();
            for i in 0..outer {
                let t = std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / outer as f64;
                v.push([2.0 * t.cos(), 2.0 * t.sin()]);
            }
            if inner == 1 {
                v.push([0.0, 0.0]);
            } else {
                for i in 0..inner {
                    let t = std::f64::consts::FRAC_PI_2
                        + std::f64::consts::TAU * (i as f64 + 0.5) / inner as f64;
                    v.push([1.0 * t.cos(), 1.0 * t.sin()]);
                }
            }
            return (v, 0.3);
        }
    };
    (pts, 0.32)
}

/// Pips filling a circle of `radius` (mm).
pub fn pips_svg(n: usize, radius: f64) -> Svg {
    let (pts, pip_r) = pip_layout(n);
    let reach = pts.iter().map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).fold(0.0, f64::max) + pip_r;
    // A 3 x 3 grid's corners sit at 1.414 + 0.32 steps; never let few pips grow past that.
    let step = radius / reach.max(1.414 + 0.32);
    let mut body = String::new();
    for p in &pts {
        body.push_str(&svg_circle([p[0] * step, p[1] * step], pip_r * step));
    }
    svg_doc(&body, radius)
}

/// Text of cap height `h` centred on the origin, fitted inside a circle of `radius`; returns the
/// height used and the marker shapes.
pub fn fit_text(text: &str, h: f64, radius: f64, marker: Marker) -> (f64, Option<Svg>) {
    let w1 = text_width(text);
    let marked = marker != Marker::None && (text == "6" || text == "9");
    // half extents of the block per unit height
    let (hw, hh) = match (marked, marker) {
        (true, Marker::Dot) => (w1 / 2.0 + 0.45, 0.5),
        (true, Marker::Underline) => (w1 / 2.0, 0.75),
        _ => (w1 / 2.0, 0.5),
    };
    let reach = (hw * hw + hh * hh).sqrt();
    let h = h.min(radius * 0.97 / reach);
    let svg = if marked {
        let w = w1 * h;
        let body = match marker {
            Marker::Dot => svg_circle([w / 2.0 + 0.24 * h, -h / 2.0 + 0.11 * h], 0.11 * h),
            Marker::Underline => {
                let top = -h / 2.0 - 0.14 * h;
                svg_rect(-w / 2.0, top - 0.11 * h, w / 2.0, top)
            }
            Marker::None => unreachable!(),
        };
        Some(svg_doc(&body, radius))
    } else {
        None
    };
    (h, svg)
}

/// The user's symbols, one per value, from SVG markup, path data lines or .svg file paths.
pub fn parse_symbols(src: &str) -> Vec<SymbolSource> {
    let t = src.trim();
    if t.contains("<svg") {
        let mut out = Vec::new();
        let mut rest = t;
        while let Some(start) = rest.find("<svg") {
            let after = &rest[start..];
            match after.find("</svg>") {
                Some(end) => {
                    out.push(SymbolSource::Markup(after[..end + 6].to_string()));
                    rest = &after[end + 6..];
                }
                None => {
                    out.push(SymbolSource::Markup(after.to_string()));
                    break;
                }
            }
        }
        return out;
    }
    t.split(|c| c == '\n' || c == ';')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            if l.to_ascii_lowercase().ends_with(".svg") {
                SymbolSource::File(l.to_string())
            } else {
                SymbolSource::Markup(format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"{}\"/></svg>",
                    l.replace('"', "")
                ))
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The plan

fn up_hint(kind: Kind, face: &Face) -> V3 {
    let n = face.normal;
    match kind {
        Kind::D6 => {
            if n[2].abs() > 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            }
        }
        Kind::D8 | Kind::D10 | Kind::D100 => [0.0, 0.0, n[2].signum()],
        _ => {
            // towards one corner, picked the same way on every face
            let r = unit([0.137, 0.291, 1.0]);
            let v = face
                .verts
                .iter()
                .copied()
                .max_by(|a, b| {
                    let ka = dot(unit(sub(*a, face.centroid)), r);
                    let kb = dot(unit(sub(*b, face.centroid)), r);
                    ka.partial_cmp(&kb).unwrap()
                })
                .unwrap();
            sub(v, face.centroid)
        }
    }
}

pub fn plan(p: &Params) -> Result<Plan, FieldError> {
    let kind = p.kind;
    let ns = normals(kind);
    let unit_poly = Poly::from_normals(&ns, 1.0);
    let bottom = (0..unit_poly.faces.len())
        .min_by(|&a, &b| unit_poly.faces[a].normal[2].partial_cmp(&unit_poly.faces[b].normal[2]).unwrap())
        .unwrap();
    let across_faces_1 = unit_poly.thickness_along(bottom);
    let across_corners_1 = 2.0 * unit_poly.circumradius();
    let rho = match p.size_mode {
        SizeMode::AcrossFaces => p.size / across_faces_1,
        SizeMode::AcrossCorners => p.size / across_corners_1,
    };
    let poly = Poly::from_normals(&ns, rho);
    let circumradius = poly.circumradius();

    let (rot, shift) = if p.lay_flat {
        (Mat3::rotate_onto(poly.faces[bottom].normal, [0.0, 0.0, -1.0]), [0.0, 0.0, rho])
    } else {
        (Mat3::identity(), [0.0, 0.0, 0.0])
    };
    let world = |v: V3| add(rot.apply(v), shift);

    let planes = poly
        .faces
        .iter()
        .map(|f| (world(scale(f.normal, rho)), rot.apply(f.normal)))
        .collect();
    let edge_midpoints = poly.edges.iter().map(|e| world(e.midpoint())).collect();

    let mut notes = Vec::new();

    // How far in from the sharp edges the flat of each face starts.
    let (setback, sphere_radius) = match (p.corner_radius > 0.0, p.corner_style) {
        (false, _) => (0.0, None),
        (true, CornerStyle::Fillet) => (poly.fillet_setback(p.corner_radius), None),
        (true, CornerStyle::Sphere) => {
            let rs = circumradius - p.corner_radius;
            // The faces' flat parts must stay: the sphere must reach past every face's middle.
            if rs <= rho * 1.02 {
                return Err((
                    "corner_radius".into(),
                    format!(
                        "a sphere rounding of {:.2} mm leaves no flat faces; use less than {:.2} mm",
                        p.corner_radius,
                        circumradius - rho * 1.02
                    ),
                ));
            }
            (0.0, Some(rs))
        }
    };

    let values = arrange(kind, &poly, p);
    let symbols = if p.numbering == Numbering::Custom { parse_symbols(&p.custom_svg) } else { Vec::new() };
    if p.numbering == Numbering::Custom && symbols.len() < kind.values() {
        return Err((
            "custom_svg".into(),
            format!("found {} symbol(s); a {} needs {}, one per value, lowest value first", symbols.len(), kind.label(), kind.values()),
        ));
    }

    let floor = if p.has_frame() { -p.frame_height } else { 0.0 };
    let mut labels = Vec::new();
    let mut panels = Vec::new();
    let mut face_values = vec![Vec::new(); poly.faces.len()];

    for (fi, face) in poly.faces.iter().enumerate() {
        let n = face.normal;
        let face_frame = Frame::new(face.centroid, n, up_hint(kind, face));
        let outline: Vec<V2> = face.verts.iter().map(|v| face_frame.to_2d(*v)).collect();
        let (cheb, r_in) = chebyshev_center(&outline);

        // the flat disc a sphere rounding leaves, centred on the face's foot point
        let sphere_limit = |c2: V2| -> f64 {
            match sphere_radius {
                Some(rs) => {
                    let foot = face_frame.to_2d(scale(n, rho));
                    let flat = (rs * rs - rho * rho).sqrt();
                    flat - ((c2[0] - foot[0]).powi(2) + (c2[1] - foot[1]).powi(2)).sqrt()
                }
                None => f64::MAX,
            }
        };

        // The frame is measured from where the flat of the face starts (inside any fillet).
        let frame_inset = if p.has_frame() { setback + p.frame_width } else { 0.0 };
        if p.has_frame() {
            if frame_inset >= r_in * 0.95 {
                return Err((
                    "frame_width".into(),
                    format!(
                        "a frame {:.2} mm wide fills the face; use less than {:.2} mm",
                        p.frame_width,
                        (r_in * 0.95 - setback).max(0.0)
                    ),
                ));
            }
            let inner = inset_polygon(&outline, frame_inset);
            let reach = outline.iter().map(|q| q[0].abs().max(q[1].abs())).fold(0.0, f64::max);
            let svg = svg_doc(&svg_rounded_polygon(&inner, p.frame_radius), reach);
            panels.push(Panel { face: fi, frame: face_frame.transformed(&rot, shift), svg });
        }

        let spots: Vec<(V2, V3, usize, f64)> = if kind == Kind::D4 {
            // one number at each corner, its top towards that corner
            face.verts
                .iter()
                .map(|v| {
                    let vi = poly.vertices.iter().position(|q| norm(sub(*q, *v)) < 1e-6 * rho).unwrap();
                    let d2 = face_frame.to_2d(*v);
                    let dl = (d2[0] * d2[0] + d2[1] * d2[1]).sqrt();
                    let t = 0.8 * r_in;
                    let c = [d2[0] / dl * t, d2[1] / dl * t];
                    // distance from c to the two edges at that corner (equilateral face)
                    let room = (2.0 * r_in - t) * 0.5;
                    let r = room - setback - p.frame_width - 0.04 * r_in;
                    (c, sub(*v, face.centroid), values[vi], r.min(sphere_limit(c)))
                })
                .collect()
        } else {
            let r = r_in - setback - p.frame_width - 0.04 * r_in;
            vec![(cheb, face_frame.up, values[fi], r.min(sphere_limit(cheb)))]
        };

        for (c2, up, value_index, room) in spots {
            if room <= 0.05 * r_in {
                return Err((
                    "corner_radius".into(),
                    "rounding and frame leave no room for the numbers; make them smaller".into(),
                ));
            }
            let centre = face_frame.to_3d(c2);
            let frame = Frame::new(centre, n, up).offset(floor).transformed(&rot, shift);
            let text = value_text(kind, value_index, p);
            let wanted = p.number_height_pct / 100.0 * 2.0 * room;
            let content = match p.numbering {
                Numbering::Arabic | Numbering::Roman => {
                    let marker = if p.numbering == Numbering::Arabic { p.marker } else { Marker::None };
                    let (height, marker_svg) = fit_text(&text, wanted, room, marker);
                    if height < wanted * 0.999 && !notes.iter().any(|s: &String| s.starts_with("number height")) {
                        notes.push(format!(
                            "number height reduced on some faces so the numbers fit (largest {:.2} mm asked)",
                            wanted
                        ));
                    }
                    Content::Text { text: text.clone(), height, marker_svg }
                }
                Numbering::Pips => {
                    let radius = room * (p.number_height_pct / 50.0).min(1.0);
                    Content::Pips(pips_svg(pip_count(kind, value_index, p), radius))
                }
                Numbering::Custom => Content::Symbol { source: symbols[value_index].clone(), height: wanted },
            };
            face_values[fi].push(text.clone());
            labels.push(Label { face: fi, value_index, text, frame, radius: room, content });
        }
    }

    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for v in &poly.vertices {
        let w = world(*v);
        for i in 0..3 {
            lo[i] = lo[i].min(w[i]);
            hi[i] = hi[i].max(w[i]);
        }
    }

    Ok(Plan {
        kind,
        bbox: (lo, hi),
        center: shift,
        rot,
        shift,
        circumradius,
        across_faces: poly.thickness_along(bottom),
        across_corners: 2.0 * circumradius,
        planes,
        edge_midpoints,
        sphere_radius,
        panels,
        labels,
        face_values,
        notes,
        poly,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn params(v: serde_json::Value) -> Params {
        Params::from_json(&v).unwrap()
    }

    #[test]
    fn shapes_have_the_right_counts() {
        for (kind, f, v, e) in [
            (Kind::D4, 4, 4, 6),
            (Kind::D6, 6, 8, 12),
            (Kind::D8, 8, 6, 12),
            (Kind::D10, 10, 12, 20),
            (Kind::D12, 12, 20, 30),
            (Kind::D20, 20, 12, 30),
        ] {
            let poly = Poly::from_normals(&normals(kind), 5.0);
            assert_eq!(poly.faces.len(), f, "{kind:?} faces");
            assert_eq!(poly.vertices.len(), v, "{kind:?} vertices");
            assert_eq!(poly.edges.len(), e, "{kind:?} edges");
            assert!(poly.edges.iter().all(|e| e.faces[1] != usize::MAX));
            for face in &poly.faces {
                // counter-clockwise from outside
                let a = face.verts[0];
                let b = face.verts[1];
                let c = face.verts[2];
                assert!(dot(cross(sub(b, a), sub(c, b)), face.normal) > 0.0);
            }
        }
    }

    #[test]
    fn size_is_across_faces() {
        let p = params(json!({"sides":"d20","diameter":20}));
        let pl = plan(&p).unwrap();
        assert!((pl.across_faces - 20.0).abs() < 1e-9);
        let p = params(json!({"sides":"d4","diameter":20}));
        let pl = plan(&p).unwrap();
        assert!((pl.across_faces - 20.0).abs() < 1e-9);
    }

    #[test]
    fn lay_flat_puts_a_face_on_the_bed() {
        for s in ["d4", "d6", "d8", "d10", "d12", "d20", "d100"] {
            let pl = plan(&params(json!({"sides": s, "diameter": 16}))).unwrap();
            let zmin = pl
                .poly
                .vertices
                .iter()
                .map(|v| add(pl.rot.apply(*v), pl.shift)[2])
                .fold(f64::MAX, f64::min);
            assert!(zmin.abs() < 1e-9, "{s}: {zmin}");
            assert!(pl.planes.iter().any(|(_, n)| (n[2] + 1.0).abs() < 1e-9), "{s}");
        }
    }

    #[test]
    fn conventional_opposites_sum() {
        for s in ["d6", "d8", "d10", "d12", "d20", "d100"] {
            let p = params(json!({"sides": s}));
            let poly = Poly::from_normals(&normals(p.kind), 1.0);
            let v = arrange(p.kind, &poly, &p);
            let n = poly.faces.len();
            let mut seen = v.clone();
            seen.sort();
            assert_eq!(seen, (0..n).collect::<Vec<_>>(), "{s} uses every value once");
            for f in 0..n {
                let o = poly.opposite(f).unwrap();
                assert_eq!(v[f] + v[o], n - 1, "{s}");
            }
        }
    }

    #[test]
    fn d10_odd_on_top() {
        let p = params(json!({"sides":"d10"}));
        let poly = Poly::from_normals(&normals(p.kind), 1.0);
        let v = arrange(p.kind, &poly, &p);
        for (f, face) in poly.faces.iter().enumerate() {
            assert_eq!(face.normal[2] > 0.0, v[f] % 2 == 1);
        }
    }

    #[test]
    fn randomized_is_a_permutation_and_repeatable() {
        let p = params(json!({"sides":"d20","arrangement":"randomized","seed":7}));
        let poly = Poly::from_normals(&normals(p.kind), 1.0);
        let a = arrange(p.kind, &poly, &p);
        let b = arrange(p.kind, &poly, &p);
        assert_eq!(a, b);
        let mut s = a.clone();
        s.sort();
        assert_eq!(s, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn value_texts() {
        let p = params(json!({"sides":"d100"}));
        assert_eq!(value_text(Kind::D100, 0, &p), "00");
        assert_eq!(value_text(Kind::D100, 9, &p), "90");
        let p = params(json!({"sides":"d10","numbering":"roman"}));
        assert_eq!(value_text(Kind::D10, 0, &p), "X");
        assert_eq!(value_text(Kind::D10, 4, &p), "IV");
        let p = params(json!({"sides":"d20","numbering":"roman"}));
        assert_eq!(value_text(Kind::D20, 18, &p), "XIX");
        let p = params(json!({"sides":"d10","d10_numbers":"1-10"}));
        assert_eq!(value_text(Kind::D10, 9, &p), "10");
    }

    #[test]
    fn d4_has_three_numbers_per_face() {
        let pl = plan(&params(json!({"sides":"d4"}))).unwrap();
        assert_eq!(pl.labels.len(), 12);
        // every face shows three different values, and each value appears on three faces
        for fv in &pl.face_values {
            let mut s = fv.clone();
            s.sort();
            s.dedup();
            assert_eq!(s.len(), 3);
        }
    }

    #[test]
    fn pips_fit_their_circle() {
        for n in 1..=20 {
            let (pts, r) = pip_layout(n);
            assert_eq!(pts.len(), n);
            for i in 0..n {
                for j in i + 1..n {
                    let d = ((pts[i][0] - pts[j][0]).powi(2) + (pts[i][1] - pts[j][1]).powi(2)).sqrt();
                    assert!(d > 2.0 * r, "{n} pips overlap");
                }
            }
        }
    }

    #[test]
    fn symbols_parse() {
        assert_eq!(parse_symbols("<svg>a</svg>\n<svg>b</svg>").len(), 2);
        assert_eq!(parse_symbols("M0 0 L1 0 L0 1 Z\nM0 0 L2 0 L0 2 Z").len(), 2);
        assert!(matches!(parse_symbols("/tmp/a.svg")[0], SymbolSource::File(_)));
    }

    #[test]
    fn every_kind_plans_with_frame_and_rounding() {
        for s in ["d4", "d6", "d8", "d10", "d12", "d20", "d100"] {
            for style in ["fillet", "sphere"] {
                let p = params(json!({"sides": s, "diameter": 18, "corner_radius": 1, "corner_style": style,
                    "frame_width": 0.8, "frame_height": 0.4, "frame_radius": 0.5}));
                let pl = plan(&p).unwrap_or_else(|e| panic!("{s} {style}: {e:?}"));
                assert!(!pl.labels.is_empty());
            }
        }
    }
}
