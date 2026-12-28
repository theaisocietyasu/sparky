import { useState } from "react";

/** The two ways to look at the memories. */
export type View = "map" | "list";

const STORAGE_KEY = "sparky.memories.view";

/** The view the student chose last, and a way to choose another. The choice stays in this browser. */
export const useSavedView = () => {
  const [view, setView] = useState<View>(readView);
  const choose = (next: View) => {
    setView(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Storage is off in this browser; the choice lasts for this visit only.
    }
  };
  return [view, choose] as const;
};

const readView = (): View => {
  try {
    return localStorage.getItem(STORAGE_KEY) === "list" ? "list" : "map";
  } catch {
    return "map";
  }
};
