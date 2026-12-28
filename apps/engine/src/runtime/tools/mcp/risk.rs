//! The RiskClass of a remote tool: pinned in the config, told by the server, or read off its name.

use std::collections::BTreeMap;

use crate::core::types::tools::RiskClass;

/// Look at the page without changing it.
const READS: [&str; 10] = [
    "navigate",
    "snapshot",
    "screenshot",
    "find",
    "tabs",
    "wait_for",
    "console",
    "network_requests",
    "resize",
    "install",
];

/// Change what the page holds without committing it.
const DRAFTS: [&str; 5] = ["type", "fill_form", "select_option", "hover", "drag"];

/// Can commit the page or run code in it. Listed by name.
const COMMITS: [&str; 6] = [
    "submit",
    "click",
    "press_key",
    "evaluate",
    "file_upload",
    "handle_dialog",
];

/// The pinned risk of a tool, or the risk derived from its name when none is pinned.
pub fn pinned_risk(name: &str, risks: &BTreeMap<String, RiskClass>) -> RiskClass {
    match risks.get(name) {
        Some(risk) => *risk,
        None => risk_for(name),
    }
}

/// Risk by name: reads run, interactions are drafts, anything submitting or unknown needs confirm.
pub fn risk_for(name: &str) -> RiskClass {
    let names_one_of = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if names_one_of(&COMMITS) {
        RiskClass::ExternalWrite
    } else if names_one_of(&DRAFTS) {
        RiskClass::PrepareWrite
    } else if names_one_of(&READS) {
        RiskClass::ReadPublic
    } else {
        // An unrecognised tool is treated as an external write.
        RiskClass::ExternalWrite
    }
}

// platform tells us honestly if a tool reads or destroys something. no hint at all? then we
// assume it writes, better one click too many.
/// Risk of a platform tool from its MCP annotations: read-only reads, destructive deletes, else a write.
pub fn platform_risk(read_only: Option<bool>, destructive: Option<bool>) -> RiskClass {
    if read_only == Some(true) {
        RiskClass::ReadPublic
    } else if destructive == Some(true) {
        RiskClass::Destructive
    } else {
        RiskClass::ExternalWrite
    }
}

/// Pinned tool names the server does not list, sorted.
pub fn unoffered(risks: &BTreeMap<String, RiskClass>, offered: &[String]) -> Vec<String> {
    risks
        .keys()
        .filter(|name| !offered.contains(name))
        .cloned()
        .collect()
}
