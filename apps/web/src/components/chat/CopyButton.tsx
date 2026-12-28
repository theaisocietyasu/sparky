import { Check, Copy } from "lucide-react";
import { useState } from "react";

/** How long the button says it copied. */
const CONFIRM_MS = 1500;

/** A copy button that confirms for a moment after it copies. */
const CopyButton = ({ text, label }: { text: string; label: string }) => {
  const [copied, setCopied] = useState(false);
  const Icon = copied ? Check : Copy;
  const copy = () =>
    navigator.clipboard
      ?.writeText(text)
      .then(() => {
        setCopied(true);
        setTimeout(() => setCopied(false), CONFIRM_MS);
      })
      .catch(() => undefined);
  return (
    <button
      type="button"
      onClick={copy}
      aria-label={copied ? "Copied" : label}
      className="inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-xs text-dim hover:bg-sunk hover:text-fg"
    >
      <Icon className="size-3.5" />
      {copied ? "Copied" : "Copy"}
    </button>
  );
};

export default CopyButton;
