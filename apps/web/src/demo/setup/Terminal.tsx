import Caret from "../Caret";
import { typed } from "../timeline";
import MacWindow from "./MacWindow";

/** Text that is typed between at and until, or output that is printed at once. */
export type Line = Command | Output;
type Command = { at: number; until: number; text: string };
type Output = { at: number; text: string; tone?: "ok" | "dim" };

/** Text colours of a line of output. */
const TONES = { ok: "text-[#7ee787]", dim: "text-[#8b949e]" };

/** A terminal that plays lines in time, with a caret on the line being typed. */
const Terminal = ({ lines, t, dirOf }: { lines: Line[]; t: number; dirOf: (index: number) => string }) => {
  const shown = lines.filter((line) => line.at <= t);
  const last = shown[shown.length - 1];
  const isTyping = last !== undefined && isCommand(last) && t < last.until;
  // an empty prompt waits at the bottom once the last command or its output is there.
  return (
    <MacWindow title="~/SparkyAI — zsh">
      <div className="space-y-1.5 p-6 font-mono text-[19px] leading-7 text-[#c9d1d9]">
        {shown.map((line, index) =>
          isCommand(line) ? (
            <p key={line.text}>
              <Prompt dir={dirOf(index)} />
              {typed(line.text, t, line.at, line.until)}
              {isTyping && line === last && <Caret t={t} />}
            </p>
          ) : (
            <p key={line.text} className={line.tone ? TONES[line.tone] : ""}>
              {line.text}
            </p>
          ),
        )}
        {!isTyping && (
          <p>
            <Prompt dir="~/SparkyAI" />
            <Caret t={t} />
          </p>
        )}
      </div>
    </MacWindow>
  );
};

const isCommand = (line: Line): line is Command => "until" in line;

/** A shell prompt, as zsh shows it in the repository. */
export const Prompt = ({ dir }: { dir: string }) => (
  <>
    <span className="text-[#7ee787]">dev@laptop</span> <span className="text-[#79c0ff]">{dir}</span> <span className="text-[#c9d1d9]">$</span>{" "}
  </>
);

export default Terminal;
