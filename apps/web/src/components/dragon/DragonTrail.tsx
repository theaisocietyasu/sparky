import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import DragonBody from "./DragonBody";
import DragonHead from "./DragonHead";
import type { Geometry } from "./geometry";
import { measure } from "./measure";
import { lengthAtY, poseAt } from "./track";

/** Length over which the head fades into the logo at the end, in body widths. */
const FADE = 3;

/** How far down the window the head stays while the page scrolls. */
const HEAD_IN_WINDOW = 0.55;

/** The page is drawn with the dragon at rest here: narrow screens and reduced motion. */
const AT_REST = "(max-width: 767px), (prefers-reduced-motion: reduce)";

// the whole body is drawn once, and a mask hides it. scrolling only moves one number (dash
// offset) on the mask path, so the body looks like it is being drawn. we never draw it again.
/**
 * The dragon that winds down the page. Its head follows the scroll position along the body,
 * revealing the body behind it, and fades into the logo at the end.
 */
const DragonTrail = () => {
  const host = useRef<HTMLDivElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  const mask = useRef<SVGPathElement>(null);
  const head = useRef<SVGGElement>(null);
  const geometry = useGeometry(host);

  // runs on scroll, so it writes straight to the svg and skips react. rendering react 60 times a
  // second just to move a head would be a waste.
  const moveHead = useCallback(() => {
    if (!geometry || !svg.current || !mask.current || !head.current) return;
    const { track, startY, endY, bodyWidth } = geometry;
    const headY = window.innerHeight * HEAD_IN_WINDOW - svg.current.getBoundingClientRect().top;
    const y = isAtRest() ? endY : Math.min(Math.max(headY, startY), endY);
    const length = lengthAtY(track, y);
    const left = track.total - length;
    mask.current.style.strokeDashoffset = `${left}`;
    head.current.setAttribute("transform", headTransform(geometry, length));
    head.current.style.opacity = `${Math.min(1, left / (bodyWidth * FADE))}`;
  }, [geometry]);
  useOnScroll(moveHead);

  return (
    <div ref={host} aria-hidden className="pointer-events-none absolute inset-0 z-0 overflow-hidden">
      {geometry && (
        <svg ref={svg} width={geometry.width} height={geometry.height} className="absolute left-0 top-0">
          <DragonBody geometry={geometry} mask={mask} />
          <g ref={head}>
            <DragonHead />
          </g>
        </svg>
      )}
    </div>
  );
};

/** The body laid out for the page, and again whenever the page changes size. */
const useGeometry = (host: RefObject<HTMLElement | null>) => {
  const [geometry, setGeometry] = useState<Geometry | null>(null);
  useLayoutEffect(() => {
    const node = host.current;
    if (!node || typeof ResizeObserver === "undefined") return;
    let frame = 0;
    const relayout = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => setGeometry(measure(node)));
    };
    const observer = new ResizeObserver(relayout);
    observer.observe(node);
    window.addEventListener("resize", relayout);
    relayout();
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", relayout);
      cancelAnimationFrame(frame);
    };
  }, [host]);
  return geometry;
};

/** Runs move once now, and once per frame while the page scrolls; at rest only the first time. */
const useOnScroll = (move: () => void) => {
  useEffect(() => {
    let frame = 0;
    const onScroll = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(move);
    };
    onScroll();
    if (!isAtRest()) window.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll);
      cancelAnimationFrame(frame);
    };
  }, [move]);
};

/** The transform that puts the head on the body at a length, never upside down. */
const headTransform = ({ track, headScale }: Geometry, length: number) => {
  const { x, y, angle } = poseAt(track, length);
  const isUpsideDown = Math.cos((angle * Math.PI) / 180) < 0;
  const flip = isUpsideDown ? -1 : 1;
  return `translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${angle.toFixed(1)}) scale(${headScale} ${headScale * flip})`;
};

const isAtRest = () => typeof window.matchMedia === "function" && window.matchMedia(AT_REST).matches;

export default DragonTrail;
