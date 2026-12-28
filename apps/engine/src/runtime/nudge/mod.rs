//! Nudges: what Sparky says on its own, to every active student, when it is worth saying.

// normally sparky only talks when you talk to it. nudges are the other way around: every few
// minutes we walk over all active students and ask "is there anything worth telling them right
// now?". almost always the answer is no, and thats fine.
//
// two kinds: rules (plain date math, free, see rules/) and asks (the agent actually thinks and
// searches, costs a model call, see asks.rs). rules go first. nudger.rs is the loop over both.

mod asks;
mod nudger;
pub mod rules;
mod settings;

pub use nudger::{Nudger, run_nudges};
pub use settings::Settings;
