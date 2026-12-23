//! SolidCraft Dice: polyhedral dice (d4, d6, d8, d10, d12, d20, d100) as editable SolidCraft
//! features, with Arabic, Roman, pip or custom SVG numbering that is engraved, embossed or inlaid.
//!
//! One entry, `make-dice`. Everything the host does is an ordinary SolidCraft command, so the
//! die lands on the timeline as a box, a split, a rounding, sketches and extrudes.

pub mod build;
pub mod geom;
pub mod layout;
pub mod params;

pub use build::{build, Runner};
pub use params::Params;

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use super::*;
    use craft::plugin::{
        commands, control, log,
        types::{FieldFailure, PluginError},
    };
    use serde_json::{json, Value};

    struct Host;
    impl Runner for Host {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            match commands::run(command, &args.to_string()) {
                Ok(s) => Ok(serde_json::from_str(&s).unwrap_or(Value::Null)),
                Err(PluginError::CommandFailed(f)) => Err(format!("{}: {}", f.command, f.reason)),
                Err(e) => Err(format!("{command}: {e:?}")),
            }
        }
        fn progress(&mut self, fraction: f32, message: &str) {
            control::progress(fraction, message);
        }
        fn cancelled(&mut self) -> bool {
            control::cancelled()
        }
    }

    struct Dice;
    impl exports::craft::plugin::entry::Guest for Dice {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            match entry.as_str() {
                "make-dice" => {
                    let v: Value = serde_json::from_str(&params).unwrap_or(json!({}));
                    let p = Params::from_json(&v)
                        .map_err(|(field, reason)| PluginError::InvalidInput(FieldFailure { field, reason }))?;
                    // Checks that need the geometry (a frame or rounding too large for the die)
                    // name their field too, before anything is built.
                    layout::plan(&p)
                        .map_err(|(field, reason)| PluginError::InvalidInput(FieldFailure { field, reason }))?;
                    log::log(log::Level::Info, &format!("making a {}", p.kind.label()));
                    match build(&mut Host, &p) {
                        Ok(v) => Ok(v.to_string()),
                        Err(e) if e == "cancelled" => Err(PluginError::Cancelled),
                        Err(e) => Err(PluginError::Trap(e)),
                    }
                }
                other => Err(PluginError::InvalidInput(FieldFailure {
                    field: "entry".into(),
                    reason: format!("unknown entry {other}"),
                })),
            }
        }
    }
    export!(Dice);
}
