import type { Author } from "./people";

/** A round avatar: the logo for the bot, an initial on a colour for a person. */
const Avatar = ({ author, size = 40 }: { author: Author; size?: number }) => {
  if (author.bot) {
    return (
      <span className="flex shrink-0 items-center justify-center rounded-full bg-[#1e1f22]" style={{ width: size, height: size }}>
        <img src="/brand/sparkyai-logo.png" alt="" className="h-[70%] w-auto" />
      </span>
    );
  }
  return (
    <span
      className="flex shrink-0 items-center justify-center rounded-full font-semibold text-white"
      style={{ width: size, height: size, background: author.color ?? "#5865f2", fontSize: size * 0.42 }}
    >
      {author.name[0].toUpperCase()}
    </span>
  );
};

/** The badge Discord puts behind the name of a bot. */
export const AppBadge = () => (
  <span className="rounded-[3px] bg-[#5865f2] px-1 text-[0.625rem] font-semibold leading-[0.95rem] text-white">APP</span>
);

export default Avatar;
