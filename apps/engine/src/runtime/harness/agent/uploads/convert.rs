//! Text from an attached file by way of the sandbox: the command that converts it, and its output.

// a file from a stranger is not something we want to parse in our own process. so when there is a
// docker sandbox we run the proper tools (pdftotext, ocr, pandas) in there and only read what
// they print.

/// How much of a file reaches the prompt.
#[derive(Debug, Clone, Copy)]
pub struct TextLimits {
    /// Characters shown from the start of the file.
    pub preview_chars: usize,
    /// Characters of matching passages.
    pub match_chars: usize,
    /// Pages of a scan that are read by OCR.
    pub ocr_pages: u32,
}

/// The text of a file, as the prompt shows it.
#[derive(Debug, Clone, Default)]
pub struct FileText {
    /// The file was a scan and its text comes from OCR.
    pub read_by_ocr: bool,
    /// Characters in the whole text.
    pub chars: usize,
    /// The start of the text.
    pub preview: String,
    /// The passages that match the question.
    pub matches: String,
}

// one shell script does the whole conversion so its a single sandbox call. the CHARS and ===
// lines in the output are just markers, parse_converted() below splits on them.
/// The sandbox command that turns an uploaded file at path into text beside it at path.txt.
pub fn convert_command(path: &str, terms: &[String], limits: &TextLimits) -> String {
    let words = terms.join(" ");
    let TextLimits {
        preview_chars,
        match_chars,
        ocr_pages,
    } = limits;
    format!(
        r#"f={path}; t={path}.txt; : > "$t"
case "$(printf %s "$f" | tr A-Z a-z)" in
*.pdf) pdftotext -layout "$f" "$t" 2>/dev/null
  if [ "$(tr -d '[:space:]' < "$t" | wc -c)" -lt 10 ]; then
    pdftoppm -r 150 -png -l {ocr_pages} "$f" /tmp/ocr-page 2>/dev/null
    for p in /tmp/ocr-page*.png; do [ -e "$p" ] && tesseract "$p" - 2>/dev/null; done > "$t"
    rm -f /tmp/ocr-page*.png; echo OCR
  fi ;;
*.docx) python3 -c 'import docx,sys
d=docx.Document(sys.argv[1])
print("\n".join(p.text for p in d.paragraphs))
for tb in d.tables:
    for r in tb.rows: print("\t".join(c.text for c in r.cells))' "$f" > "$t" 2>/dev/null ;;
*.xlsx|*.xls) python3 -c 'import pandas,sys
for n,df in pandas.read_excel(sys.argv[1],sheet_name=None).items(): print("sheet: "+str(n)); print(df.to_csv(index=False))' "$f" > "$t" 2>/dev/null ;;
*) file -b --mime-type "$f" | grep -q -e '^text/' -e json -e xml && cp "$f" "$t" ;;
esac
echo "CHARS $(wc -c < "$t")"
echo "=== PREVIEW"
head -c {preview_chars} "$t"
echo
echo "=== MATCHES"
python3 -c 'import sys
lines=open(sys.argv[1],errors="replace").read().splitlines()
terms=sys.argv[3:]; limit=int(sys.argv[2])
ranked=[]
for i in range(len(lines)):
    window=" ".join(lines[max(0,i-1):i+3]).lower()
    score=sum(1 for w in terms if w in window)
    if score: ranked.append((-score,i))
ranked.sort()
kept=[]; used=0
for _,i in ranked:
    if any(abs(i-j)<5 for j in kept): continue
    block="\n".join(l.rstrip() for l in lines[max(0,i-1):i+5]).strip()
    if used+len(block)>limit: continue
    kept.append(i); used+=len(block)
    print("[line "+str(i+1)+"]\n"+block+"\n")
    if len(kept)==8: break' "$t" {match_chars} {words}"#
    )
}

/// Reads what the conversion printed.
pub fn parse_converted(stdout: &str) -> FileText {
    let read_by_ocr = stdout
        .lines()
        .next()
        .is_some_and(|line| line.trim() == "OCR");
    let chars = stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("CHARS "))
        .and_then(|count| count.trim().parse().ok())
        .unwrap_or(0);
    let after = |marker: &str| stdout.split_once(marker).map_or("", |(_, rest)| rest);
    let preview = after("=== PREVIEW\n")
        .split_once("\n=== MATCHES")
        .map_or("", |(head, _)| head);
    let matches = after("=== MATCHES\n");
    FileText {
        read_by_ocr,
        chars,
        preview: preview.trim().to_owned(),
        matches: matches.trim().to_owned(),
    }
}
