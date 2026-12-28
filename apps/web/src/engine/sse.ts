/** One named server-sent event frame. */
export type Frame = { name: string; data: string };

const FRAME_END = "\n\n";

// the network doesnt care about our frames. one read can hold half a frame, or three and a half.
// so keep a buffer, take out the complete ones, leave the tail for the next read.
/** Reads a stream frame by frame until it closes. */
export async function* readFrames(stream: ReadableStream<Uint8Array<ArrayBuffer>>): AsyncGenerator<Frame> {
  const reader = stream.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = "";
  for (;;) {
    const { value, done } = await reader.read();
    buffer += value ?? "";
    // the stream closed. so whatever is left is the last frame, also without its empty line.
    if (done) buffer += FRAME_END;
    const { frames, rest } = drainFrames(buffer);
    buffer = rest;
    yield* frames;
    if (done) return;
  }
}

// an sse frame is just text lines, and an empty line means "this frame is over":
//
// event: progress
// data: {"text":"searching"}
// (empty line)
//
// so cut at every empty line. whatever is after the last one is not finished yet, give it back as
// rest.
/** Splits every complete frame off buffer and returns them with the partial tail left over. */
export const drainFrames = (buffer: string): { frames: Frame[]; rest: string } => {
  const blocks = buffer.replace(/\r\n/g, "\n").split(FRAME_END);
  const rest = blocks.pop() ?? "";
  const frames: Frame[] = [];
  for (const block of blocks) {
    const frame = parseFrame(block);
    if (frame) frames.push(frame);
  }
  return { frames, rest };
};

/** The frame a block of lines holds, or null for one with no data, like a keepalive. */
const parseFrame = (block: string): Frame | null => {
  let name = "";
  const data: string[] = [];
  for (const line of block.split("\n")) {
    if (line.startsWith("event:")) name = line.slice("event:".length).trim();
    if (line.startsWith("data:")) data.push(line.slice("data:".length).trimStart());
  }
  return data.length > 0 ? { name, data: data.join("\n") } : null;
};
