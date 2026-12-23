//! The entry's options, read from the JSON the host passes, with their checks.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    D4,
    D6,
    D8,
    D10,
    D12,
    D20,
    D100,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.trim().to_ascii_lowercase().trim_start_matches('d') {
            "4" => Kind::D4,
            "6" => Kind::D6,
            "8" => Kind::D8,
            "10" => Kind::D10,
            "12" => Kind::D12,
            "20" => Kind::D20,
            "100" | "%" | "00" => Kind::D100,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::D4 => "d4",
            Kind::D6 => "d6",
            Kind::D8 => "d8",
            Kind::D10 => "d10",
            Kind::D12 => "d12",
            Kind::D20 => "d20",
            Kind::D100 => "d100",
        }
    }
    /// How many distinct values the die shows.
    pub fn values(self) -> usize {
        match self {
            Kind::D4 => 4,
            Kind::D6 => 6,
            Kind::D8 => 8,
            Kind::D10 | Kind::D100 => 10,
            Kind::D12 => 12,
            Kind::D20 => 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbering {
    Arabic,
    Roman,
    Pips,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Treatment {
    Engraved,
    Embossed,
    Inlaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Dot,
    Underline,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerStyle {
    Fillet,
    Sphere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrangement {
    Conventional,
    Sequential,
    Randomized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeMode {
    AcrossFaces,
    AcrossCorners,
}

#[derive(Clone, Debug)]
pub struct Params {
    pub kind: Kind,
    pub size: f64,
    pub size_mode: SizeMode,
    pub numbering: Numbering,
    pub custom_svg: String,
    pub font: String,
    pub bold: bool,
    pub number_height_pct: f64,
    pub treatment: Treatment,
    pub depth: f64,
    pub marker: Marker,
    pub corner_radius: f64,
    pub corner_style: CornerStyle,
    pub frame_width: f64,
    pub frame_height: f64,
    pub frame_radius: f64,
    pub arrangement: Arrangement,
    pub seed: u64,
    /// d10 shows 1–10 instead of 0–9.
    pub d10_one_to_ten: bool,
    pub lay_flat: bool,
    pub name: String,
    pub die_color: String,
    pub number_color: String,
}

pub type FieldError = (String, String);

fn err(field: &str, why: impl Into<String>) -> FieldError {
    (field.to_string(), why.into())
}

fn s<'a>(v: &'a Value, k: &str, d: &'a str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or(d)
}
fn n(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn b(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(d)
}

fn pick<T: Copy>(field: &str, value: &str, options: &[(&str, T)]) -> Result<T, FieldError> {
    let low = value.trim().to_ascii_lowercase();
    options
        .iter()
        .find(|(k, _)| *k == low)
        .map(|(_, t)| *t)
        .ok_or_else(|| {
            err(
                field,
                format!(
                    "unknown value `{value}`; use one of {}",
                    options.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", ")
                ),
            )
        })
}

impl Params {
    pub fn from_json(v: &Value) -> Result<Params, FieldError> {
        let kind_s = match v.get("sides") {
            Some(Value::Number(x)) => x.to_string(),
            Some(Value::String(x)) => x.clone(),
            _ => "d20".to_string(),
        };
        let kind = Kind::parse(&kind_s)
            .ok_or_else(|| err("sides", format!("unknown die `{kind_s}`; use d4, d6, d8, d10, d12, d20 or d100")))?;
        let p = Params {
            kind,
            size: n(v, "diameter", 16.0),
            size_mode: pick(
                "size_measured",
                s(v, "size_measured", "across_faces"),
                &[("across_faces", SizeMode::AcrossFaces), ("across_corners", SizeMode::AcrossCorners)],
            )?,
            numbering: pick(
                "numbering",
                s(v, "numbering", "arabic"),
                &[
                    ("arabic", Numbering::Arabic),
                    ("roman", Numbering::Roman),
                    ("pips", Numbering::Pips),
                    ("custom", Numbering::Custom),
                ],
            )?,
            custom_svg: s(v, "custom_svg", "").to_string(),
            font: s(v, "font", "").trim().to_string(),
            bold: b(v, "bold", false),
            number_height_pct: n(v, "number_height", 45.0),
            treatment: pick(
                "treatment",
                s(v, "treatment", "engraved"),
                &[
                    ("engraved", Treatment::Engraved),
                    ("embossed", Treatment::Embossed),
                    ("inlaid", Treatment::Inlaid),
                ],
            )?,
            depth: n(v, "depth", 0.6),
            marker: pick(
                "six_nine_marker",
                s(v, "six_nine_marker", "dot"),
                &[("dot", Marker::Dot), ("underline", Marker::Underline), ("none", Marker::None)],
            )?,
            corner_radius: n(v, "corner_radius", 1.0),
            corner_style: pick(
                "corner_style",
                s(v, "corner_style", "fillet"),
                &[("fillet", CornerStyle::Fillet), ("sphere", CornerStyle::Sphere)],
            )?,
            frame_width: n(v, "frame_width", 0.0),
            frame_height: n(v, "frame_height", 0.0),
            frame_radius: n(v, "frame_radius", 0.0),
            arrangement: pick(
                "arrangement",
                s(v, "arrangement", "conventional"),
                &[
                    ("conventional", Arrangement::Conventional),
                    ("sequential", Arrangement::Sequential),
                    ("randomized", Arrangement::Randomized),
                ],
            )?,
            seed: n(v, "seed", 1.0).max(0.0) as u64,
            d10_one_to_ten: s(v, "d10_numbers", "0-9") == "1-10",
            lay_flat: b(v, "lay_flat", true),
            name: s(v, "body_name", "").trim().to_string(),
            die_color: s(v, "die_color", "#f1ede4").trim().to_string(),
            number_color: s(v, "number_color", "#1f2a44").trim().to_string(),
        };
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), FieldError> {
        let fin = |f: &str, x: f64| if x.is_finite() { Ok(()) } else { Err(err(f, "must be a number")) };
        for (f, x) in [
            ("diameter", self.size),
            ("number_height", self.number_height_pct),
            ("depth", self.depth),
            ("corner_radius", self.corner_radius),
            ("frame_width", self.frame_width),
            ("frame_height", self.frame_height),
            ("frame_radius", self.frame_radius),
        ] {
            fin(f, x)?;
        }
        if !(3.0..=500.0).contains(&self.size) {
            return Err(err("diameter", "must be between 3 and 500 mm"));
        }
        if !(5.0..=100.0).contains(&self.number_height_pct) {
            return Err(err("number_height", "must be between 5 and 100 %"));
        }
        if self.depth <= 0.0 {
            return Err(err("depth", "must be more than 0 mm"));
        }
        for (f, x) in [
            ("corner_radius", self.corner_radius),
            ("frame_width", self.frame_width),
            ("frame_height", self.frame_height),
            ("frame_radius", self.frame_radius),
        ] {
            if x < 0.0 {
                return Err(err(f, "can't be negative"));
            }
        }
        if self.numbering == Numbering::Pips && self.kind == Kind::D100 {
            return Err(err("numbering", "pips can't show percentile tens (00–90); choose Arabic, Roman or Custom"));
        }
        if self.numbering == Numbering::Custom && self.custom_svg.trim().is_empty() {
            return Err(err("custom_svg", "custom numbering needs one SVG symbol per value"));
        }
        if self.name.chars().any(char::is_control) || self.name.len() > 100 {
            return Err(err("body_name", "use at most 100 characters and no line breaks"));
        }
        Ok(())
    }

    pub fn has_frame(&self) -> bool {
        self.frame_width > 0.0 && self.frame_height > 0.0
    }

    pub fn body_name(&self) -> String {
        if self.name.is_empty() {
            self.kind.label().to_string()
        } else {
            self.name.clone()
        }
    }
}
