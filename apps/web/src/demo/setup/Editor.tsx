import Caret from "../Caret";
import type { Code, Tone } from "./code";
import MacWindow from "./MacWindow";

/** The repository tree the explorer shows. */
const EXPLORER = [
  "apps/",
  "  engine/src/runtime/tools/",
  "  evals/",
  "deploy/",
  ".env",
  "justfile",
  "sparky.toml",
];

/** Syntax colours of the editor theme. */
const TONES: Record<Tone, string> = {
  key: "text-[#9cdcfe]",
  string: "text-[#ce9178]",
  number: "text-[#b5cea8]",
  comment: "text-[#6a9955]",
  keyword: "text-[#c586c0]",
};

type EditorProps = {
  /** The open tabs, and the one in front. */
  tabs: string[];
  open: string;
  lines: Code[];
  /** Indexes of the lines with the diff gutter. */
  added: number[];
  /** Index of the line the caret is on. */
  cursor: number;
  t: number;
};

/** A code editor with the explorer, tabs, and the open file. */
const Editor = ({ tabs, open, lines, added, cursor, t }: EditorProps) => (
  <MacWindow title="SparkyAI">
    <div className="flex h-full bg-[#1e1e1e] font-mono text-[16px] leading-[25px] text-[#d4d4d4]">
      <Explorer open={open} />
      <div className="min-w-0 flex-1">
        <Tabs tabs={tabs} open={open} />
        <div className="py-3">
          {lines.map((line, index) => (
            <CodeLine key={index} number={index + 1} line={line} isAdded={added.includes(index)} hasCaret={index === cursor} t={t} />
          ))}
        </div>
      </div>
    </div>
  </MacWindow>
);

const Explorer = ({ open }: { open: string }) => (
  <aside className="w-72 shrink-0 bg-[#181818] px-3 py-4 font-sans text-[14px] leading-6 text-[#cccccc]">
    <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#8b8b8b]">Explorer</p>
    {EXPLORER.map((row) => (
      <p key={row} className={`whitespace-pre rounded px-2 ${row.trim() === open ? "bg-[#37373d] text-white" : ""}`}>
        {row}
      </p>
    ))}
  </aside>
);

const Tabs = ({ tabs, open }: { tabs: string[]; open: string }) => (
  <div className="flex h-10 bg-[#181818] font-sans text-[14px]">
    {tabs.map((tab) => (
      <span
        key={tab}
        className={`flex items-center border-r border-[#2b2b2b] px-5 ${tab === open ? "border-t-2 border-t-[#0078d4] bg-[#1e1e1e] text-white" : "text-[#9d9d9d]"}`}
      >
        {tab}
      </span>
    ))}
  </div>
);

type CodeLineProps = { number: number; line: Code; isAdded: boolean; hasCaret: boolean; t: number };

const CodeLine = ({ number, line, isAdded, hasCaret, t }: CodeLineProps) => (
  <p className={`flex whitespace-pre ${lineColor(isAdded, hasCaret)}`}>
    <span className={`w-1 shrink-0 ${isAdded ? "bg-[#487e02]" : ""}`} />
    <span className="w-12 shrink-0 pr-4 text-right text-[#6e7681]">{number}</span>
    {line.map((run, index) => (
      <span key={index} className={run.tone ? TONES[run.tone] : ""}>
        {run.text}
      </span>
    ))}
    {hasCaret && <Caret t={t} className="ml-px h-[22px] w-0.5 -translate-y-px bg-[#aeafad]" />}
  </p>
);

const lineColor = (isAdded: boolean, hasCaret: boolean) => {
  if (isAdded) return "bg-[#23351f]";
  return hasCaret ? "bg-[#2a2d2e]" : "";
};

export default Editor;
