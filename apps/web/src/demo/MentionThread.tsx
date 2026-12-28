import type { ReactNode } from "react";
import { threadName } from "@/components/discord/format";
import Message from "@/components/discord/Message";
import { SPARKY, type Author, type LinkButton } from "@/components/discord/people";
import type { Server } from "@/components/discord/Sidebar";
import ThreadChip from "@/components/discord/ThreadChip";
import Window from "@/components/discord/Window";

/** Width of the thread panel once open. */
const THREAD_WIDTH = 600;

/** Sparky's message in the thread: the card, its buttons, and the button under the pointer. */
type Reply = { text: string; buttons: LinkButton[]; hovered?: number };

type MentionThreadProps = {
  /** The server the channel is in, the landing page server when unset. */
  server?: Server;
  /** The channel topic in the header. */
  topic: string;
  /** The student who mentions Sparky. */
  asker: Author;
  /** The timestamp on both messages. */
  time: string;
  /** The question after the mention. */
  question: string;
  /** Messages above the mention. */
  earlier?: ReactNode;
  /** The message box under the channel. */
  composer: ReactNode;
  /** Whether the mention is posted. */
  isAsked: boolean;
  /** Whether the thread chip shows under the mention. */
  hasChip: boolean;
  /** How far the thread panel is open, 0 to 1. */
  opening: number;
  /** Sparky's message, or null before it is posted. */
  reply: Reply | null;
};

/** A mention in the server channel, answered in a thread that opens beside it. */
const MentionThread = ({ server, topic, asker, time, question, earlier, composer, isAsked, hasChip, opening, reply }: MentionThreadProps) => {
  const name = threadName(question);
  const mention = `@Sparky ${question}`;
  const thread = (
    <div style={{ width: THREAD_WIDTH }}>
      <Message author={asker} time={time} text={mention} />
      {reply && <Message author={SPARKY} time={time} text={reply.text} buttons={reply.buttons} hovered={reply.hovered} />}
    </div>
  );
  return (
    <Window
      server={server}
      channel="ask-sparky"
      topic={topic}
      me={asker}
      messages={
        <>
          {earlier}
          {isAsked && (
            <Message author={asker} time={time} text={mention}>
              {hasChip && <ThreadChip name={name} count={reply ? "1 Message" : "See Thread"} />}
            </Message>
          )}
        </>
      }
      composer={composer}
      thread={opening > 0 ? { name, width: THREAD_WIDTH * opening, body: thread } : undefined}
    />
  );
};

export default MentionThread;
