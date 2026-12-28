import Message from "@/components/discord/Message";
import { PEOPLE, type Author, type LinkButton } from "@/components/discord/people";
import MentionThread from "../MentionThread";
import { progress, WHOLE_STAGE, type Scene } from "../timeline";
import { ME } from "./me";
import { beatsOf, runningAt, type Turn } from "./turn";
import TypingComposer from "./TypingComposer";

type Props = {
  title: string;
  turn: Turn;
  time: string;
  /** The source buttons under the finished answer. */
  sources: LinkButton[];
};

/** The camera on the message box, and on the thread. */
const ON_COMPOSER = { x: 760, y: 790, zoom: 1.45 };
const ON_THREAD = { x: 1220, y: 560, zoom: 1.3 };

/** Other students in the channel before the question. */
const CHATTER: { author: Author; text: string }[] = [
  { author: PEOPLE.devon, text: "anyone know if the MU starbucks line is still insane" },
  { author: PEOPLE.sam, text: "it's always insane lol" },
];

/** A mention in the server channel, answered in a thread. */
export const serverMentionScene = ({ title, turn, time, sources }: Props): Scene => {
  const beats = beatsOf(turn);
  return {
    title,
    length: beats.end,
    shots: [
      { t: 0, ...WHOLE_STAGE },
      { t: beats.typing - 0.2, ...ON_COMPOSER },
      { t: beats.sent, ...ON_COMPOSER },
      { t: beats.posted + 0.6, ...ON_THREAD },
      { t: beats.end - 1.0, ...ON_THREAD },
      { t: beats.end, ...WHOLE_STAGE },
    ],
    pointer: [{ t: 0, x: 700, y: 640, zoom: 1 }],
    clicks: [],
    keys: [],
    view: (t) => {
      const card = runningAt(turn, t - beats.posted);
      return (
        <MentionThread
          topic="Ask Sparky about classes, hours, shuttles and more. Mention it to start a thread."
          asker={ME}
          time={time}
          question={turn.question}
          earlier={CHATTER.map(({ author, text }) => (
            <Message key={text} author={author} time="Today at 12:14 PM" text={text} />
          ))}
          composer={<TypingComposer placeholder="Message #ask-sparky" text={turn.question} t={t} beats={beats} hasMention />}
          isAsked={t >= beats.sent}
          hasChip={t >= beats.sent + 0.2}
          opening={progress(t, beats.posted - 0.4, 0.4)}
          reply={card ? { text: card, buttons: t >= beats.finished ? sources : [] } : null}
        />
      );
    },
  };
};
