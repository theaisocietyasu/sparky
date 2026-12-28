import { useCallback, useEffect, useRef } from "react";

/** How close to the bottom, in pixels, still counts as reading the newest text. */
const NEAR = 80;

// every chat app has this problem. new text comes in -> scroll down. but what if the reader
// scrolled up to read something? then scrolling down is super annoying. so we keep one flag,
// pinned = "they are at the bottom, they want to follow".
//
// the glide: every frame move 16% of what is left. far away -> big steps, close -> tiny steps. so
// it slows down by itself with no animation library.
/**
 * Keeps a scroller at its newest text while the reader is there. follow glides down a share of the gap
 * each frame instead of jumping; jump goes straight there. A wheel, touch or key from the reader stops
 * a glide, and scrolling up away from the bottom unpins it until they come back down.
 */
export const useFollow = (still: boolean) => {
  const ref = useRef<HTMLDivElement>(null);
  // refs and not state, because these change many times a second and the page doesnt need to
  // render again for them.
  const pinned = useRef(true);
  const gliding = useRef(false);
  const frame = useRef(0);

  const stop = useCallback(() => {
    cancelAnimationFrame(frame.current);
    gliding.current = false;
  }, []);

  const jump = useCallback(() => {
    const el = ref.current;
    if (!el) return;
    stop();
    el.scrollTop = el.scrollHeight;
  }, [stop]);

  const follow = useCallback(() => {
    if (!pinned.current) return;
    if (still) return jump();
    if (gliding.current) return;
    gliding.current = true;
    const step = () => {
      const el = ref.current;
      if (!el || !pinned.current) return stop();
      const gap = el.scrollHeight - el.clientHeight - el.scrollTop;
      if (gap <= 1) return stop();
      el.scrollTop += Math.max(1, gap * 0.16);
      frame.current = requestAnimationFrame(step);
    };
    frame.current = requestAnimationFrame(step);
  }, [still, jump, stop]);

  const onScroll = useCallback(() => {
    const el = ref.current;
    // our own glide also fires scroll events. if we listened to those we would think the reader
    // scrolled up, and unpin ourselves.
    if (!el || gliding.current) return;
    pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < NEAR;
  }, []);

  /** Sticks to the bottom again, as after the reader sends a message. */
  const pin = useCallback(() => {
    pinned.current = true;
  }, []);

  useEffect(() => stop, [stop]);

  /** Props for the scroller element. */
  const bind = { ref, onScroll, onWheel: stop, onTouchMove: stop, onKeyDown: stop };
  return { bind, pin, follow, jump };
};
