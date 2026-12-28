import { useCallback, useEffect, useRef } from "react";

/** How close to the bottom, in pixels, still counts as reading the newest text. */
const NEAR_PX = 80;

/** The share of the remaining gap a glide covers each frame. */
const GLIDE_SHARE = 0.16;

const gapBelow = (scroller: HTMLElement) => scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop;

// every chat app has this problem. new text comes in -> scroll down. but what if the reader
// scrolled up to read something? then scrolling down is super annoying. so we keep one flag,
// pinned = "they are at the bottom, they want to follow".
//
// the glide: every frame move 16% of what is left. far away -> big steps, close -> tiny steps. so
// it slows down by itself with no animation library.
/**
 * Keeps a scroller at its newest text while the reader is there, after every render. New text glides
 * into view; a chat that just loaded (land) starts at its end. A wheel, touch or key from the reader
 * stops a glide, and scrolling up away from the bottom unpins it until they come back down.
 */
export const useFollow = (still: boolean) => {
  const ref = useRef<HTMLDivElement>(null);
  // refs and not state, because these change many times a second and the page doesnt need to
  // render again for them.
  const pinned = useRef(true);
  const landed = useRef(false);
  const gliding = useRef(false);
  const frame = useRef(0);

  const stop = useCallback(() => {
    cancelAnimationFrame(frame.current);
    gliding.current = false;
  }, []);

  const jump = useCallback(() => {
    const scroller = ref.current;
    if (!scroller) return;
    stop();
    scroller.scrollTop = scroller.scrollHeight;
  }, [stop]);

  const glide = useCallback(() => {
    if (gliding.current) return;
    gliding.current = true;
    const step = () => {
      const scroller = ref.current;
      if (!scroller || !pinned.current) return stop();
      const gap = gapBelow(scroller);
      if (gap <= 1) return stop();
      scroller.scrollTop += Math.max(1, gap * GLIDE_SHARE);
      frame.current = requestAnimationFrame(step);
    };
    frame.current = requestAnimationFrame(step);
  }, [stop]);

  useEffect(() => {
    if (landed.current) {
      landed.current = false;
      return jump();
    }
    if (!pinned.current) return;
    if (still) jump();
    else glide();
  });

  useEffect(() => stop, [stop]);

  const onScroll = useCallback(() => {
    const scroller = ref.current;
    // our own glide also fires scroll events. if we listened to those we would think the reader
    // scrolled up, and unpin ourselves.
    if (!scroller || gliding.current) return;
    pinned.current = gapBelow(scroller) < NEAR_PX;
  }, []);

  /** Sticks to the bottom again, as after the reader sends a message. */
  const pin = useCallback(() => {
    pinned.current = true;
  }, []);

  /** Sticks to the bottom and goes there at once, for a chat that just loaded. */
  const land = useCallback(() => {
    pinned.current = true;
    landed.current = true;
  }, []);

  /** Props for the scroller element. */
  const scrollerProps = { ref, onScroll, onWheel: stop, onTouchMove: stop, onKeyDown: stop };
  return { scrollerProps, pin, land };
};
