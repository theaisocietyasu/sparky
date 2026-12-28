// the demo videos are pages driven by a clock. every value on screen is a function of t, the time in
// seconds, so t = 3.2 always looks exactly the same. thats why we can record them again and get the
// same video.

import type { ReactNode } from "react";

/** A camera or pointer stop: when, a point of the stage, and how far in the camera is. */
export type Stop = { t: number; x: number; y: number; zoom: number };

/** A keystroke badge: the keys, and when they show in scene time. */
export type Keystroke = { keys: string[]; t: number };

/** One scene of a demo video. Every time in it is seconds from the scene's start. */
export type Scene = {
  /** The chapter title shown while the scene plays. */
  title: string;
  /** How long the scene runs. */
  length: number;
  /** Camera stops. */
  shots: Stop[];
  /** Pointer stops. */
  pointer: Stop[];
  /** Pointer presses. */
  clicks: number[];
  /** Keystroke badges. */
  keys: Keystroke[];
  /** The window the scene shows at scene time t. */
  view: (t: number) => ReactNode;
};

/** Stage size the videos are recorded at. */
export const STAGE = { width: 1600, height: 1000 };

/** The camera showing the whole stage. */
export const WHOLE_STAGE = { x: 800, y: 500, zoom: 1 };

/** How long a pointer press plays. */
const PRESS_SECS = 0.5;

// two stops, and we are somewhere between them. share = how far (0 to 1), ease bends it so the
// camera starts and stops softly.
/** The stop at time t, eased between the two stops around it. */
export const stopAt = (stops: Stop[], t: number): Stop => {
  const next = stops.findIndex((stop) => stop.t > t);
  if (next === -1) return stops[stops.length - 1];
  if (next === 0) return stops[0];
  const from = stops[next - 1];
  const to = stops[next];
  const share = ease((t - from.t) / (to.t - from.t));
  return {
    t,
    x: from.x + (to.x - from.x) * share,
    y: from.y + (to.y - from.y) * share,
    zoom: from.zoom + (to.zoom - from.zoom) * share,
  };
};

/** 0 before from, 1 after from + over, eased between. */
export const progress = (t: number, from: number, over: number) => ease(clampShare((t - from) / over));

/** How much of text is typed at time t, typing from start to end. */
export const typed = (text: string, t: number, start: number, end: number) =>
  text.slice(0, Math.floor(text.length * clampShare((t - start) / (end - start))));

/** How far a press that started at one of clicks has played at time t, 0 when none is playing. */
export const pressAt = (clicks: number[], t: number) => {
  const click = clicks.find((start) => t > start && t < start + PRESS_SECS);
  return click === undefined ? 0 : (t - click) / PRESS_SECS;
};

/** Cubic ease in and out over 0 to 1. */
const ease = (share: number) => (share < 0.5 ? 4 * share * share * share : 1 - (-2 * share + 2) ** 3 / 2);

const clampShare = (share: number) => Math.min(1, Math.max(0, share));
