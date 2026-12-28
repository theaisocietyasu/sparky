import {
  finishedCard,
  liveResult,
  runningCard,
  sourceLabel,
  storedResult,
  thinkingStep,
  thoughtStep,
  toolDone,
  toolStarted,
  type ToolCall,
} from "@/components/discord/format";
import { PEOPLE, type Author, type LinkButton } from "@/components/discord/people";
import Composer from "@/components/discord/Composer";
import type { Server } from "@/components/discord/Sidebar";
import MentionThread from "../MentionThread";
import { progress } from "../timeline";
import { CAMPUS, MCP } from "./campus";

/** The campus Discord the bot answers in once deployed. */
const SERVER: Server = { name: CAMPUS.name, badge: "EU", className: "bg-[#1d3557] text-white" };

/** The first student to ask the newly deployed bot. */
const ASKER: Author = PEOPLE.jordan;

/** The timestamp on the question and the reply. */
const TIME = "Today at 9:14 AM";

/** What the student asks. */
const QUESTION = "is the rec center open over spring break, and what's for dinner at the commons tonight?";

/** The three calls: the indexed calendar page, the new live source, and the MCP server. */
const CALLS: ToolCall[] = [
  {
    tool: "search",
    args: { query: "spring break 2027 dates" },
    output: storedResult(CAMPUS.calendar.label, CAMPUS.calendar.url, "2 hours ago", "Spring 2027. Classes begin January 11. Spring break March 8 to 14."),
  },
  {
    tool: "search",
    args: { query: "rec center hours spring break", source: "rec_hours" },
    output: liveResult("rec_hours", CAMPUS.recCenter.url, "Spring break, March 8 to 14: Rec center 8:00am to 6:00pm. Pool closed. Regular hours resume March 15."),
  },
  {
    tool: MCP.tools[0],
    args: { hall: "commons", meal: "dinner" },
    output: "The Commons, dinner 5:00pm to 8:00pm: herb roast chicken, black bean burgers, pasta bar, salad bar.",
  },
];

/** The first thought line of the card. */
const THOUGHT = thoughtStep(
  "Three parts: spring break dates from the calendar, rec center hours from its live page, and tonight's dinner from the dining menu.",
);

/** The thought line after the calls returned. */
const WRAP = thoughtStep("I have the dates, the rec hours for that week, and the Commons menu.");

/** The finished answer. */
const ANSWER =
  "Yes. Over spring break (**March 8 to 14**) the rec center is open **8 AM to 6 PM**, and the pool is closed that week.\n\nDinner at the Commons tonight runs **5 to 8 PM**: herb roast chicken, black bean burgers, and the pasta bar.";

/** The source buttons under the finished answer. */
const SOURCES: LinkButton[] = [CAMPUS.calendar, CAMPUS.recCenter].map(({ label, url }) => ({ label: sourceLabel(label), href: url }));

/** When each beat happens. Card edits are 1.5 s apart, as bot.edit_every_ms. */
const AT = {
  asked: 0.5,
  chip: 0.8,
  threadOpens: 1.0,
  thinking: 1.5,
  calling: 3.0,
  called: 4.5,
  thinkingAgain: 6.0,
  answering: 7.5,
  finished: 9.0,
  buttonHovered: 10.0,
};

/** Sparky's card at time t, or null before it is posted. */
const cardAt = (t: number) => {
  const started = CALLS.map((call) => toolStarted(call.tool, call.args));
  const done = CALLS.map((call) => toolDone(call.tool, call.args, call.output));
  if (t < AT.thinking) return null;
  if (t < AT.calling) return runningCard([thinkingStep()], 0);
  if (t < AT.called) return runningCard([THOUGHT, ...started], 1);
  if (t < AT.thinkingAgain) return runningCard([THOUGHT, ...done], 2);
  if (t < AT.answering) return runningCard([THOUGHT, ...done, thinkingStep()], 3);
  if (t < AT.finished) return runningCard([THOUGHT, ...done, WRAP], 4, ANSWER.split("\n\n")[0]);
  return finishedCard([THOUGHT, ...done, WRAP], ANSWER);
};

/** The deployed bot answering in the campus server. */
const CampusDiscord = ({ t }: { t: number }) => {
  const card = cardAt(t);
  const buttons = t >= AT.finished ? SOURCES : [];
  const hovered = t >= AT.buttonHovered ? 1 : undefined;
  return (
    <MentionThread
      server={SERVER}
      topic={`Ask Sparky about ${CAMPUS.name}. Mention it to start a thread.`}
      asker={ASKER}
      time={TIME}
      question={QUESTION}
      composer={<Composer placeholder="Message #ask-sparky" />}
      isAsked={t >= AT.asked}
      hasChip={t >= AT.chip}
      opening={progress(t, AT.threadOpens, 0.4)}
      reply={card ? { text: card, buttons, hovered } : null}
    />
  );
};

export default CampusDiscord;
