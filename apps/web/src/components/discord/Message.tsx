import type { ReactNode } from "react";
import Avatar, { AppBadge } from "./Avatar";
import { ExternalIcon } from "./icons";
import Markdown from "./Markdown";
import type { Author, LinkButton } from "./people";

/** The colour of a button, and the darker one under the pointer. */
const BUTTON_COLORS = {
  secondary: ["bg-[#4e5058]", "bg-[#6d6f78]"],
  danger: ["bg-[#da373c]", "bg-[#a12d2f]"],
};

/** One message as Discord lays it out: avatar, name, time, content, then buttons. */
const Message = ({
  author,
  time,
  text,
  buttons = [],
  hovered,
  children,
}: {
  author: Author;
  time: string;
  text?: string;
  buttons?: LinkButton[];
  /** Index of the button under the pointer. */
  hovered?: number;
  children?: ReactNode;
}) => (
  <div className="flex gap-4 px-4 py-1">
    <Avatar author={author} />
    <div className="min-w-0 flex-1">
      <p className="flex items-center gap-1.5 leading-[1.375rem]">
        <span className="font-medium" style={{ color: nameColor(author) }}>
          {author.name}
        </span>
        {author.bot && <AppBadge />}
        <span className="ml-1 text-xs text-[#949ba4]">{time}</span>
      </p>
      {text !== undefined && <Markdown text={text} />}
      {children}
      {buttons.length > 0 && (
        <div className="mt-2 flex flex-wrap gap-2">
          {buttons.map((button, index) => (
            <Button key={button.label} button={button} isHovered={index === hovered} />
          ))}
        </div>
      )}
    </div>
  </div>
);

const nameColor = (author: Author) => (author.bot ? "#f2f3f5" : (author.color ?? "#f2f3f5"));

const Button = ({ button, isHovered }: { button: LinkButton; isHovered: boolean }) => {
  const [plain, hovered] = BUTTON_COLORS[button.style ?? "secondary"];
  const color = isHovered ? hovered : plain;
  if (button.href) {
    return (
      <a
        href={button.href}
        target="_blank"
        rel="noreferrer"
        className={`inline-flex h-8 items-center gap-2 rounded-[8px] px-4 text-sm font-medium text-white ${color}`}
      >
        {button.label}
        <ExternalIcon />
      </a>
    );
  }
  return <span className={`inline-flex h-8 items-center rounded-[8px] px-4 text-sm font-medium text-white ${color}`}>{button.label}</span>;
};

export default Message;
