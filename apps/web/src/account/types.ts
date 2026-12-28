/** The signed-in student. */
export type Me = { user_id: string; name: string; roles: string[]; expires_at: number };

/** One remembered fact. */
export type Memory = { number: number; id: string; kind: string; text: string; created_at: string; due?: string | null };

/** How often a reminder comes back. */
export type Repeat = "once" | "daily" | "weekly";

/** A reminder the student set in a chat. */
export type Reminder = { id: string; text: string; due_at: string; repeat: Repeat };

/** What made a check-in Sparky sends on its own. */
export type NudgeKind =
  | "brief"
  | "due_soon"
  | "start_early"
  | "new_item"
  | "event"
  | "follow_up"
  | "calendar"
  | "study"
  | "week_plan"
  | "after_due"
  | "exam_week"
  | "wins"
  | "tips"
  | "opportunity";

/** A message Sparky sends on its own: a reminder that fired, or a check-in. */
export type NoticeKind = "reminder" | NudgeKind;

/** One such message in the list of notifications. */
export type Notice = {
  id: string;
  text: string;
  created_at: string;
  read: boolean;
  kind: NoticeKind;
  helpful: boolean | null;
};

/** The student's quiet hours and the check-ins they switched off. */
export type NudgePrefs = { quiet_start: number; quiet_end: number; off: NudgeKind[] };
