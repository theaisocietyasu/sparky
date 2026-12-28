//! The folder of one student: where their files stay between commands.

use std::path::{Path, PathBuf};

use super::WasmSandbox;
use super::runner::GUEST_WORK;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::sandbox::SandboxError;
use crate::runtime::tools::sandbox::state::owner_id;

/// Bytes in a mebibyte.
const MB: u64 = 1024 * 1024;

/// The folder of one student on this machine.
pub(super) struct Workspace {
    /// Folder name, which is also the name of the session an operator sees.
    pub(super) name: String,
    /// Where it is.
    pub(super) path: PathBuf,
}

impl WasmSandbox {
    /// The folder name of one student, scoped to the tenant and user.
    pub fn folder_name(ctx: &RequestContext) -> String {
        owner_id(ctx)
    }

    /// The folder of the caller, made when missing. Refused once it is past the size cap.
    pub(super) async fn open_workspace(
        &self,
        ctx: &RequestContext,
    ) -> Result<Workspace, SandboxError> {
        let name = Self::folder_name(ctx);
        let path = self.limits.folders.work.join(&name);
        tokio::fs::create_dir_all(&path).await.map_err(|error| {
            SandboxError::Runtime(format!("could not make the workspace: {error}"))
        })?;
        self.ensure_size(&path).await?;
        Ok(Workspace { name, path })
    }

    /// Deletes a folder and everything in it. A folder that is already gone is fine.
    pub(super) async fn delete_workspace(&self, name: &str) -> Result<(), SandboxError> {
        let path = self.limits.folders.work.join(name);
        match tokio::fs::remove_dir_all(&path).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(SandboxError::Runtime(format!(
                "could not delete the workspace: {error}"
            ))),
        }
    }

    // docker gives us a size limit for free, a normal folder doesnt. so we count before every
    // run.
    /// Refuses a folder past the size cap.
    async fn ensure_size(&self, path: &Path) -> Result<(), SandboxError> {
        let path = path.to_path_buf();
        let used_bytes = tokio::task::spawn_blocking(move || size_bytes(&path))
            .await
            .unwrap_or(0);
        let max_mb = self.limits.workspace_mb;
        if used_bytes > u64::from(max_mb) * MB {
            return Err(SandboxError::Refused(format!(
                "the workspace holds {} MB, past its {max_mb} MB; delete files in {GUEST_WORK} \
                 first",
                used_bytes / MB
            )));
        }
        Ok(())
    }
}

/// Bytes held under path, counting files only.
fn size_bytes(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        // A link is neither: following it could count a folder outside of this one.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => total += size_bytes(&entry.path()),
            Ok(kind) if kind.is_file() => {
                total += entry.metadata().map_or(0, |metadata| metadata.len());
            }
            _ => {}
        }
    }
    total
}
