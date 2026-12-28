// the pieces every settings page is built from, so they all look and read the same.

import type { ReactNode } from "react";
import Sparky from "../../components/sparky/Sparky";

/** One settings page: its title, a line under it, what can be done with all of it, and its content. */
export const Section = ({ title, hint, actions, children }: { title: string; hint?: string; actions?: ReactNode; children: ReactNode }) => (
  <section aria-labelledby="settings-title">
    <div className="flex flex-wrap items-end justify-between gap-4">
      <div>
        <h2 id="settings-title" className="text-lg font-semibold tracking-tight">
          {title}
        </h2>
        {hint && <p className="mt-1 text-sm text-dim">{hint}</p>}
      </div>
      {actions}
    </div>
    {children}
  </section>
);

/** What went wrong, or nothing. */
export const ErrorLine = ({ text }: { text: string | null }) =>
  text && (
    <p role="alert" className="mt-4 text-sm text-bad">
      {text}
    </p>
  );

/** Grey blocks in place of content while it loads. className sizes one block. */
export const Loading = ({ className, blocks = 1 }: { className: string; blocks?: number }) => (
  <div aria-hidden className="mt-6 space-y-3">
    {Array.from({ length: blocks }, (_, index) => (
      <div key={index} className={`animate-pulse bg-sunk ${className}`} />
    ))}
  </div>
);

/** What an empty list says, under a sleeping Sparky. */
export const Empty = ({ title, hint }: { title: string; hint?: string }) => (
  <div className="mt-6 flex flex-col items-center rounded-2xl border border-dashed border-edge px-6 py-12 text-center">
    <Sparky mood="sleepy" still className="h-12 w-auto" />
    <p className="mt-3 text-sm font-medium">{title}</p>
    {hint && <p className="mt-1 text-sm text-dim">{hint}</p>}
  </div>
);
