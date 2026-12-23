//! Turns a plan into SolidCraft commands.
//!
//! The die is a box trimmed by one plane per face (one Split Body feature), then rounded.
//! Each frame panel and each number becomes its own "tool" body extruded from a sketch on its
//! face; one Combine per treatment then cuts or joins all of them at once. That keeps the
//! number of host calls well inside the plugin limit even for a framed, inlaid d20.

use crate::geom::*;
use crate::layout::*;
use crate::params::*;
use serde_json::{json, Value};

/// What a build needs from the host: run one command with JSON args, get the JSON reply.
pub trait Runner {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, String>;
    fn progress(&mut self, _fraction: f32, _message: &str) {}
    fn cancelled(&mut self) -> bool {
        false
    }
}

/// Rounded for display in the reply only.
fn r(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}
/// Points and directions go to the host at full precision: rounding them leaves micro-gaps
/// where four or more face planes meet (d8, d10 tips) and the kernel refuses the trim.
fn p3(v: V3) -> Value {
    json!([v[0], v[1], v[2]])
}

fn plane(f: &Frame) -> Value {
    json!({"origin": p3(f.origin), "x_dir": p3(f.right), "y_dir": p3(f.up)})
}

fn feature_id(reply: &Value, what: &str) -> Result<Value, String> {
    reply
        .get("feature")
        .cloned()
        .filter(|v| !v.is_null())
        .ok_or_else(|| format!("{what}: the reply named no feature"))
}

fn sketch_id(reply: &Value) -> Option<Value> {
    reply.get("sketch").cloned().filter(|v| v.is_number() || v.is_string())
}

fn insert_svg<R: Runner>(run: &mut R, svg: &Svg) -> Result<(), String> {
    run.run(
        "sketch.insert_svg",
        json!({"text": svg.doc, "at": [-svg.extent, svg.extent], "align": "origin"}),
    )?;
    Ok(())
}

/// Draw one label's content into the open sketch.
fn draw_label<R: Runner>(run: &mut R, p: &Params, label: &Label) -> Result<(), String> {
    match &label.content {
        Content::Text { text, height, marker_svg } => {
            let mut args = json!({
                "text": text,
                "at": [0, 0],
                "height": r(*height),
                "align": "center",
                "vertical_align": "middle",
            });
            if !p.font.is_empty() {
                args["font"] = json!(p.font);
            }
            if p.bold && !p.font.is_empty() {
                args["bold"] = json!(true);
            }
            run.run("sketch.text", args)?;
            if let Some(svg) = marker_svg {
                insert_svg(run, svg)?;
            }
        }
        Content::Pips(svg) => insert_svg(run, svg)?,
        Content::Symbol { source, height } => {
            let mut args = json!({"at": [0, 0], "align": "center", "height": r(*height)});
            match source {
                SymbolSource::Markup(s) => args["text"] = json!(s),
                SymbolSource::File(f) => args["path"] = json!(f),
            }
            run.run("sketch.insert_svg", args)?;
        }
    }
    Ok(())
}

/// Sketch something on a frame and extrude it as a new tool body; returns the feature id.
fn tool<R: Runner>(
    run: &mut R,
    frame: &Frame,
    sketch_name: &str,
    feature_name: &str,
    distance: f64,
    outward: bool,
    draw: impl FnOnce(&mut R) -> Result<(), String>,
) -> Result<(Value, Vec<String>), String> {
    let created = run.run("sketch.create", json!({"plane": plane(frame), "name": sketch_name}))?;
    if let Err(e) = draw(run) {
        let _ = run.run("sketch.cancel", json!({}));
        return Err(e);
    }
    run.run("sketch.finish", json!({}))?;
    let mut args = json!({
        "distance": r(distance),
        "direction": if outward { "positive" } else { "negative" },
        "operation": "new",
        "name": feature_name,
        "body_name": format!("{feature_name} tool"),
        "touching": "one_body",
    });
    if let Some(id) = sketch_id(&created) {
        args["sketch"] = id;
    }
    let reply = run.run("solid.extrude", args).map_err(|e| format!("{feature_name}: {e}"))?;
    let made: Vec<String> = reply
        .get("created_bodies")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    Ok((feature_id(&reply, feature_name)?, made))
}

