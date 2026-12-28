// the engine routes about the student: who they are, what sparky remembers, and what it may send.

import { engineUrl, hasStatus, requestEmpty, requestJson } from "../engine/request";
import type { Me, Memory, Notice, NudgeKind, NudgePrefs, Reminder } from "./types";

/** Where the sign-in starts. */
export const loginUrl = () => `${engineUrl()}/web/login`;

// 401 here is not an error, its just "not signed in". so return null and let the page show the
// sign in button.
/** The signed-in student, or null when there is no session. */
export const fetchMe = async (): Promise<Me | null> => {
  try {
    return await requestJson<Me>("GET", "/web/me");
  } catch (error) {
    if (hasStatus(error, 401)) return null;
    throw error;
  }
};

/** Ends the session. One that is already over is fine too. */
export const logout = async () => {
  try {
    await requestEmpty("POST", "/web/logout", {});
  } catch (error) {
    if (!hasStatus(error, 401)) throw error;
  }
};

/** What Sparky remembers about the student, in recall order. */
export const fetchMemories = async (): Promise<Memory[]> => {
  const { memories } = await requestJson<{ memories: Memory[] }>("POST", "/memories/list", { user_id: "" });
  return memories;
};

/** Forgets one memory by its number, or every memory when number is null. */
export const forgetMemory = (number: number | null) =>
  requestJson<{ removed: number }>("POST", "/memories/forget", { user_id: "", number });

/** Whether the student has linked a Canvas calendar feed. */
export const fetchCanvasLinked = async (): Promise<boolean> => {
  const { linked } = await requestJson<{ linked: boolean }>("GET", "/canvas/feed");
  return linked;
};

/** Saves the Canvas calendar feed link. */
export const saveCanvasLink = (link: string) => requestJson<{ saved: boolean }>("POST", "/canvas/feed", { link });

/** Removes the Canvas calendar feed link. */
export const removeCanvasLink = () => requestJson<{ removed: boolean }>("POST", "/canvas/feed/remove", {});

/** The student's newest notifications and how many are unread. */
export const fetchNotices = () => requestJson<{ notifications: Notice[]; unread: number }>("GET", "/web/notifications");

/** Marks every notification read. */
export const markNoticesRead = () => requestEmpty("POST", "/web/notifications/read");

/** Whether a check-in was useful. Not useful switches that kind off, and the answer names it. */
export const rateNotice = (id: string, helpful: boolean) =>
  requestJson<{ turned_off: NudgeKind | null }>("POST", `/web/notifications/${encodeURIComponent(id)}/feedback`, { helpful });

/** The student's quiet hours and switched off check-ins. */
export const fetchNudgePrefs = () => requestJson<NudgePrefs>("GET", "/web/nudges");

/** Saves the student's quiet hours and switched off check-ins. */
export const saveNudgePrefs = (prefs: NudgePrefs) => requestJson<NudgePrefs>("PUT", "/web/nudges", prefs);

/** The student's reminders, soonest first. */
export const fetchReminders = async (): Promise<Reminder[]> => {
  const { reminders } = await requestJson<{ reminders: Reminder[] }>("GET", "/web/reminders");
  return reminders;
};

/** Cancels one reminder. */
export const cancelReminder = (id: string) => requestEmpty("DELETE", `/web/reminders/${encodeURIComponent(id)}`);
