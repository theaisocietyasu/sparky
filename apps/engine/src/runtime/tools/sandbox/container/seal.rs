//! The flags that lock a container down.

use super::{ContainerSandbox, WORKSPACE};

/// Label every container the engine starts carries, so an operator can find them all.
pub(crate) const LABEL: &str = "sparky.sandbox";

/// Label naming which engine instance started a container.
pub(super) const INSTANCE_LABEL: &str = "sparky.sandbox.instance";

/// User and group the command runs as: nobody.
const NOBODY: &str = "65534:65534";

/// The variables programs read their proxy from. Some read only one spelling.
const PROXY_VARS: [&str; 4] = ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"];

impl ContainerSandbox {
    // no network -> cant send anything out. read only root -> cant change the system. no
    // capabilities and a nobody user -> cant become root. pids limit -> no fork bomb. memory and
    // cpu limit -> cant starve the engine. noexec tmp -> cant drop a binary and run it.
    // each one alone has holes, together they are pretty boring to attack.
    /// The arguments that seal a container.
    pub fn seal(&self) -> Vec<String> {
        let limits = &self.limits;
        let network = limits
            .egress
            .as_ref()
            .map_or("none", |egress| egress.network.as_str());
        let instance = format!("{INSTANCE_LABEL}={}", limits.instance);
        let pids = limits.pids.to_string();
        let workspace = format!("{WORKSPACE}:rw,noexec,nosuid,size={}m", limits.workspace_mb);
        let flags: [(&str, &str); 11] = [
            ("--label", LABEL),
            ("--label", &instance),
            ("--network", network),
            ("--cap-drop", "ALL"),
            ("--security-opt", "no-new-privileges"),
            ("--user", NOBODY),
            ("--memory", &limits.memory),
            ("--cpus", &limits.cpus),
            ("--pids-limit", &pids),
            ("--tmpfs", &workspace),
            ("--workdir", WORKSPACE),
        ];

        let mut args = vec!["--read-only".to_owned()];
        for (flag, value) in flags {
            args.push(flag.to_owned());
            args.push(value.to_owned());
        }
        if let Some(egress) = &limits.egress {
            let proxy = egress.proxy_url();
            for var in PROXY_VARS {
                args.push("--env".to_owned());
                args.push(format!("{var}={proxy}"));
            }
        }
        args
    }

    /// The arguments for a call that keeps no session.
    pub fn throwaway_args(&self) -> Vec<String> {
        let mut args = vec!["run".to_owned(), "--rm".to_owned()];
        args.extend(self.seal());
        args.push(self.limits.image.clone());
        args
    }
}
