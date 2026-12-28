//! Files a caller attaches: copied into the sandbox workspace and named in the prompt.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::core::tests::support::{MemorySink, Scripted, ctx, text};
use crate::core::traits::tools::files::FileSource;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::agent::AgentConfig;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::file::{FileAttachment, FileError};
use crate::core::types::tools::sandbox::{
    SandboxCommand, SandboxError, SandboxOutput, SandboxRequest, SandboxSession,
};
use crate::core::types::trace::TraceEvent;
use crate::runtime::harness::agent::{Agent, AgentDeps};
use crate::runtime::harness::safety::policy::RiskPolicy;
use crate::runtime::harness::tools::ToolSet;
use crate::runtime::tools::files::HttpFiles;

/// A file source holding fixed bytes for every link, or refusing every link.
struct Served(Result<Vec<u8>, String>);

#[async_trait]
impl FileSource for Served {
    async fn fetch(
        &self,
        _ctx: &RequestContext,
        _file: &FileAttachment,
    ) -> Result<Vec<u8>, FileError> {
        self.0.clone().map_err(FileError::Fetch)
    }
}

/// A sandbox that records what is written to it and answers every command with converted.
#[derive(Default)]
struct Workspace {
    written: Mutex<Vec<(String, String, usize)>>,
    ran: Mutex<Vec<String>>,
    converted: Option<String>,
}

impl Workspace {
    fn converting(stdout: &str) -> Self {
        Self {
            converted: Some(stdout.to_owned()),
            ..Self::default()
        }
    }
}

#[async_trait]
impl Sandbox for Workspace {
    async fn run(
        &self,
        _ctx: &RequestContext,
        request: &SandboxRequest,
    ) -> Result<SandboxOutput, SandboxError> {
        if let Ok(mut ran) = self.ran.lock() {
            ran.push(request.command.clone());
        }
        match &self.converted {
            Some(stdout) => Ok(SandboxOutput {
                exit_code: 0,
                stdout: stdout.clone(),
                stderr: String::new(),
                session: request.session.clone(),
            }),
            None => Err(SandboxError::Refused("not in this test".into())),
        }
    }
    fn enabled(&self) -> bool {
        true
    }
    fn set_enabled(&self, _on: bool) {}
    fn sessions(&self) -> Vec<SandboxSession> {
        Vec::new()
    }
    fn commands(&self) -> Vec<SandboxCommand> {
        Vec::new()
    }
    async fn kill(&self, _name: &str) -> Result<(), SandboxError> {
        Ok(())
    }
    async fn put(
        &self,
        _ctx: &RequestContext,
        session: &str,
        name: &str,
        content: &[u8],
    ) -> Result<String, SandboxError> {
        if let Ok(mut written) = self.written.lock() {
            written.push((session.to_owned(), name.to_owned(), content.len()));
        }
        Ok(format!("/tmp/{name}"))
    }
}

fn syllabus() -> FileAttachment {
    FileAttachment {
        url: "https://cdn.discordapp.com/attachments/1/2/syllabus.pdf".into(),
        name: "CSE 310 syllabus.pdf".into(),
        media_type: "application/pdf".into(),
        size: 1_200,
        data: None,
    }
}

fn agent_with(
    model: Scripted,
    files: Served,
    workspace: Arc<Workspace>,
) -> (Agent, Arc<MemorySink>) {
    let sink = Arc::new(MemorySink::new());
    let deps = AgentDeps {
        model: Arc::new(model),
        tools: ToolSet::new(),
        policy: Arc::new(RiskPolicy::default()),
        trace: sink.clone(),
        conversations: None,
        memory: None,
        confirmations: None,
        compactor: None,
        guardrail: None,
        sandbox: Some(workspace),
        files: Some(Arc::new(files)),
    };
    (Agent::new(deps, AgentConfig::default(), "sys"), sink)
}

/// Every message the model was sent on its first call, joined.
fn first_prompt(model: &Scripted) -> Arc<Mutex<Vec<crate::core::types::model::ModelRequest>>> {
    model.sent()
}

