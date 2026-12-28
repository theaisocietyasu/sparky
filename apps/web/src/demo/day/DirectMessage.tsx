import Message from "@/components/discord/Message";
import { SPARKY, type LinkButton } from "@/components/discord/people";
import Window from "@/components/discord/Window";
import { ME } from "./me";
import { approvedTurn, finishedTurn, runningAt, type Beats, type Turn } from "./turn";
import TypingComposer from "./TypingComposer";

/** A turn already finished earlier in the day, as the conversation above shows it. */
export type Past = { turn: Turn; time: string };

/** How long the approve button is pressed before the card changes. */
const APPROVE_SECS = 0.6;

/** The buttons under a held action. */
const APPROVE_BUTTONS: LinkButton[] = [
  { label: "Yes, do it", style: "danger" },
  { label: "No", style: "secondary" },
];

/** The direct message with Sparky at scene time t. */
const DirectMessage = ({ turn, time, past, beats, t }: { turn: Turn; time: string; past: Past[]; beats: Beats; t: number }) => (
  <Window
    dm={SPARKY}
    channel="Sparky"
    topic="Your Canvas and Google Calendar, read only here"
    me={ME}
    messages={
      <>
        {past.map((earlier) => (
          <PastTurn key={earlier.turn.question} {...earlier} />
        ))}
        {t >= beats.sent && <Message author={ME} time={time} text={turn.question} />}
        <Reply turn={turn} time={time} beats={beats} t={t} />
      </>
    }
    composer={<TypingComposer placeholder="Message @Sparky" text={turn.question} t={t} beats={beats} />}
  />
);

const PastTurn = ({ turn, time }: Past) => (
  <div>
    <Message author={ME} time={time} text={turn.question} />
    <Message author={SPARKY} time={time} text={turn.held ? approvedTurn(turn, turn.held) : finishedTurn(turn)} />
  </div>
);

/** Sparky's card at time t: it runs, waits on the student when an action is held, then shows the result. */
const Reply = ({ turn, time, beats, t }: { turn: Turn; time: string; beats: Beats; t: number }) => {
  const { held } = turn;
  const { posted, finished, pressed } = beats;
  if (held && pressed !== undefined) {
    if (t >= pressed + APPROVE_SECS) return <Message author={SPARKY} time={time} text={approvedTurn(turn, held)} />;
    const isHovered = t >= pressed - 0.4;
    if (t >= finished) {
      return <Message author={SPARKY} time={time} text={finishedTurn(turn)} buttons={APPROVE_BUTTONS} hovered={isHovered ? 0 : undefined} />;
    }
  }
  const card = runningAt(turn, t - posted);
  return card && <Message author={SPARKY} time={time} text={card} />;
};

export default DirectMessage;
