import { WHOLE_STAGE, type Scene, type Stop } from "../timeline";
import DirectMessage, { type Past } from "./DirectMessage";
import { beatsOf, type Beats, type Turn } from "./turn";

type Props = {
  title: string;
  turn: Turn;
  time: string;
  past: Past[];
  /** Where the camera looks while Sparky answers. */
  focus: Omit<Stop, "t">;
};

/** The camera on the message box. */
const ON_COMPOSER = { x: 900, y: 790, zoom: 1.45 };

/** The pointer away from everything, and on the approve button. */
const POINTER_AWAY = { x: 1420, y: 860, zoom: 1 };
const POINTER_ON_APPROVE = { x: 510, y: 825, zoom: 1 };

/** A direct message with Sparky: earlier turns, then the turn the scene plays. */
export const directMessageScene = ({ title, turn, time, past, focus }: Props): Scene => {
  const beats = beatsOf(turn);
  return {
    title,
    length: beats.end,
    shots: [
      { t: 0, ...WHOLE_STAGE },
      { t: beats.typing - 0.2, ...ON_COMPOSER },
      { t: beats.sent, ...ON_COMPOSER },
      { t: beats.posted + 0.6, ...focus },
      { t: beats.end - 1.0, ...focus },
      { t: beats.end, ...WHOLE_STAGE },
    ],
    pointer: pointerStops(beats),
    clicks: beats.pressed === undefined ? [] : [beats.pressed],
    keys: [],
    view: (t) => <DirectMessage turn={turn} time={time} past={past} beats={beats} t={t} />,
  };
};

const pointerStops = ({ pressed }: Beats): Stop[] => {
  const start = { t: 0, ...POINTER_AWAY };
  if (pressed === undefined) return [start];
  return [start, { t: pressed - 0.8, ...POINTER_AWAY }, { t: pressed - 0.1, ...POINTER_ON_APPROVE }];
};
