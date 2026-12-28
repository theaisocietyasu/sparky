import { buildGeometry, type Box, type Geometry } from "./geometry";

// the page says where the dragon should go with data-dragon="hero", "cross" and "end". so when a
// section moves, the dragon moves with it and nobody has to touch numbers here.

/** Where the head sits in the logo, as fractions of its box. */
const LOGO_HEAD = { x: 0.78, y: 0.32 };

/** Measures the anchors the page marks with data-dragon and lays out the body, or null when one is missing. */
export const measure = (host: HTMLElement): Geometry | null => {
  const page = host.parentElement;
  const hero = page?.querySelector("[data-dragon=hero]");
  const end = page?.querySelector("[data-dragon=end]");
  const hostRect = host.getBoundingClientRect();
  if (!page || !hero || !end || hostRect.width === 0) return null;
  const crossings = Array.from(page.querySelectorAll("[data-dragon=cross]"), (element) => {
    const box = boxOf(element, hostRect);
    return box.y + box.height / 2;
  });
  const logo = boxOf(end, hostRect);
  return buildGeometry({
    width: hostRect.width,
    height: hostRect.height,
    hero: boxOf(hero, hostRect),
    crossings,
    end: { x: logo.x + logo.width * LOGO_HEAD.x, y: logo.y + logo.height * LOGO_HEAD.y },
  });
};

/** Rect of an element relative to the host. */
const boxOf = (element: Element, host: DOMRect): Box => {
  const rect = element.getBoundingClientRect();
  return { x: rect.left - host.left, y: rect.top - host.top, width: rect.width, height: rect.height };
};