#[tokio::test]
async fn an_attached_file_lands_in_the_workspace_and_its_text_reaches_the_prompt() {
    let model = Scripted::new(vec![Ok(text("The midterm is on October 14."))]);
    let sent = first_prompt(&model);
    let workspace = Arc::new(Workspace::converting(
        "CHARS 4200\n=== PREVIEW\nCSE 310 Data Structures\n=== MATCHES\n[line 40]\nMidterm exam: October 14",
    ));
    let (agent, sink) = agent_with(model, Served(Ok(vec![b'%'; 1_200])), workspace.clone());
    let ctx = ctx().with_files(vec![syllabus()]);
    assert!(agent.run(&ctx, "when is the midterm?").await.is_ok());

    let written = workspace.written.lock().map_or_default(|w| w.clone());
    assert_eq!(written.len(), 1, "{written:?}");
    let (session, name, bytes) = &written[0];
    assert_eq!(name, "upload-CSE_310_syllabus.pdf");
    assert_eq!(*bytes, 1_200);

    let prompt: String = sent
        .lock()
        .ok()
        .and_then(|r| r.first().cloned())
        .map_or_default(|r| r.messages.iter().map(|m| m.content.clone()).collect());
    assert!(
        prompt.contains("/tmp/upload-CSE_310_syllabus.pdf"),
        "{prompt}"
    );
    assert!(prompt.contains(&format!("session {session}")), "{prompt}");
    assert!(prompt.contains("CSE 310 Data Structures"), "{prompt}");
    assert!(
        prompt.contains("[line 40]\nMidterm exam: October 14"),
        "{prompt}"
    );
    assert!(prompt.contains("4200 characters"), "{prompt}");
    assert!(
        prompt.contains("/tmp/upload-CSE_310_syllabus.pdf.txt"),
        "{prompt}"
    );
    let ran = workspace.ran.lock().map_or_default(|r| r.clone());
    assert!(
        ran.first().is_some_and(|c| c.contains("pdftotext")),
        "the file is turned into text in the sandbox: {ran:?}"
    );
    let at_input = sent
        .lock()
        .ok()
        .and_then(|r| r.first().cloned())
        .is_some_and(|r| {
            let n = r.messages.len();
            r.messages
                .get(n.saturating_sub(2))
                .is_some_and(|m| m.content.contains("Midterm exam"))
        });
    assert!(at_input, "the file sits just before the question");
    assert!(
        sink.records()
            .iter()
            .any(|r| matches!(&r.event, TraceEvent::FileAttached { error: None, .. }))
    );
}

