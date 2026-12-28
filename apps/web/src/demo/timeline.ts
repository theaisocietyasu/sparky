// the demo videos are pages driven by a clock. every value on screen is a function of t, so t =
// 3.2 always looks exactly the same. thats why we can record them again and get the same video.

import type { ReactNode } from "react";

/** Stage size the videos are recorded at. */
export const STAGE = { w: 1600, h: 1000 };

/** A camera or pointer stop: a point of the stage, how far in, and when. */
export type Shot = { t: number; x: number; y: number; s: number };

/** Cubic ease in and out over 0 to 1. */
export const ease = (u: number) => (u < 0.5 ? 4 * u * u * u : 1 - (-2 * u + 2) ** 3 / 2);

// two stops, and we are somewhere between them. u = how far (0 to 1), ease bends it so the camera
// starts and stops softly.
/** The stop at time t, eased between the two stops around it. */
export const at = (stops: Shot[], t: number): Shot => {
  const next = stops.findIndex((s) => s.t > t);
  if (next === -1) return stops[stops.length - 1];
  if (next === 0) return stops[0];
  const a = stops[next - 1];
  const b = stops[next];
  const u = ease((t - a.t) / (b.t - a.t));
  return { t, x: a.x + (b.x - a.x) * u, y: a.y + (b.y - a.y) * u, s: a.s + (b.s - a.s) * u };
};

/** 0 before from, 1 after from + over, eased between. */
export const progress = (t: number, from: number, over: number) => ease(Math.min(1, Math.max(0, (t - from) / over)));

/** How much of text is typed at time t, typing from start to end. */
export const typed = (text: string, t: number, start: number, end: number) =>
  text.slice(0, Math.floor(text.length * Math.min(1, Math.max(0, (t - start) / (end - start)))));

/** How far a press that started at one of clicks has played at time t, 0 when none is playing. */
export const pressAt = (clicks: number[], t: number) =>
  clicks.map((c) => (t >= c && t < c + 0.5 ? (t - c) / 0.5 : 0)).find((p) => p > 0) ?? 0;

/** A keystroke badge: the keys, and when they show in scene time. */
type Keystroke = { keys: string[]; t: number };

/** One scene of a demo video. Every time in it is seconds from the scene's start. */
export type Scene = {
  /** The chapter title shown while the scene plays. */
  title: string;
  /** How long the scene runs. */
  length: number;
  /** Camera stops. */
  shots: Shot[];
  /** Pointer stops. */
  pointer: Shot[];
  /** Pointer presses. */
  clicks: number[];
  /** Keystroke badges. */
  keys: Keystroke[];
  /** The window the scene shows at scene time t. */
  view: (t: number) => ReactNode;
};
