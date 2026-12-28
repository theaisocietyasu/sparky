import { useCallback, useEffect, useState } from "react";

/** What to show when a load failed: one sentence for every failure, or words picked from the error. */
type Wording = string | ((error: unknown) => string);

// every settings and admin page does the same three things: load once, show the error, load again
// after a change. so its one hook. load and wording have to stay the same between renders (a
// constant or a function from a module), else it would load forever.
/** Loads data once and on reload, with a failure as a sentence. */
export const useLoad = <T,>(load: () => Promise<T>, wording: Wording) => {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(() => {
    load()
      .then((loaded) => {
        setData(loaded);
        setError(null);
      })
      .catch((error: unknown) => setError(typeof wording === "string" ? wording : wording(error)));
  }, [load, wording]);

  useEffect(reload, [reload]);
  return { data, error, reload, setData, setError };
};