#[tokio::test]
async fn a_file_no_text_came_out_of_is_left_for_the_model_to_open() {
    let model = Scripted::new(vec![Ok(text("It is an image."))]);
    let sent = first_prompt(&model);
    let workspace = Arc::new(Workspace::converting(
        "CHARS 0\n=== PREVIEW\n\n=== MATCHES\n",
    ));
    let (agent, _) = agent_with(model, Served(Ok(vec![0; 10])), workspace);
    let ctx = ctx().with_files(vec![syllabus()]);
    assert!(agent.run(&ctx, "what is this").await.is_ok());
    let prompt: String = sent
        .lock()
        .ok()
        .and_then(|r| r.first().cloned())
        .map_or_default(|r| r.messages.iter().map(|m| m.content.clone()).collect());
    assert!(prompt.contains("no text could be pulled"), "{prompt}");
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_named_as_unopened() {
    let model = Scripted::new(vec![Ok(text("I could not open it."))]);
    let sent = first_prompt(&model);
    let workspace = Arc::new(Workspace::default());
    let (agent, _) = agent_with(
        model,
        Served(Err("connection refused".into())),
        workspace.clone(),
    );
    let ctx = ctx().with_files(vec![syllabus()]);
    assert!(agent.run(&ctx, "summarise this").await.is_ok());
    assert!(
        workspace.written.lock().is_ok_and(|w| w.is_empty()),
        "nothing is written"
    );
    let prompt: String = sent
        .lock()
        .ok()
        .and_then(|r| r.first().cloned())
        .map_or_default(|r| r.messages.iter().map(|m| m.content.clone()).collect());
    assert!(prompt.contains("could not be opened"), "{prompt}");
    assert!(prompt.contains("connection refused"), "{prompt}");
}

#[test]
fn only_files_within_the_cap_are_accepted_and_names_cannot_leave_the_workspace() {
    let big = FileAttachment {
        size: 3_000_000,
        data: None,
        ..syllabus()
    };
    let kept = FileAttachment::accepted(vec![big, syllabus()], 4, 2_000_000);
    assert_eq!(kept, vec![syllabus()]);
    let sneaky = FileAttachment {
        name: "../../etc/passwd".into(),
        ..syllabus()
    };
    for name in [
        "../../etc/passwd",
        "a..pdf",
        ".hidden",
        "x".repeat(200).as_str(),
    ] {
        let file = FileAttachment {
            name: name.to_owned(),
            ..syllabus()
        };
        let safe = format!("upload-{}", file.safe_name());
        assert!(
            crate::core::types::tools::sandbox::validate_file_name(&safe).is_ok(),
            "{name} became {safe}, which the workspace refuses"
        );
    }
    assert!(!sneaky.safe_name().contains('/'));
}

#[tokio::test]
async fn a_link_off_the_allowed_hosts_is_never_fetched() {
    let Ok(files) = HttpFiles::new(vec!["cdn.discordapp.com".into()], 2_000_000) else {
        unreachable!("the client builds")
    };
    for link in [
        "https://169.254.169.254/latest/meta-data",
        "http://cdn.discordapp.com/a.pdf",
        "https://evil.example/cdn.discordapp.com/a.pdf",
    ] {
        let file = FileAttachment {
            url: link.into(),
            ..syllabus()
        };
        let out = files.fetch(&ctx(), &file).await;
        assert!(matches!(out, Err(FileError::Host(_))), "{link}: {out:?}");
    }
}

/// Live check that every kind of document a student uploads comes out as text in the real image.
#[tokio::test]
#[ignore = "needs a container runtime"]
async fn every_document_kind_comes_out_as_text_in_the_real_sandbox() {
    use std::time::Duration;

    use crate::core::types::tools::sandbox::Limits;
    use crate::runtime::harness::agent::uploads::convert::{
        TextLimits, convert_command, parse_converted,
    };
    use crate::runtime::harness::agent::uploads::passages::search_terms;
    use crate::runtime::tools::sandbox::ContainerSandbox;

    let s = ContainerSandbox::new(Limits {
        timeout: Duration::from_mins(1),
        ..Limits::default()
    });
    let ctx = RequestContext::new("g", "u", Duration::from_mins(3));
    let session = "uploadkinds";
    let make = r#"python3 - <<'PY'
import docx, openpyxl
from PIL import Image, ImageDraw
d = docx.Document(); d.add_paragraph("Intro"); d.add_paragraph("The midterm exam is on October 14 in COOR 170."); d.save("/tmp/upload-syllabus.docx")
wb = openpyxl.Workbook(); ws = wb.active; ws.append(["course", "room"]); ws.append(["CSE 310", "COOR 170"]); wb.save("/tmp/upload-rooms.xlsx")
open("/tmp/upload-grades.csv", "w").write("student,grade\nsparky,A\n")
img = Image.new("RGB", (900, 200), "white"); ImageDraw.Draw(img).text((20, 80), "FAFSA DEADLINE JUNE 30", fill="black")
img.resize((2700, 600)).save("/tmp/upload-scan.pdf")
PY
python3 -c 'from PIL import Image, ImageDraw
i = Image.new("RGB", (900, 200), "white"); ImageDraw.Draw(i).text((20, 80), "Office hours are Tuesday at 3pm", fill="black")
i.resize((2700, 600)).save("/tmp/hours.png")'
tesseract /tmp/hours.png /tmp/upload-hours pdf 2>/dev/null
echo made"#;
    let Ok(out) = s
        .run(
            &ctx,
            &SandboxRequest {
                command: make.into(),
                session: Some(session.into()),
            },
        )
        .await
    else {
        unreachable!("the runtime answered")
    };
    assert!(out.stdout.contains("made"), "{}", out.stderr);

    let limits = TextLimits {
        preview_chars: 800,
        match_chars: 2_400,
        ocr_pages: 3,
    };
    for (path, question, want, ocr) in [
        (
            "/tmp/upload-syllabus.docx",
            "when is the midterm",
            "October 14",
            false,
        ),
        (
            "/tmp/upload-rooms.xlsx",
            "which room is CSE 310 in",
            "COOR 170",
            false,
        ),
        (
            "/tmp/upload-grades.csv",
            "what grade did sparky get",
            "sparky,A",
            false,
        ),
        (
            "/tmp/upload-hours.pdf",
            "when are office hours",
            "Tuesday at 3pm",
            false,
        ),
        ("/tmp/upload-scan.pdf", "fafsa deadline", "JUNE 30", true),
    ] {
        let Ok(out) = s
            .run(
                &ctx,
                &SandboxRequest {
                    command: convert_command(path, &search_terms(question), &limits),
                    session: Some(session.into()),
                },
            )
            .await
        else {
            unreachable!("the runtime answered")
        };
        let text = parse_converted(&out.stdout);
        assert!(
            text.chars > 0,
            "{path}: no text. stdout {} stderr {}",
            out.stdout,
            out.stderr
        );
        assert_eq!(text.read_by_ocr, ocr, "{path}");
        let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat(&text.preview).contains(want) || flat(&text.matches).contains(want),
            "{path}: {want} not found in {text:?}"
        );
    }
}