pub fn build<R: Runner>(run: &mut R, p: &Params) -> Result<Value, String> {
    let plan = plan(p).map_err(|(f, why)| format!("{f}: {why}"))?;
    let name = p.body_name();
    let kind = p.kind.label();
    let total_steps = (plan.panels.len() + plan.labels.len() + 4) as f32;
    let mut step = 0.0f32;
    // Progress and the cancel check are host calls too, which the plugin limit counts:
    // report every fourth step only.
    let mut tick = |run: &mut R, msg: &str| -> Result<(), String> {
        step += 1.0;
        if (step as u32) % 4 != 1 {
            return Ok(());
        }
        run.progress((step / total_steps).min(1.0), msg);
        if run.cancelled() {
            Err("cancelled".to_string())
        } else {
            Ok(())
        }
    };

    // 1. The solid: a box just round the die, trimmed by every face plane. (A blank much
    //    larger than the die can leave the kernel with edges it refuses.)
    let (lo, hi) = plan.bbox;
    let margin = 0.05 * plan.across_corners;
    let size = sub(hi, lo);
    let blank = run.run(
        "solid.box",
        json!({"length": r(size[0] + 2.0 * margin), "width": r(size[1] + 2.0 * margin),
               "height": r(size[2] + 2.0 * margin), "corner": p3(sub(lo, [margin; 3])),
               "body_name": name, "name": format!("{name} blank")}),
    )?;
    let body = blank
        .get("created_bodies")
        .and_then(|b| b.get(0))
        .and_then(Value::as_str)
        .unwrap_or(&name)
        .to_string();
    let planes: Vec<Value> = plan.planes.iter().map(|(o, n)| json!({"origin": p3(*o), "normal": p3(*n)})).collect();
    // A split takes at most 16 trim planes; a d20 needs two.
    let chunks: Vec<&[Value]> = planes.chunks(12).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let fname = if chunks.len() == 1 { format!("{name} faces") } else { format!("{name} faces {}", i + 1) };
        run.run(
            "solid.split_body",
            json!({"body": body, "trim_planes": chunk, "trim_piece": {"sides": vec![false; chunk.len()]},
                   "name": fname}),
        )?;
    }
    tick(run, "shape")?;

    // 2. Rounding.
    if p.corner_radius > 0.0 {
        match plan.sphere_radius {
            Some(rs) => {
                run.run(
                    "solid.sphere",
                    json!({"radius": r(rs), "center": p3(plan.center), "operation": "intersect",
                           "targets": [body], "name": format!("{name} rounding")}),
                )?;
            }
            None => {
                let edges: Vec<Value> = plan.edge_midpoints.iter().map(|m| p3(*m)).collect();
                run.run(
                    "solid.fillet",
                    json!({"edges": edges, "radius": r(p.corner_radius), "body": body,
                           "name": format!("{name} rounding")}),
                )
                .map_err(|e| {
                    format!("{e} (rounding of {} mm is too large for this die; try a smaller corner radius)", p.corner_radius)
                })?;
            }
        }
    }
    tick(run, "rounding")?;

    // 3. Frame panels, recessed into each face.
    let mut panel_tools = Vec::new();
    for (i, panel) in plan.panels.iter().enumerate() {
        let svg = panel.svg.clone();
        let (id, _) = tool(
            run,
            &panel.frame,
            &format!("{name} panel {} sketch", i + 1),
            &format!("{name} panel {}", i + 1),
            p.frame_height,
            false,
            |run| insert_svg(run, &svg),
        )?;
        panel_tools.push(id);
        tick(run, "frames")?;
    }
    if !panel_tools.is_empty() {
        run.run(
            "solid.combine",
            json!({"target": body, "tool_features": panel_tools, "operation": "cut", "name": format!("{name} frames")}),
        )?;
    }

    // 4. Numbers.
    let outward = p.treatment == Treatment::Embossed;
    let mut number_tools = Vec::new();
    let mut tool_bodies = Vec::new();
    for (i, label) in plan.labels.iter().enumerate() {
        let (id, made) = tool(
            run,
            &label.frame,
            &format!("{name} number {} ({}) sketch", label.text, i + 1),
            &format!("{name} number {} ({})", label.text, i + 1),
            p.depth,
            outward,
            |run| draw_label(run, p, label),
        )?;
        number_tools.push(id);
        tool_bodies.extend(made);
        tick(run, "numbers")?;
    }

    let mut bodies = vec![body.clone()];
    match p.treatment {
        Treatment::Engraved => {
            run.run(
                "solid.combine",
                json!({"target": body, "tool_features": number_tools, "operation": "cut", "name": format!("{name} engrave")}),
            )?;
        }
        Treatment::Embossed => {
            run.run(
                "solid.combine",
                json!({"target": body, "tool_features": number_tools, "operation": "join", "touching": "one_body",
                       "name": format!("{name} emboss")}),
            )?;
        }
        Treatment::Inlaid => {
            run.run(
                "solid.combine",
                json!({"target": body, "tool_features": number_tools, "operation": "cut", "keep_tools": true,
                       "name": format!("{name} inlay pockets")}),
            )?;
            // Gather the kept tool bodies into one inlay body.
            if let Some((first, rest)) = tool_bodies.split_first() {
                let mut inlay = first.clone();
                if !rest.is_empty() {
                    let reply = run.run(
                        "solid.combine",
                        json!({"target": first, "tools": rest, "operation": "join", "touching": "one_body",
                               "name": format!("{name} inlay")}),
                    )?;
                    if let Some(b) = reply.get("bodies").and_then(|b| b.as_array()).and_then(|a| {
                        a.iter().filter_map(Value::as_str).find(|s| *s == first.as_str()).map(str::to_string)
                    }) {
                        inlay = b;
                    }
                }
                let wanted = format!("{name} inlay");
                if run.run("body.rename", json!({"body": inlay, "name": wanted})).is_ok() {
                    inlay = wanted;
                }
                bodies.push(inlay);
            }
        }
    }

    // 5. Colours (cosmetic; ignore a refusal).
    if !p.die_color.is_empty() {
        let _ = run.run("appearance.assign", json!({"bodies": [body], "color": p.die_color}));
    }
    if p.treatment == Treatment::Inlaid && !p.number_color.is_empty() && bodies.len() > 1 {
        let _ = run.run("appearance.assign", json!({"bodies": [bodies[1]], "color": p.number_color}));
    }
    tick(run, "done")?;

    let faces: Vec<Value> = plan
        .face_values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let n = add(plan.rot.apply(plan.poly.faces[i].normal), [0.0; 3]);
            json!({"face": i + 1, "values": v, "normal": p3(n)})
        })
        .collect();
    let heights: Vec<f64> = plan
        .labels
        .iter()
        .filter_map(|l| match &l.content {
            Content::Text { height, .. } => Some(*height),
            Content::Symbol { height, .. } => Some(*height),
            Content::Pips(_) => None,
        })
        .collect();
    Ok(json!({
        "die": kind,
        "bodies": bodies,
        "across_faces_mm": r(plan.across_faces),
        "across_corners_mm": r(plan.across_corners),
        "inradius_mm": r(plan.poly.rho),
        "number_height_mm": heights.iter().cloned().fold(None, |a: Option<f64>, h| Some(a.map_or(h, |a| a.min(h)))).map(r),
        "faces": faces,
        "notes": plan.notes,
    }))
}
