import { useCallback, useState } from "react";

/** The two app themes. */
export type Theme = "light" | "dark";

const STORAGE_KEY = "sparky-theme";

/** The app theme, a setter and a toggle; the choice stays in this browser. */
export const useTheme = () => {
  const [theme, setTheme] = useState<Theme>(readTheme);

  const choose = useCallback((next: Theme) => {
    document.documentElement.dataset.theme = next;
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Storage is off in this browser; the choice lasts for this page only.
    }
    setTheme(next);
  }, []);

  const toggle = useCallback(() => choose(readTheme() === "dark" ? "light" : "dark"), [choose]);
  return { theme, choose, toggle };
};

const readTheme = (): Theme => (document.documentElement.dataset.theme === "dark" ? "dark" : "light");
