import { Fragment, type ReactNode } from "react";

/** The inline spans of a line: bold, code, and a mention of the bot. Bold can hold the other two. */
const SPANS = /(\*\*[^*]+\*\*|`[^`]+`|@Sparky)/g;

/** Message content in the subset of Discord markdown the bot writes: subtext, lists, bold and code. */
const Markdown = ({ text }: { text: string }) => (
  <div className="[overflow-wrap:anywhere]">
    {text.split("\n").map((line, index) => (
      <Line key={index} text={line} />
    ))}
  </div>
);

const Line = ({ text }: { text: string }) => {
  if (text === "") return <div className="h-[1.375em]" />;
  if (text.startsWith("-# ")) return <div className="text-[0.8125rem] leading-[1.15rem] text-[#949ba4]">{renderSpans(text.slice(3))}</div>;
  if (text.startsWith("- ")) {
    return (
      <div className="flex gap-2 pl-1">
        <span aria-hidden>&bull;</span>
        <span>{renderSpans(text.slice(2))}</span>
      </div>
    );
  }
  return <div>{renderSpans(text)}</div>;
};

const renderSpans = (text: string): ReactNode[] =>
  text
    .split(SPANS)
    .filter(Boolean)
    .map((part, index) => <Fragment key={index}>{renderSpan(part)}</Fragment>);

const renderSpan = (part: string): ReactNode => {
  if (part.startsWith("**") && part.endsWith("**")) return <strong className="font-semibold text-[#f2f3f5]">{renderSpans(part.slice(2, -2))}</strong>;
  if (part.startsWith("`") && part.endsWith("`")) {
    return <code className="rounded-[4px] bg-[#2b2d31] px-[0.2em] py-[0.1em] font-mono text-[0.85em]">{part.slice(1, -1)}</code>;
  }
  if (part === "@Sparky") return <Mention />;
  return part;
};

/** A mention of the bot, as Discord paints it. */
export const Mention = () => <span className="rounded-[3px] bg-[#5865f2]/30 px-0.5 font-medium text-[#c9cdfb]">@Sparky</span>;

export default Markdown;
