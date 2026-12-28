//! Files the caller attached, turned into prompt lines before the first model call.

// a student drops a pdf and asks "when is the final?". the model cant open files, so we turn it
// into text first and give it two things: the start of the file, and the parts that match the
// question.
//
// there are two ways to get the text. with a docker sandbox the file is converted in there
// (convert.rs). without one the engine reads the simple kinds itself (read.rs). passages.rs finds
// the matching parts.

pub mod convert;
pub mod passages;
pub mod read;

use std::sync::Arc;

use base64::Engine as _;

use super::Agent;
use super::execute::workspace_session;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::file::FileAttachment;
use crate::core::types::tools::sandbox::SandboxRequest;
use crate::core::types::trace::TraceEvent;
use convert::{FileText, TextLimits, convert_command, parse_converted};
use passages::{find_passages, search_terms};
use read::{Unread, read_text};

/// One attached file: how big it was and what became of it.
struct Upload {
    bytes: usize,
    opened: Opened,
}

/// What became of an attached file.
enum Opened {
    /// Written to the sandbox workspace at path, with its text when that could be pulled out.
    InSandbox {
        path: String,
        text: Option<FileText>,
    },
    /// Read in the engine.
    InEngine(FileText),
    /// Not opened, for this reason.
    Failed(String),
}

/// What every file of one request is opened with.
struct Workspace<'a> {
    ctx: &'a RequestContext,
    session: String,
    /// The words of the question passages are searched for.
    terms: Vec<String>,
}

impl Agent {
    /// Opens every attached file and returns the prompt lines naming them.
    pub(super) async fn open_uploads(&self, ctx: &RequestContext, input: &str) -> Vec<String> {
        let workspace = Workspace {
            ctx,
            session: workspace_session(ctx),
            terms: search_terms(input),
        };
        let mut lines = Vec::new();
        for file in &ctx.files {
            let upload = match self.open_upload(&workspace, file).await {
                Ok(upload) => upload,
                Err(reason) => Upload {
                    bytes: 0,
                    opened: Opened::Failed(reason),
                },
            };
            self.report_upload(ctx, file, &upload);
            lines.push(self.upload_line(file, &workspace.session, upload));
        }
        lines
    }

    /// Gets one file and opens it in the sandbox when there is one, else reads it in the engine.
    async fn open_upload(
        &self,
        workspace: &Workspace<'_>,
        file: &FileAttachment,
    ) -> Result<Upload, String> {
        let content = self.fetch_upload(workspace.ctx, file).await?;
        let bytes = content.len();
        let sandbox = self
            .deps
            .sandbox
            .as_ref()
            .filter(|sandbox| sandbox.enabled());
        let opened = match sandbox {
            Some(sandbox) if sandbox.converts() => {
                self.convert_in_sandbox(workspace, sandbox, file, &content)
                    .await?
            }
            Some(sandbox) => {
                self.read_beside_sandbox(workspace, sandbox, file, content)
                    .await?
            }
            None => match read_in_background(file, content).await {
                Ok(text) => Opened::InEngine(self.file_text(&text, &workspace.terms)),
                Err(unread) => Opened::Failed(unread.reason().to_owned()),
            },
        };
        Ok(Upload { bytes, opened })
    }

    /// The bytes of a file: decoded when sent inline, else downloaded.
    async fn fetch_upload(
        &self,
        ctx: &RequestContext,
        file: &FileAttachment,
    ) -> Result<Vec<u8>, String> {
        if let Some(data) = &file.data {
            return base64::engine::general_purpose::STANDARD
                .decode(data.trim())
                .map_err(|_| "the file was not sent whole".to_owned());
        }
        let Some(files) = &self.deps.files else {
            return Err("files cannot be opened here".to_owned());
        };
        files
            .fetch(ctx, file)
            .await
            .map_err(|error| error.to_string())
    }

    /// Puts the file in a sandbox that has the converters, and converts it there.
    async fn convert_in_sandbox(
        &self,
        workspace: &Workspace<'_>,
        sandbox: &Arc<dyn Sandbox>,
        file: &FileAttachment,
        content: &[u8],
    ) -> Result<Opened, String> {
        let path = put(workspace, sandbox, &workspace_name(file), content).await?;
        let request = SandboxRequest {
            command: convert_command(&path, &workspace.terms, &self.text_limits()),
            session: Some(workspace.session.clone()),
        };
        let text = match sandbox.run(workspace.ctx, &request).await {
            Ok(output) if output.exit_code == 0 => Some(parse_converted(&output.stdout)),
            Ok(output) => {
                tracing::warn!(file = %file.name, stderr = %output.stderr, "attached file not converted");
                None
            }
            Err(error) => {
                tracing::warn!(file = %file.name, %error, "attached file not converted");
                None
            }
        };
        Ok(Opened::InSandbox { path, text })
    }

