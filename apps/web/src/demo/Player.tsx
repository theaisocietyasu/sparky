import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { DAY } from "./day/video";
import Frame from "./Frame";
import { SETUP } from "./setup/video";
import type { Video } from "./video";

/** What scripts/record-demo.mjs uses to step through the video. */
type Seekable = { seekDemo: (t: number) => void; demoLength: number };

/** The recordings demo.html can play, by the name in its video query parameter. */
const VIDEOS: Record<string, Video> = {
  ask: DAY,
  setup: SETUP,
};

/** One frame of the named video, seekable through window.seekDemo, with its length on window.demoLength. */
const Player = () => {
  const query = new URLSearchParams(window.location.search);
  const video = VIDEOS[query.get("video") ?? "ask"] ?? VIDEOS.ask;
  const [t, setT] = useState(() => Number(query.get("t") ?? video.length));
  useEffect(() => {
    const page = window as unknown as Seekable;
    page.seekDemo = (next) => flushSync(() => setT(next));
    page.demoLength = video.length;
  }, [video.length]);
  return <Frame video={video} t={t} />;
};

export default Player;
