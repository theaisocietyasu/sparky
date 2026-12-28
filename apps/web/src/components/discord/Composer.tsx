import type { ReactNode } from "react";

/** The message box at the bottom of a channel or thread. */
const Composer = ({ placeholder, children }: { placeholder: string; children?: ReactNode }) => (
  <div className="px-4 pb-6">
    <div className="flex min-h-11 items-center gap-4 rounded-lg bg-[#383a40] px-4 py-2.5">
      <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#b5bac1] text-lg leading-none text-[#383a40]">
        +
      </span>
      <div className="min-w-0 flex-1">{children ?? <span className="block truncate text-[#6d6f78]">{placeholder}</span>}</div>
    </div>
  </div>
);

export default Composer;
