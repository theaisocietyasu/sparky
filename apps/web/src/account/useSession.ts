import { useCallback, useEffect, useState } from "react";
import { engineUrl } from "../engine/request";
import { fetchMe, logout } from "./client";
import type { Me } from "./types";

/** The session state of the page: loading, signed out, signed in, or unavailable. */
export type SessionState =
  | { kind: "loading" }
  | { kind: "off" }
  | { kind: "signed_out" }
  | { kind: "signed_in"; me: Me }
  | { kind: "error"; message: string };

/** Reads the session once and offers sign-out. */
export const useSession = () => {
  const [state, setState] = useState<SessionState>(engineUrl() ? { kind: "loading" } : { kind: "off" });

  useEffect(() => {
    if (!engineUrl()) return;
    // if the page goes away before the answer comes back, mounted is false and we dont touch the
    // state of something that is gone.
    let mounted = true;
    fetchMe()
      .then((me) => mounted && setState(me ? { kind: "signed_in", me } : { kind: "signed_out" }))
      .catch((error: unknown) => mounted && setState({ kind: "error", message: String(error) }));
    return () => {
      mounted = false;
    };
  }, []);

  const signOut = useCallback(() => {
    logout()
      .catch(() => undefined)
      .finally(() => setState({ kind: "signed_out" }));
  }, []);

  return { state, signOut };
};
