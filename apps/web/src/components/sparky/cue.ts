import { useEffect, useState } from "react";
import type { Mood } from "./Sparky";

/** The window event a cue sends. */
const EVENT = "sparky:cue";

/** How long a hop takes. */
const HOP_MS = 900;

// any part of the page can say "something good happened" and every sparky on screen hops. a
// window event is enough, no need to pass a callback through ten components.
/** Tells every listening Sparky that something good just happened, so it hops once. */
export const cue = () => window.dispatchEvent(new Event(EVENT));

/** A mood that turns to done for a moment on each cue, then back to rest. */
export const useCue = (rest: Mood = "idle"): Mood => {
  const [mood, setMood] = useState<Mood>(rest);
  useEffect(() => {
    let timer = 0;
    const hop = () => {
      window.clearTimeout(timer);
      setMood("done");
      timer = window.setTimeout(() => setMood(rest), HOP_MS);
    };
    window.addEventListener(EVENT, hop);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener(EVENT, hop);
    };
  }, [rest]);
  return mood;
};

/** A mood that is done for a moment when isPleased turns true, then rest. */
export const useHopWhen = (isPleased: boolean, rest: Mood = "idle"): Mood => {
  const [isOver, setIsOver] = useState(false);
  useEffect(() => {
    if (!isPleased) return;
    const timer = window.setTimeout(() => setIsOver(true), HOP_MS);
    return () => window.clearTimeout(timer);
  }, [isPleased]);
  return isPleased && !isOver ? "done" : rest;
};
