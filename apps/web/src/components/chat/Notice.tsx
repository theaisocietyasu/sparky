import { BellRing, type LucideIcon, ThumbsDown, ThumbsUp } from "lucide-react";
import { useState } from "react";
import { rateNotice } from "../../account/client";
import { nudgeLabel } from "../../account/nudges";
import type { NoticeRef } from "../../chat/types";
import { cue } from "../sparky/cue";

/** The tag above a message Sparky sent on its own: what kind of check-in it is, or a reminder. */
export const NoticeTag = ({ notice }: { notice: NoticeRef }) => (
  <p className="mb-1.5 inline-flex items-center gap-1.5 text-xs font-medium text-dim">
    <BellRing className="size-3.5 text-kin" />
    {notice.kind === "reminder" ? "Reminder" : nudgeLabel(notice.kind)}
  </p>
);

/** Thumbs on a check-in. Not useful switches that kind off and says so. A reminder has none. */
export const NoticeThumbs = ({ notice }: { notice: NoticeRef }) => {
  const [rating, setRating] = useState<boolean | null>(null);
  const [note, setNote] = useState<string | null>(null);
  if (notice.kind === "reminder") return null;

  const rate = async (helpful: boolean) => {
    if (helpful) cue();
    setRating(helpful);
    try {
      const { turned_off: turnedOff } = await rateNotice(notice.id, helpful);
      setNote(turnedOff ? `No more ${nudgeLabel(turnedOff).toLowerCase()}. Turn it back on in Settings.` : null);
    } catch {
      setRating(null);
    }
  };

  return (
    <>
      <Thumb label="Useful" icon={ThumbsUp} isPressed={rating === true} onClick={() => rate(true)} />
      <Thumb label="Not useful" icon={ThumbsDown} isPressed={rating === false} onClick={() => rate(false)} />
      {note && <span className="text-xs text-dim">{note}</span>}
    </>
  );
};

type ThumbProps = { label: string; icon: LucideIcon; isPressed: boolean; onClick: () => void };

const Thumb = ({ label, icon: Icon, isPressed, onClick }: ThumbProps) => (
  <button
    type="button"
    aria-label={label}
    aria-pressed={isPressed}
    onClick={onClick}
    className={`grid size-7 place-items-center rounded-md transition-colors hover:bg-sunk ${isPressed ? "text-kin" : "text-dim hover:text-fg"}`}
  >
    <Icon className="size-3.5" />
  </button>
);