    /// Puts the file in a sandbox without converters, with a text copy the engine made beside it.
    async fn read_beside_sandbox(
        &self,
        workspace: &Workspace<'_>,
        sandbox: &Arc<dyn Sandbox>,
        file: &FileAttachment,
        content: Vec<u8>,
    ) -> Result<Opened, String> {
        let name = workspace_name(file);
        let path = put(workspace, sandbox, &name, &content).await?;
        let Ok(text) = read_in_background(file, content).await else {
            return Ok(Opened::InSandbox { path, text: None });
        };
        // The prompt points at a text copy beside the file, as the converters leave one.
        let copy_name = format!("{name}.txt");
        if let Err(error) = put(workspace, sandbox, &copy_name, text.as_bytes()).await {
            tracing::warn!(file = %file.name, %error, "text copy not written");
        }
        Ok(Opened::InSandbox {
            path,
            text: Some(self.file_text(&text, &workspace.terms)),
        })
    }

    /// The start of a text and its passages that match terms.
    fn file_text(&self, text: &str, terms: &[String]) -> FileText {
        let limits = self.text_limits();
        FileText {
            read_by_ocr: false,
            chars: text.chars().count(),
            preview: text.trim().chars().take(limits.preview_chars).collect(),
            matches: find_passages(text, terms, limits.match_chars),
        }
    }

    /// How much of a file reaches the prompt, as configured.
    fn text_limits(&self) -> TextLimits {
        TextLimits {
            preview_chars: self.config.upload_preview_chars,
            match_chars: self.config.upload_match_chars,
            ocr_pages: self.config.upload_ocr_pages,
        }
    }

    /// Puts what became of a file on the trace, and a failure in the logs too.
    fn report_upload(&self, ctx: &RequestContext, file: &FileAttachment, upload: &Upload) {
        let (path, error) = match &upload.opened {
            Opened::InSandbox { path, .. } => (Some(path.clone()), None),
            Opened::InEngine(_) => (None, None),
            Opened::Failed(reason) => (None, Some(reason.clone())),
        };
        if let Some(reason) = &error {
            tracing::warn!(file = %file.name, %reason, "attached file not opened");
        }
        self.deps.trace.emit(
            ctx,
            TraceEvent::FileAttached {
                name: file.name.clone(),
                bytes: upload.bytes,
                path,
                error,
            },
        );
    }

    /// The prompt line for one file, in the wording that fits what became of it.
    fn upload_line(&self, file: &FileAttachment, session: &str, upload: Upload) -> String {
        let bytes = upload.bytes;
        match upload.opened {
            Opened::InEngine(text) => {
                let line = name_file(&self.prompt.upload_inline_line, file, bytes);
                let chars = text.chars.to_string();
                show_text(&line, &chars, &text)
            }
            Opened::InSandbox { path, text } => {
                let text = text.unwrap_or_default();
                let template = if text.chars > 0 {
                    &self.prompt.upload_line
                } else {
                    &self.prompt.upload_raw_line
                };
                let line = name_file(template, file, bytes)
                    .replace("{path}", &path)
                    .replace("{text_path}", &format!("{path}.txt"))
                    .replace("{session}", session);
                let note = if text.read_by_ocr {
                    " (read by OCR)"
                } else {
                    ""
                };
                show_text(&line, &format!("{}{note}", text.chars), &text)
            }
            Opened::Failed(reason) => {
                name_file(&self.prompt.upload_failed_line, file, 0).replace("{reason}", &reason)
            }
        }
    }
}

/// The name a file gets in the workspace.
fn workspace_name(file: &FileAttachment) -> String {
    format!("upload-{}", file.safe_name())
}

/// Writes one file to the workspace and returns its path there.
async fn put(
    workspace: &Workspace<'_>,
    sandbox: &Arc<dyn Sandbox>,
    name: &str,
    content: &[u8],
) -> Result<String, String> {
    sandbox
        .put(workspace.ctx, &workspace.session, name, content)
        .await
        .map_err(|error| error.to_string())
}

// parsing a pdf can take seconds and never lets go of the thread. on a normal async thread that
// would freeze every other student, so it gets a thread of its own.
/// The text of a file, read on a blocking thread.
async fn read_in_background(file: &FileAttachment, content: Vec<u8>) -> Result<String, Unread> {
    let file = file.clone();
    tokio::task::spawn_blocking(move || read_text(&file, &content))
        .await
        .unwrap_or(Err(Unread::NoText))
}

/// Fills in the name, type and size of a file.
fn name_file(template: &str, file: &FileAttachment, bytes: usize) -> String {
    let kind = if file.media_type.is_empty() {
        "unknown type"
    } else {
        &file.media_type
    };
    template
        .replace("{name}", &file.name)
        .replace("{kind}", kind)
        .replace("{size}", &readable_size(bytes))
}

/// Fills in how long the text of a file is, its start, and the passages that match.
fn show_text(line: &str, chars: &str, text: &FileText) -> String {
    let matches = if text.matches.is_empty() {
        "(no passage holds the words of the question)"
    } else {
        &text.matches
    };
    line.replace("{chars}", chars)
        .replace("{preview}", &text.preview)
        .replace("{matches}", matches)
}

/// A byte count as a person reads it.
fn readable_size(bytes: usize) -> String {
    #[allow(clippy::cast_precision_loss)]
    let kilobytes = bytes as f64 / 1024.0;
    if kilobytes < 1024.0 {
        format!("{kilobytes:.0} KB")
    } else {
        format!("{:.1} MB", kilobytes / 1024.0)
    }
}
