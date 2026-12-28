/** A point in page coordinates. */
export type Point = { x: number; y: number };

/** The body flattened into points with their running length, for lookups without the SVG API. */
export type Track = { lengths: Float64Array; xs: Float64Array; ys: Float64Array; total: number };

/** One piece of a cubic Bezier curve: where it starts and ends, and the two points that pull it. */
type Segment = { start: Point; pullStart: Point; pullEnd: Point; end: Point };

/** Steps each Bezier segment is flattened into. */
const STEPS = 24;

// we have a few points and want one smooth body through all of them.
//
// catmull-rom = a curve that goes exactly through your points. nice for us, we say where the
// dragon should pass. but svg only speaks bezier, so convert: the control points are the
// direction between the neighbours, divided by 6.
//
// at the same time we chop the curve into small straight pieces and remember how long it is up to
// each one. so later "where is the head after 3000px of body" is a lookup.
/** Converts a Catmull-Rom spline through the points into a cubic Bezier path and its flattened track. */
export const smoothPath = (points: Point[]): { d: string; track: Track } => {
  if (points.length < 2) return { d: "", track: emptyTrack(0) };
  const segments = toSegments(points);
  return { d: toPathData(points[0], segments), track: flatten(points[0], segments) };
};

/** First length along the track at which it reaches the given height. */
export const lengthAtY = ({ lengths, ys, total }: Track, y: number): number => {
  const index = ys.findIndex((height) => height >= y);
  return index === -1 ? total : lengths[index];
};

// binary search. lengths only go up, so look at the middle, throw away half, repeat. a few steps
// instead of walking the whole body on every scroll.
/** Position and heading in degrees at a length along the track. */
export const poseAt = ({ lengths, xs, ys, total }: Track, length: number) => {
  const wanted = Math.min(Math.max(length, 0), total);
  let before = 0;
  let after = lengths.length - 1;
  while (after - before > 1) {
    const middle = Math.floor((before + after) / 2);
    if (lengths[middle] <= wanted) before = middle;
    else after = middle;
  }
  const span = lengths[after] - lengths[before] || 1;
  const share = (wanted - lengths[before]) / span;
  const dx = xs[after] - xs[before];
  const dy = ys[after] - ys[before];
  return { x: xs[before] + dx * share, y: ys[before] + dy * share, angle: (Math.atan2(dy, dx) * 180) / Math.PI };
};

/** One Bezier segment for each pair of neighbours. */
const toSegments = (points: Point[]): Segment[] =>
  points.slice(0, -1).map((start, index) => {
    const end = points[index + 1];
    // the first and last point have only one neighbour, so they stand in for the missing one.
    const before = points[index - 1] ?? start;
    const after = points[index + 2] ?? end;
    return {
      start: rounded(start),
      pullStart: rounded({ x: start.x + (end.x - before.x) / 6, y: start.y + (end.y - before.y) / 6 }),
      pullEnd: rounded({ x: end.x - (after.x - start.x) / 6, y: end.y - (after.y - start.y) / 6 }),
      end: rounded(end),
    };
  });

/** The d attribute of an SVG path along the segments. */
const toPathData = (first: Point, segments: Segment[]) => {
  const curves = segments.map(({ pullStart, pullEnd, end }) => `C ${toText(pullStart)}, ${toText(pullEnd)}, ${toText(end)}`);
  return [`M ${toText(first)}`, ...curves].join(" ");
};

const flatten = (first: Point, segments: Segment[]): Track => {
  const track = emptyTrack(segments.length * STEPS + 1);
  const { lengths, xs, ys } = track;
  xs[0] = first.x;
  ys[0] = first.y;
  let index = 1;
  for (const segment of segments) {
    for (let step = 1; step <= STEPS; step++) {
      const { x, y } = pointOn(segment, step / STEPS);
      xs[index] = x;
      ys[index] = y;
      lengths[index] = lengths[index - 1] + Math.hypot(x - xs[index - 1], y - ys[index - 1]);
      index++;
    }
  }
  return { ...track, total: lengths[lengths.length - 1] };
};

// the bezier formula. every one of the four points pulls, and how strong depends on how far along
// we are: at 0 only the start counts, at 1 only the end.
/** The point of a segment at a share of the way along it, 0 to 1. */
const pointOn = ({ start, pullStart, pullEnd, end }: Segment, share: number): Point => {
  const left = 1 - share;
  const mix = (axis: "x" | "y") =>
    left * left * left * start[axis] +
    3 * left * left * share * pullStart[axis] +
    3 * left * share * share * pullEnd[axis] +
    share * share * share * end[axis];
  return { x: mix("x"), y: mix("y") };
};

const emptyTrack = (size: number): Track => ({
  lengths: new Float64Array(size),
  xs: new Float64Array(size),
  ys: new Float64Array(size),
  total: 0,
});

/** The point as the path writes it, so the track and the drawn body never disagree. */
const rounded = ({ x, y }: Point): Point => ({ x: Number(x.toFixed(1)), y: Number(y.toFixed(1)) });

const toText = ({ x, y }: Point) => `${x.toFixed(1)} ${y.toFixed(1)}`;
