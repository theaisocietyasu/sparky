import { useInView } from "motion/react";
import { useEffect, useRef } from "react";
import { useStill } from "@/app/motion";

/** A recorded demo from public/demo: plays muted while on screen, shows controls under reduced motion. */
const DemoVideo = ({ name, label }: { name: string; label: string }) => {
  const video = useRef<HTMLVideoElement>(null);
  const isSeen = useInView(video, { margin: "100px 0px" });
  const still = useStill();

  useEffect(() => {
    const player = video.current;
    if (!player || still) return;
    if (!isSeen) {
      player.pause?.();
      return;
    }
    // a browser can refuse to play, then the poster just stays. nothing to do about it.
    Promise.resolve()
      .then(() => player.play())
      .catch(() => undefined);
  }, [isSeen, still]);

  return (
    <div className="overflow-hidden rounded-2xl bg-shu shadow-[0_40px_80px_-40px_rgba(20,18,16,0.6)] ring-1 ring-ink/10">
      <video
        ref={video}
        src={`/demo/${name}.mp4`}
        poster={`/demo/${name}.webp`}
        width={1600}
        height={1000}
        muted
        loop
        playsInline
        preload="metadata"
        controls={still}
        aria-label={label}
        className="block h-auto w-full"
      />
    </div>
  );
};

export default DemoVideo;
