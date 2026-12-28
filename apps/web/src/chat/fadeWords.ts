// markdown goes text -> tree -> html. we step in at the tree, where we can still see single
// words, and wrap each new word in a span that fades in.

import type { Element, ElementContent, Root, RootContent, Text } from "hast";

/** Tags whose text stays as it is: code keeps its spacing and copies cleanly. */
const KEEP = new Set(["code", "pre"]);

/** A rehype plugin: every word from character from of the markdown on fades in as it appears. */
export const fadeWords = (from: number) => () => (tree: Root) => fadeChildren(tree, from);

const fadeChildren = (parent: Root | Element, from: number) => {
  const children: (RootContent | ElementContent)[] = [];
  for (const child of parent.children) {
    if (child.type === "text") {
      children.push(...wrapWords(child, from));
      continue;
    }
    if (child.type === "element" && !KEEP.has(child.tagName)) fadeChildren(child, from);
    children.push(child);
  }
  parent.children = children as typeof parent.children;
};

/** The pieces of a text, with every word that starts at or after from in a span that fades in when it mounts. */
const wrapWords = (node: Text, from: number): ElementContent[] => {
  const start = node.position?.start.offset;
  if (start === undefined) return [node];
  const pieces: ElementContent[] = [];
  let offset = start;
  for (const part of node.value.split(/(\s+)/)) {
    if (!part) continue;
    // only words after "from" are new. the old ones are already on screen, and fading them in
    // again would make the whole answer flicker.
    const isNewWord = offset >= from && /\S/.test(part);
    const text: Text = { type: "text", value: part };
    pieces.push(isNewWord ? { type: "element", tagName: "span", properties: { className: ["word-in"] }, children: [text] } : text);
    offset += part.length;
  }
  return pieces;
};
