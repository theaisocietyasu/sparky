//! Text from an attached file read in the engine itself, for hosts with no sandbox.

use crate::core::types::conversation::file::FileAttachment;

/// Extensions read as plain text.
const TEXT_EXTENSIONS: [&str; 24] = [
    "txt", "md", "csv", "tsv", "json", "xml", "yaml", "yml", "toml", "html", "htm", "css", "js",
    "ts", "tsx", "py", "rs", "java", "c", "cpp", "h", "go", "sql", "tex",
];

/// Words in a media type that mean the file is plain text.
const TEXT_TYPES: [&str; 5] = ["json", "xml", "yaml", "csv", "javascript"];

/// Why no text came out of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The type is not one the engine reads.
    Kind,
    /// A PDF with no text layer, such as a scan.
    NoText,
}

impl Unread {
    /// The reason, as the prompt says it.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Kind => "only PDF, text, CSV, JSON and code files can be read here",
            Self::NoText => "no text could be pulled from it, it may be a scan",
        }
    }
}

/// The text of a PDF or text file. Blocking: a PDF is parsed here.
pub fn read_text(file: &FileAttachment, bytes: &[u8]) -> Result<String, Unread> {
    let text = if is_pdf(file) {
        pdf_extract::extract_text_from_mem(bytes).map_err(|_| Unread::NoText)?
    } else if is_text(file) && !bytes.contains(&0) {
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        return Err(Unread::Kind);
    };
    if text.trim().is_empty() {
        return Err(Unread::NoText);
    }
    Ok(text)
}

/// The extension of the file name in lower case, or nothing.
fn extension(file: &FileAttachment) -> String {
    file.name
        .rsplit_once('.')
        .map_or_default(|(_, ext)| ext.to_ascii_lowercase())
}

/// Whether the type or the name says PDF.
fn is_pdf(file: &FileAttachment) -> bool {
    file.media_type.starts_with("application/pdf") || extension(file) == "pdf"
}

/// Whether the type or the name says plain text.
fn is_text(file: &FileAttachment) -> bool {
    let media_type = file.media_type.to_ascii_lowercase();
    media_type.starts_with("text/")
        || TEXT_TYPES.iter().any(|known| media_type.contains(known))
        || TEXT_EXTENSIONS.contains(&extension(file).as_str())
}
