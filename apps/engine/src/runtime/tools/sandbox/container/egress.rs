//! The egress network and proxy a sandbox reaches the public internet through.

// sometimes the code does need the internet, like pip install. but our own network has to stay out
// of reach. so the container sits in a network with no way out, and the only other thing in there
// is a proxy that refuses every private address. the sandbox cant go around it because there is
// nothing else to talk to.

use super::ContainerSandbox;
use super::seal::LABEL;
use crate::core::types::tools::sandbox::{Egress, SandboxError};

/// Memory the proxy container may use.
const PROXY_MEMORY: &str = "128m";

/// The folders squid writes to. The rest of the proxy container is read only.
const PROXY_WRITES: [&str; 4] = [
    "/tmp",
    "/var/run/squid",
    "/var/log/squid",
    "/var/spool/squid",
];

impl ContainerSandbox {
    /// Makes the egress network and its proxy ready, when egress is on.
    pub async fn prepare_egress(&self) -> Result<(), SandboxError> {
        let Some(egress) = &self.limits.egress else {
            return Ok(());
        };
        self.ensure_network(egress).await?;
        self.ensure_proxy(egress).await?;
        self.ensure_joined(egress).await
    }

    /// Creates the network without a way out, or checks that the existing one has none.
    async fn ensure_network(&self, egress: &Egress) -> Result<(), SandboxError> {
        let internal = self
            .read_cli(&[
                "network",
                "inspect",
                "--format",
                "{{.Internal}}",
                &egress.network,
            ])
            .await;
        match internal.as_deref() {
            Some("true") => Ok(()),
            Some(other) => Err(SandboxError::Runtime(format!(
                "network {} is not internal (Internal={other}); remove it or name another \
                 in sandbox.egress_network",
                egress.network
            ))),
            None => {
                self.run_cli(&["network", "create", "--internal", &egress.network])
                    .await
            }
        }
    }

    /// Starts the proxy container, unless it already runs.
    async fn ensure_proxy(&self, egress: &Egress) -> Result<(), SandboxError> {
        if self.is_running(&egress.proxy_name).await {
            return Ok(());
        }
        // A stopped one keeps the name taken.
        self.remove(&egress.proxy_name).await;
        let mut args = vec![
            "run",
            "--detach",
            "--read-only",
            "--label",
            LABEL,
            "--name",
            &egress.proxy_name,
            "--restart",
            "unless-stopped",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--memory",
            PROXY_MEMORY,
        ];
        for folder in PROXY_WRITES {
            args.extend(["--tmpfs", folder]);
        }
        args.push(&egress.proxy_image);
        self.run_cli(&args).await
    }

    /// Puts the proxy into the network, unless it is already in there.
    async fn ensure_joined(&self, egress: &Egress) -> Result<(), SandboxError> {
        let format = format!(
            "{{{{index .NetworkSettings.Networks {:?}}}}}",
            egress.network
        );
        let joined = self
            .read_cli(&["inspect", "--format", &format, &egress.proxy_name])
            .await;
        match joined.as_deref() {
            None | Some("" | "<nil>") => {
                self.run_cli(&["network", "connect", &egress.network, &egress.proxy_name])
                    .await
            }
            Some(_) => Ok(()),
        }
    }
}
