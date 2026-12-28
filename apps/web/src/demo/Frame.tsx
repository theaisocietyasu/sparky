import { Chapter, Keys, Pointer, Stage } from "./Stage";
import { pressAt, progress, stopAt, type Keystroke } from "./timeline";
import type { Placed, Video } from "./video";

/** Where every window sits on the stage. */
const FRAME = { left: 80, top: 70, width: 1440, height: 860 };

/** How long one scene fades into the next. */
const FADE_SECS = 0.3;

/** How long a keystroke badge shows, with its fades. */
const KEY_SECS = 0.9;
const KEY_FADE_IN_SECS = 0.12;
const KEY_FADE_OUT_SECS = 0.2;

/** One frame of a video at time t: each scene fades into the next under a chapter label. */
const Frame = ({ video, t }: { video: Video; t: number }) => {
  const { scenes, shots, pointer, clicks, keys } = video;
  const number = Math.max(1, scenes.filter(({ start }) => t >= start).length);
  const current = scenes[number - 1];
  const cursor = stopAt(pointer, t);
  return (
    <Stage
      shot={stopAt(shots, t)}
      overlay={
        <>
          <Chapter number={number} of={scenes.length} title={current.scene.title} opacity={visibility(current, t)} />
          <KeyBadge keys={keys} t={t} />
        </>
      }
    >
      {scenes.map((placed) => (
        <SceneWindow key={placed.scene.title} placed={placed} t={t} />
      ))}
      <Pointer x={cursor.x} y={cursor.y} pressed={pressAt(clicks, t)} />
    </Stage>
  );
};

const SceneWindow = ({ placed, t }: { placed: Placed; t: number }) => {
  const opacity = visibility(placed, t);
  if (opacity <= 0) return null;
  return (
    <div className="absolute" style={{ ...FRAME, opacity, transform: `scale(${0.97 + 0.03 * opacity})` }}>
      {placed.scene.view(t - placed.start)}
    </div>
  );
};

const KeyBadge = ({ keys, t }: { keys: Keystroke[]; t: number }) => {
  const key = keys.filter((stroke) => t >= stroke.t && t < stroke.t + KEY_SECS).pop();
  if (!key) return null;
  const fadeIn = progress(t, key.t, KEY_FADE_IN_SECS);
  const fadeOut = progress(t, key.t + KEY_SECS - KEY_FADE_OUT_SECS, KEY_FADE_OUT_SECS);
  return <Keys keys={key.keys} opacity={Math.min(fadeIn, 1 - fadeOut)} />;
};

/** How visible a scene is at time t, 0 to 1. Only the first one is there from the start. */
const visibility = ({ start, end }: Placed, t: number) => {
  const fadeIn = start === 0 ? 1 : progress(t, start - FADE_SECS / 2, FADE_SECS);
  const fadeOut = progress(t, end - FADE_SECS / 2, FADE_SECS);
  return Math.min(fadeIn, 1 - fadeOut);
};

export default Frame;
