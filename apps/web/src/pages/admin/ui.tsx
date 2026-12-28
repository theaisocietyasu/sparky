// the pieces every admin page is built from, so they all look and read the same.

import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { describeStatus, type Tone } from "../../admin/format";

const TONES: Record<Tone, string> = {
  good: "bg-good/10 text-good",
  warn: "bg-warn/10 text-warn",
  bad: "bg-bad/10 text-bad",
  plain: "bg-sunk text-dim",
};

/** The looks of a button, by what it does. */
const BUTTONS = {
  primary: "h-9 bg-fg px-3.5 font-medium text-canvas hover:opacity-90",
  secondary: "h-9 border border-edge bg-raised px-3.5 hover:bg-sunk",
  danger: "h-8 border border-edge px-3 text-bad hover:border-bad/40 hover:bg-bad/10",
};

/** The title row of an admin page, with its actions on the right. */
export const PageHeader = ({ title, description, actions }: { title: string; description?: string; actions?: ReactNode }) => (
  <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
    <div>
      <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
      {description && <p className="mt-1 text-sm text-dim">{description}</p>}
    </div>
    {actions && <div className="flex gap-2">{actions}</div>}
  </div>
);

/** A bordered surface. */
export const Card = ({ children, className = "" }: { children: ReactNode; className?: string }) => (
  <div className={`rounded-xl border border-edge bg-raised ${className}`}>{children}</div>
);

/** A refusal or failure, shown above the page content. */
export const Alert = ({ text }: { text: string | null }) =>
  text ? (
    <p role="alert" className="mb-4 rounded-lg border border-bad/30 bg-bad/10 px-3 py-2 text-sm text-bad">
      {text}
    </p>
  ) : null;

/** What an empty list says, with an icon. */
export const Empty = ({ icon: Icon, title, hint }: { icon: LucideIcon; title: string; hint?: string }) => (
  <div className="flex flex-col items-center px-6 py-14 text-center">
    <Icon className="size-6 text-dim" />
    <p className="mt-3 text-sm font-medium">{title}</p>
    {hint && <p className="mt-1 text-sm text-dim">{hint}</p>}
  </div>
);

/** Grey bars in place of rows while a list loads. */
export const Loading = ({ rows = 4 }: { rows?: number }) => (
  <div aria-hidden className="space-y-2 p-4">
    {Array.from({ length: rows }, (_, index) => (
      <div key={index} className="h-10 animate-pulse rounded-lg bg-sunk" />
    ))}
  </div>
);

/** A small label with a tone. */
export const Badge = ({ tone = "plain", children }: { tone?: Tone; children: ReactNode }) => (
  <span className={`inline-flex h-5 items-center rounded-md px-1.5 text-xs font-medium ${TONES[tone]}`}>{children}</span>
);

/** How a request ended, as a badge. */
export const StatusBadge = ({ status }: { status: string | null }) => {
  const [tone, label] = describeStatus(status);
  return <Badge tone={tone}>{label}</Badge>;
};

/** A button: the strong action of a page, a quiet one, or one that takes something away. */
export const Button = ({
  kind,
  onClick,
  disabled,
  label,
  children,
}: {
  kind: keyof typeof BUTTONS;
  onClick: () => void;
  disabled?: boolean;
  /** What a screen reader says, when the words on the button are not enough. */
  label?: string;
  children: ReactNode;
}) => (
  <button
    type="button"
    onClick={onClick}
    disabled={disabled}
    aria-label={label}
    className={`inline-flex items-center gap-2 rounded-lg text-sm disabled:opacity-40 ${BUTTONS[kind]}`}
  >
    {children}
  </button>
);
