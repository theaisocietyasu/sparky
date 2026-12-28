import type { Keystroke, Scene, Stop } from "./timeline";

/** A scene with the time it starts and ends in the video. */
export type Placed = { scene: Scene; start: number; end: number };

/** A video: its scenes one after another, and everything that moves over them in video time. */
export type Video = {
  scenes: Placed[];
  shots: Stop[];
  pointer: Stop[];
  clicks: number[];
  keys: Keystroke[];
  length: number;
};

// every scene counts its own time from 0. here we put them behind each other, so scene time +
// start = time in the video. do it once for camera, pointer, clicks and keys, and after that nobody
// has to think about scenes anymore.
/** The video of scenes played one after another. */
export const toVideo = (scenes: Scene[]): Video => {
  const { placed, length } = place(scenes);
  return {
    scenes: placed,
    shots: placed.flatMap(({ scene, start }) => later(scene.shots, start)),
    pointer: placed.flatMap(({ scene, start }) => later(scene.pointer, start)),
    clicks: placed.flatMap(({ scene, start }) => scene.clicks.map((click) => click + start)),
    keys: placed.flatMap(({ scene, start }) => later(scene.keys, start)),
    length,
  };
};

/** Every scene behind the one before it, and the length of the whole video. */
const place = (scenes: Scene[]): { placed: Placed[]; length: number } => {
  const placed: Placed[] = [];
  let start = 0;
  for (const scene of scenes) {
    const end = start + scene.length;
    placed.push({ scene, start, end });
    start = end;
  }
  const length = Math.round(start);
  // the last scene never fades out, the video just ends on it.
  placed[placed.length - 1].end = length + 1;
  return { placed, length };
};

/** The same moments, counted from the start of the video. */
const later = <Moment extends { t: number }>(moments: Moment[], start: number) =>
  moments.map((moment) => ({ ...moment, t: moment.t + start }));