/// The text of every message on the first model call.
fn first_text(sent: &Arc<Mutex<Vec<crate::core::types::model::ModelRequest>>>) -> String {
    sent.lock()
        .ok()
        .and_then(|r| r.first().cloned())
        .map_or_default(|r| r.messages.iter().map(|m| m.content.clone()).collect())
}

fn inline(name: &str, media_type: &str, body: &[u8]) -> FileAttachment {
    use base64::Engine as _;
    FileAttachment {
        url: String::new(),
        name: name.into(),
        media_type: media_type.into(),
        size: body.len() as u64,
        data: Some(base64::engine::general_purpose::STANDARD.encode(body)),
    }
}

fn agent_without_sandbox(model: Scripted) -> Agent {
    let deps = AgentDeps {
        model: Arc::new(model),
        tools: ToolSet::new(),
        policy: Arc::new(RiskPolicy::default()),
        trace: Arc::new(MemorySink::new()),
        conversations: None,
        memory: None,
        confirmations: None,
        compactor: None,
        guardrail: None,
        sandbox: None,
        files: None,
    };
    Agent::new(deps, AgentConfig::default(), "sys")
}

#[tokio::test]
async fn an_inline_text_file_is_read_in_the_engine_without_a_sandbox() {
    let model = Scripted::new(vec![Ok(text("October 14."))]);
    let sent = first_prompt(&model);
    let agent = agent_without_sandbox(model);
    let notes = "CSE 310 Data Structures\n\nWeek 1: arrays\nWeek 7: midterm exam on October 14\n";
    let ctx = ctx().with_files(vec![inline("notes.md", "text/markdown", notes.as_bytes())]);
    assert!(agent.run(&ctx, "when is the midterm?").await.is_ok());
    let prompt = first_text(&sent);
    assert!(prompt.contains("The user attached notes.md"), "{prompt}");
    assert!(prompt.contains("CSE 310 Data Structures"), "{prompt}");
    let (_, passages) = prompt
        .split_once("most words of the question:")
        .unwrap_or_default();
    assert!(passages.contains("midterm exam on October 14"), "{prompt}");
    assert!(!prompt.contains("sandbox workspace"), "{prompt}");
}

#[tokio::test]
async fn a_file_the_engine_cannot_read_is_named_with_the_reason() {
    let model = Scripted::new(vec![Ok(text("I cannot open it."))]);
    let sent = first_prompt(&model);
    let agent = agent_without_sandbox(model);
    let ctx = ctx().with_files(vec![inline(
        "slides.pptx",
        "application/vnd.ms-powerpoint",
        b"PK\x03\x04\0\0",
    )]);
    assert!(agent.run(&ctx, "summarize this").await.is_ok());
    let prompt = first_text(&sent);
    assert!(prompt.contains("slides.pptx"), "{prompt}");
    assert!(
        prompt.contains("only PDF, text, CSV, JSON and code files"),
        "{prompt}"
    );
}

#[test]
fn passages_rank_lines_by_the_question_words() {
    use crate::runtime::harness::agent::uploads::passages::find_passages;
    let text = "intro\nnothing here\nmore filler\n\n\n\n\n\n\nfinal exam is in May\nroom 101\n";
    let found = find_passages(text, &["exam".into(), "may".into()], 1_000);
    assert!(found.contains("final exam is in May"), "{found}");
    assert!(!found.contains("intro"), "{found}");
}

#[test]
fn an_oversized_inline_file_is_not_accepted() {
    let big = inline("big.txt", "text/plain", &vec![b'a'; 3_000]);
    let small = inline("small.txt", "text/plain", b"hi");
    let kept = FileAttachment::accepted(vec![big, small], 4, 2_000);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].name, "small.txt");
}

#[test]
fn a_pdf_is_read_in_the_engine() {
    use crate::runtime::harness::agent::uploads::read::read_text;
    let file = inline("syllabus.pdf", "application/pdf", b"");
    let Ok(out) = read_text(&file, include_bytes!("fixtures/syllabus.pdf")) else {
        unreachable!("the fixture has a text layer")
    };
    assert!(out.contains("Midterm exam: October 14"), "{out}");
}

#[test]
fn an_inline_file_from_the_web_needs_no_url() {
    let body = r#"{"name":"notes.md","media_type":"text/markdown","size":2,"data":"aGk="}"#;
    let file: Result<FileAttachment, _> = serde_json::from_str(body);
    let Ok(file) = file else {
        unreachable!("the web sends inline files without a url: {file:?}")
    };
    assert_eq!(file.url, "");
    assert_eq!(FileAttachment::accepted(vec![file], 4, 2_000).len(), 1);
}
