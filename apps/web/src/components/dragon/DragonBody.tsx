import type { RefObject } from "react";
import type { Geometry, Mark } from "./geometry";

/** Width of the body the fins and legs are drawn for. */
const DRAWN_BODY_WIDTH = 44;

/** The body with its fins and legs, behind a mask whose path is drawn as far as the head has come. */
const DragonBody = ({ geometry, mask }: { geometry: Geometry; mask: RefObject<SVGPathElement | null> }) => {
  const { d, fins, legs, bodyWidth } = geometry;
  const scale = bodyWidth / DRAWN_BODY_WIDTH;
  return (
    <>
      <defs>
        <Scales />
        <Reveal geometry={geometry} mask={mask} />
      </defs>

      <g mask="url(#dragon-reveal)">
        {legs.map((leg, index) => (
          <Leg key={index} mark={leg} scale={scale} />
        ))}
        {fins.map((fin, index) => (
          <Fin key={index} mark={fin} scale={scale} />
        ))}
        <path d={d} fill="none" stroke="var(--color-ink)" strokeWidth={bodyWidth + 5} />
        <path d={d} fill="none" stroke="var(--color-shu)" strokeWidth={bodyWidth} />
        <path d={d} fill="none" stroke="url(#dragon-scales)" strokeWidth={bodyWidth - 6} />
        <path
          d={d}
          fill="none"
          stroke="var(--color-kin)"
          strokeWidth={bodyWidth * 0.26}
          strokeDasharray={`${bodyWidth * 0.3} ${bodyWidth * 0.08}`}
        />
      </g>
    </>
  );
};

const Scales = () => (
  <pattern id="dragon-scales" width="18" height="12" patternUnits="userSpaceOnUse">
    <path
      d="M0 12 a9 9 0 0 1 18 0 M-9 6 a9 9 0 0 1 18 0 M9 6 a9 9 0 0 1 18 0"
      fill="none"
      stroke="var(--color-kin)"
      strokeOpacity=".55"
      strokeWidth="1.4"
    />
  </pattern>
);

const Reveal = ({ geometry, mask }: { geometry: Geometry; mask: RefObject<SVGPathElement | null> }) => {
  const { width, height, d, track, bodyWidth } = geometry;
  return (
    <mask id="dragon-reveal" maskUnits="userSpaceOnUse" x="0" y="0" width={width} height={height}>
      <path
        ref={mask}
        d={d}
        fill="none"
        stroke="white"
        strokeWidth={bodyWidth * 3}
        pathLength={track.total}
        strokeDasharray={`${track.total} ${track.total}`}
        style={{ strokeDashoffset: track.total }}
      />
    </mask>
  );
};

const Fin = ({ mark, scale }: { mark: Mark; scale: number }) => (
  <path
    d="M -10 3 Q -7 -10 7 -17 Q 2 -6 10 3 Z"
    transform={placeAt(mark, scale, mark.side)}
    fill="var(--color-kin)"
    stroke="var(--color-shu-deep)"
    strokeWidth="1.5"
    strokeLinejoin="round"
  />
);

const Leg = ({ mark, scale }: { mark: Mark; scale: number }) => (
  <g transform={placeAt(mark, scale, -mark.side)}>
    <path
      d="M -14 -6 C -16 12 -4 22 -20 36 L -10 40 C 6 26 4 12 8 -4 Z"
      fill="var(--color-shu)"
      stroke="var(--color-ink)"
      strokeWidth="2"
      strokeLinejoin="round"
    />
    <path
      d="M -20 36 c -8 2 -10 8 -8 12 M -16 39 c -4 4 -4 10 0 13 M -11 40 c 0 5 2 9 6 11"
      fill="none"
      stroke="var(--color-kin)"
      strokeWidth="3"
      strokeLinecap="round"
    />
  </g>
);

/** The transform that puts a drawing on a mark; flip is -1 to draw it upside down. */
const placeAt = ({ x, y, angle }: Mark, scale: number, flip: number) =>
  `translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${angle.toFixed(1)}) scale(${scale} ${scale * flip})`;

export default DragonBody;
