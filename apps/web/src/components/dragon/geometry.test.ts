import { describe, expect, it } from "vitest";
import { buildGeometry } from "./geometry";
import { lengthAtY, poseAt, smoothPath } from "./track";

const layout = {
  width: 1440,
  height: 6000,
  hero: { x: 760, y: 80, width: 560, height: 720 },
  crossings: [1200, 2600, 4000],
  end: { x: 720, y: 5200 },
};

const endpoints = (d: string) => {
  const numbers = d.match(/-?\d+(\.\d+)?/g)?.map(Number) ?? [];
  return { start: { x: numbers[0], y: numbers[1] }, end: { x: numbers[numbers.length - 2], y: numbers[numbers.length - 1] } };
};

describe("dragon geometry", () => {
  it("starts off the right edge and comes to rest on the logo", () => {
    const { d } = buildGeometry(layout);
    const { start, end } = endpoints(d);
    expect(start.x).toBeGreaterThan(layout.width);
    expect(end).toEqual(layout.end);
  });

  it("keeps the head between the hero and the resting place", () => {
    const geometry = buildGeometry(layout);
    expect(geometry.startY).toBeGreaterThan(layout.hero.y);
    expect(geometry.startY).toBeLessThan(layout.hero.y + layout.hero.height);
    expect(geometry.endY).toBe(layout.end.y);
  });

  it("crosses the middle of the page at every divider", () => {
    const { d } = buildGeometry(layout);
    for (const y of layout.crossings) {
      expect(d).toContain(`720.0 ${y.toFixed(1)}`);
    }
  });

  it("runs straight down the middle below the hero instead of swinging between margins", () => {
    const { track } = buildGeometry(layout);
    const below = layout.hero.y + layout.hero.height + 200;
    for (const [index, y] of track.ys.entries()) {
      if (y > below && y < layout.end.y - 200) {
        expect(Math.abs(track.xs[index] - layout.width / 2)).toBeLessThan(40);
      }
    }
  });

  it("draws nothing for fewer than two points", () => {
    expect(smoothPath([{ x: 0, y: 0 }]).d).toBe("");
  });

  it("measures a straight run exactly and finds points along it", () => {
    const { track } = smoothPath([
      { x: 0, y: 0 },
      { x: 0, y: 100 },
    ]);
    expect(track.total).toBeCloseTo(100, 5);
    expect(poseAt(track, 25)).toMatchObject({ x: 0, y: 25, angle: 90 });
    expect(lengthAtY(track, 60)).toBeGreaterThanOrEqual(60);
    expect(lengthAtY(track, 1000)).toBe(track.total);
  });

  it("places fins along the whole body", () => {
    const geometry = buildGeometry(layout);
    expect(geometry.fins.length).toBeGreaterThan(geometry.track.total / 40);
    expect(geometry.legs.length).toBeGreaterThan(0);
  });
});
