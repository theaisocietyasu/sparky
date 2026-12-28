/** One line of code: its text split into coloured runs. */
export type Code = { text: string; tone?: Tone }[];

/** A syntax colour. */
export type Tone = "key" | "string" | "number" | "comment" | "keyword";

/** One line of code from its runs: plain text, or text with its tone. */
export const code = (...runs: (string | [string, Tone])[]): Code =>
  runs.map((run) => (typeof run === "string" ? { text: run } : { text: run[0], tone: run[1] }));

/** The first count characters of lines, each line break counting as one. */
export const firstChars = (lines: Code[], count: number): Code[] => {
  const shown: Code[] = [];
  let left = count;
  for (const line of lines) {
    if (left < 0) break;
    const kept: Code = [];
    for (const run of line) {
      if (left <= 0) break;
      kept.push({ ...run, text: run.text.slice(0, left) });
      left -= run.text.length;
    }
    shown.push(kept);
    left -= 1;
  }
  return shown;
};

/** How many characters lines hold, each line break counting as one. */
export const countChars = (lines: Code[]) => {
  let count = 0;
  for (const line of lines) {
    for (const run of line) count += run.text.length;
    count += 1;
  }
  return count;
};
