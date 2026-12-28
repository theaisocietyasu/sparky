import type { ReactNode } from "react";

/** A dark macOS window: traffic lights, a title, and its body. */
const MacWindow = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="flex h-full w-full flex-col overflow-hidden rounded-xl shadow-[0_40px_80px_-30px_rgba(0,0,0,0.6)] ring-1 bg-[#16161a] ring-black/50">
    <div className="relative flex h-11 shrink-0 items-center px-4 bg-[#26262b] text-[#9c9ca6]">
      <span className="flex gap-2">
        <span className="h-3.5 w-3.5 rounded-full bg-[#ff5f57]" />
        <span className="h-3.5 w-3.5 rounded-full bg-[#febc2e]" />
        <span className="h-3.5 w-3.5 rounded-full bg-[#28c840]" />
      </span>
      <div className="absolute inset-x-0 flex justify-center text-sm font-medium">{title}</div>
    </div>
    <div className="min-h-0 flex-1">{children}</div>
  </div>
);

export default MacWindow;
