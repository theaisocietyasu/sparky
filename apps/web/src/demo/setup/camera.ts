import type { Stop } from "../timeline";

/** Where the first line of code sits on the stage, and the height of a line and width of a character. */
const CODE = { x: 420, y: 178, lineHeight: 25, charWidth: 9.6 };

/** The camera on a column of a line of the editor. */
export const onCode = (line: number, column: number, zoom: number): Omit<Stop, "t"> => ({
  x: CODE.x + column * CODE.charWidth,
  y: CODE.y + line * CODE.lineHeight,
  zoom,
});

/** Where the pointer rests while the developer types. */
export const POINTER_AT_REST: Stop = { t: 0, x: 1180, y: 700, zoom: 1 };
