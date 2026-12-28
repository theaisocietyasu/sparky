/** An answer split into its prose and the tap-to-answer choices the engine put in a choices block. */
export type Split = { text: string; choices: string[] };

const BLOCK = /```choices[^\n]*\n([\s\S]*?)```\s*/g;
const OPEN_BLOCK = /```choices[\s\S]*$/;
const LIST_MARK = /^\s*[-*\d.)]*\s*/;
const MAX_CHOICES = 4;
const MAX_CHOICE_CHARS = 60;

// the model can only write text, so how does it offer buttons? it writes a ```choices block with
// one answer per line, and here we cut that block out of the text and turn the lines into buttons.
//
// OPEN_BLOCK is for the half written one. while streaming the closing ``` isnt there yet, so
// without this you would see the raw block for a second.
/** Takes every choices block out of the text. An unclosed block, still streaming, is hidden. */
export const splitChoices = (raw: string): Split => {
  const choices: string[] = [];
  for (const [, body] of raw.matchAll(BLOCK)) {
    for (const line of body.split("\n")) {
      const choice = line.replace(LIST_MARK, "").trim();
      if (!choice || choices.length === MAX_CHOICES || choices.includes(choice)) continue;
      choices.push(choice.slice(0, MAX_CHOICE_CHARS));
    }
  }
  const text = raw.replace(BLOCK, "").replace(OPEN_BLOCK, "").trimEnd();
  return { text, choices };
};
