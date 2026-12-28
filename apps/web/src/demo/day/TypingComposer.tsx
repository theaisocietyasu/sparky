import Composer from "@/components/discord/Composer";
import { Mention } from "@/components/discord/Markdown";
import Caret from "../Caret";
import { typed } from "../timeline";
import type { Beats } from "./turn";

/** The message box while the student types a question, and empty again once it is sent. */
const TypingComposer = ({
  placeholder,
  text,
  t,
  beats,
  hasMention = false,
}: {
  placeholder: string;
  text: string;
  t: number;
  beats: Beats;
  /** Whether the question starts with a mention of the bot. */
  hasMention?: boolean;
}) => (
  <Composer placeholder={placeholder}>
    {t >= beats.typing && t < beats.sent && (
      <span>
        {hasMention && <Mention />}
        {hasMention && " "}
        {typed(text, t, beats.typing, beats.typedOut)}
        <Caret t={t} className="ml-px h-5 w-0.5 translate-y-1 bg-[#dbdee1]" />
      </span>
    )}
  </Composer>
);

export default TypingComposer;
