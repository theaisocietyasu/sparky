import { type RefObject, useEffect } from "react";

/** Where the eye sits in the drawing, as shares of its box. */
const EYE = { x: 566 / 720, y: 190 / 780 };

/** How far the pupil moves from the middle of the eye, in units of the drawing. */
const REACH = 7;

/** The eye is wider than it is high, so the pupil moves less up and down. */
const REACH_DOWN = REACH * 0.6;

/** The pointer distance from which the pupil is all the way at the edge. */
const FULL_REACH_PX = 240;

/** Makes the pupil of the drawing follow the pointer while watch is set and motion is allowed. */
export const useWatchingEye = (drawing: RefObject<SVGSVGElement | null>, pupil: RefObject<SVGElement | null>, watch: boolean) => {
  useEffect(() => {
    const svg = drawing.current;
    const dot = pupil.current;
    const isStill = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    if (!watch || !svg || !dot || isStill) return;
    let frame = 0;
    const onMove = (event: PointerEvent) => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const box = svg.getBoundingClientRect();
        const dx = event.clientX - (box.left + box.width * EYE.x);
        const dy = event.clientY - (box.top + box.height * EYE.y);
        const distance = Math.hypot(dx, dy) || 1;
        // close to the eye it only looks a little to the side, far away it looks all the way.
        const pull = Math.min(1, distance / FULL_REACH_PX);
        const x = (dx / distance) * pull * REACH;
        const y = (dy / distance) * pull * REACH_DOWN;
        dot.setAttribute("transform", `translate(${x.toFixed(1)} ${y.toFixed(1)})`);
      });
    };
    window.addEventListener("pointermove", onMove);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("pointermove", onMove);
    };
  }, [drawing, pupil, watch]);
};
