import { poseAt, smoothPath, type Point, type Track } from "./track";

/** Rect of an element relative to the host element. */
export type Box = { x: number; y: number; width: number; height: number };

/** Inputs measured from the page: the host size, the hero box, crossings, and the resting place. */
export type Layout = {
  width: number;
  height: number;
  hero: Box;
  /** Page y of every divider the body crosses. */
  crossings: number[];
  /** Point on the logo where the body ends. */
  end: Point;
};

/** A dorsal fin or leg placed along the body: where it sits, its heading, and which side it is on. */
export type Mark = { x: number; y: number; angle: number; side: Side };

/** A side of the body: 1 is left of the heading, -1 right of it. */
type Side = 1 | -1;

/** Everything the trail needs to draw, measured from the page layout. */
export type Geometry = {
  width: number;
  height: number;
  d: string;
  track: Track;
  fins: Mark[];
  legs: Mark[];
  /** Width of the body. */
  bodyWidth: number;
  /** Scale the head is drawn at. */
  headScale: number;
  /** Page y the head sits at before any scroll. */
  startY: number;
  /** Page y the head reaches at the bottom of the page. */
  endY: number;
};

/** The dragon on a phone, where the page is narrower than NARROW_PX, and on a desktop. */
const PHONE = { bodyWidth: 22, headScale: 0.32, wiggle: 6, belowHero: 60, aboveEnd: 120 };
const DESKTOP = { bodyWidth: 44, headScale: 0.54, wiggle: 14, belowHero: 120, aboveEnd: 200 };
const NARROW_PX = 768;

/** The coil in the hero, as shares of the hero box. */
const COIL = [
  { x: 0.92, y: 0.02 },
  { x: 0.3, y: 0.18 },
  { x: 0.12, y: 0.42 },
  { x: 0.5, y: 0.56 },
  { x: 0.86, y: 0.7 },
  { x: 0.5, y: 0.9 },
];

/** How far down the hero the head sits before any scroll. */
const HEAD_START = 0.56;

/** Distance between two points of the body below the hero, about. */
const STRIDE = 320;

/** Where fins and legs start and stop along the body, and how far apart they are. */
const FINS = { from: 40, beforeEnd: 40, every: 34 };
const LEGS = { from: 520, beforeEnd: 300, every: 1300, pair: 150 };

/** Lays the body out: a coil in the hero, then straight down the middle of the page into the logo. */
export const buildGeometry = ({ width, height, hero, crossings, end }: Layout): Geometry => {
  const { bodyWidth, headScale, wiggle, belowHero, aboveEnd } = width < NARROW_PX ? PHONE : DESKTOP;
  const middle = width / 2;
  const coil: Point[] = [
    { x: width + 160, y: hero.y - 60 },
    ...COIL.map((share) => ({ x: hero.x + hero.width * share.x, y: hero.y + hero.height * share.y })),
    { x: middle, y: hero.y + hero.height + belowHero },
  ];
  const coilEnd = coil[coil.length - 1].y;
  const stops = [...crossings, end.y - aboveEnd].filter((stop) => stop > coilEnd);
  const { d, track } = smoothPath([...coil, ...descend(middle, coilEnd, stops, wiggle), { x: end.x, y: end.y }]);
  const offset = bodyWidth / 2 - 2;
  return {
    width,
    height,
    d,
    track,
    fins: placeFins(track, offset, width),
    legs: placeLegs(track, offset, width),
    bodyWidth,
    headScale,
    startY: hero.y + hero.height * HEAD_START,
    endY: end.y,
  };
};

// straight down is boring, so between two stops every point sits a little left or right. but on a
// stop itself it is exactly in the middle, thats where the divider is.
/** The points from a height down through every stop, swaying around the middle in between. */
const descend = (middle: number, from: number, stops: number[], wiggle: number) => {
  const points: Point[] = [];
  let cursor = from;
  stops.forEach((stop, stopIndex) => {
    const steps = Math.max(1, Math.round((stop - cursor) / STRIDE));
    const span = (stop - cursor) / steps;
    for (let step = 1; step <= steps; step++) {
      const sway = (stopIndex + step) % 2 === 0 ? wiggle : -wiggle;
      points.push({ x: middle + (step === steps ? 0 : sway), y: cursor + span * step });
    }
    cursor = stop;
  });
  return points;
};

/** Fins along the back, spaced by length. */
const placeFins = (track: Track, offset: number, width: number) => {
  const fins: Mark[] = [];
  for (let length = FINS.from; length < track.total - FINS.beforeEnd; length += FINS.every) {
    fins.push(markAt(track, length, "back", offset, width));
  }
  return fins;
};

/** Pairs of legs along the belly, spaced by length. */
const placeLegs = (track: Track, offset: number, width: number) => {
  const legs: Mark[] = [];
  for (let length = LEGS.from; length < track.total - LEGS.beforeEnd; length += LEGS.every) {
    legs.push(markAt(track, length, "belly", offset, width));
    legs.push(markAt(track, length + LEGS.pair, "belly", offset, width));
  }
  return legs;
};

/** The place on the edge of the body at a length along it. */
const markAt = (track: Track, length: number, on: "back" | "belly", offset: number, width: number): Mark => {
  const { x, y, angle } = poseAt(track, length);
  const back = backSide(x, angle, width);
  const side = on === "back" ? back : opposite(back);
  const radians = toRadians(angle);
  return { x: x + Math.sin(radians) * offset * side, y: y - Math.cos(radians) * offset * side, angle, side };
};

// fins go on the back and legs on the belly, but the body turns around, so left and right keep
// flipping. running sideways -> back is up. running down -> back is the side closer to the edge
// of the page.
/** Which side of the body is its back at a heading: up when running across, outward when running down. */
const backSide = (x: number, angle: number, width: number): Side => {
  const radians = toRadians(angle);
  const normal = { x: Math.sin(radians), y: -Math.cos(radians) };
  const isRunningAcross = Math.abs(Math.cos(radians)) > 0.35;
  if (isRunningAcross) return normal.y < 0 ? 1 : -1;
  const outward = x < width / 2 ? -1 : 1;
  return Math.sign(normal.x) === outward ? 1 : -1;
};

const opposite = (side: Side): Side => (side === 1 ? -1 : 1);

const toRadians = (degrees: number) => (degrees * Math.PI) / 180;
