import { useEffect } from "react";

/** Calls callback every everyMs while the tab is on screen and isOn holds. A tab nobody looks at asks nothing. */
export const useWhileVisible = (callback: () => void, everyMs: number, isOn = true) => {
  useEffect(() => {
    if (!isOn) return;
    const timer = window.setInterval(() => document.visibilityState === "visible" && callback(), everyMs);
    return () => window.clearInterval(timer);
  }, [callback, everyMs, isOn]);
};
