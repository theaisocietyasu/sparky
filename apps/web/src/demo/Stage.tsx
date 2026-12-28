import type { ReactNode } from "react";
import { STAGE, type Stop } from "./timeline";

/** The backdrop and the camera: children sit on the stage and the camera centres shot. */
export const Stage = ({ shot, children, overlay }: { shot: Stop; children: ReactNode; overlay?: ReactNode }) => {
  const left = STAGE.width / 2 - shot.x * shot.zoom;
  const top = STAGE.height / 2 - shot.y * shot.zoom;
  return (
    <div
      className="relative overflow-hidden"
      style={{
        width: STAGE.width,
        height: STAGE.height,
        background: "radial-gradient(120% 90% at 20% 0%, #9b2a48 0%, #781c35 35%, #3a0d1a 100%)",
      }}
    >
      <div
        className="absolute left-0 top-0 origin-top-left"
        style={{ width: STAGE.width, height: STAGE.height, transform: `translate(${left}px, ${top}px) scale(${shot.zoom})` }}
      >
        {children}
      </div>
      {overlay}
    </div>
  );
};

/** The pointer Screen Studio style recordings show, scaled with the camera. */
export const Pointer = ({ x, y, pressed }: { x: number; y: number; pressed: number }) => {
  const isDown = pressed > 0 && pressed < 0.5;
  return (
    <div className="pointer-events-none absolute left-0 top-0" style={{ transform: `translate(${x}px, ${y}px)` }}>
      {pressed > 0 && (
        <span
          className="absolute -left-5 -top-5 h-10 w-10 rounded-full border-2 border-white/80"
          style={{ opacity: 1 - pressed, transform: `scale(${0.5 + pressed})` }}
        />
      )}
      <svg viewBox="0 0 24 24" width="30" height="30" style={{ transform: `scale(${isDown ? 0.85 : 1})` }}>
        <path d="M5 2.5v17.2l4.6-4.4 2.9 6.6 3-1.3-2.9-6.5h6.4L5 2.5Z" fill="#0b0b0c" stroke="white" strokeWidth="1.6" strokeLinejoin="round" />
      </svg>
    </div>
  );
};

/** A keystroke shown at the bottom of the frame, faded by opacity. */
export const Keys = ({ keys, opacity }: { keys: string[]; opacity: number }) => {
  if (opacity <= 0) return null;
  return (
    <div className="absolute inset-x-0 bottom-10 flex justify-center gap-2" style={{ opacity }}>
      {keys.map((key) => (
        <span
          key={key}
          className="flex h-14 min-w-14 items-center justify-center rounded-xl bg-black/70 px-4 font-sans text-2xl font-semibold text-white shadow-lg ring-1 ring-white/15 backdrop-blur"
        >
          {key}
        </span>
      ))}
    </div>
  );
};

/** The chapter label in the corner: step number and title. */
export const Chapter = ({ number, of, title, opacity }: { number: number; of: number; title: string; opacity: number }) => (
  <div
    className="absolute left-8 top-6 flex items-center gap-3 rounded-full bg-[#0d0d10]/85 py-2 pl-2 pr-5 font-sans text-white shadow-lg ring-1 ring-white/15"
    style={{ opacity }}
  >
    <span className="rounded-full bg-white/15 px-2.5 py-0.5 text-sm font-semibold tabular-nums">
      {number}/{of}
    </span>
    <span className="text-lg font-medium">{title}</span>
  </div>
);
