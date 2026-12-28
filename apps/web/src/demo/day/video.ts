import { LIVE, toButton } from "@/components/discord/examples";
import { toVideo } from "../video";
import { directMessageScene } from "./directMessageScene";
import { serverMentionScene } from "./serverMentionScene";
import { BETWEEN, BOOK, DUE, GRADE, WEEK } from "./turns";

/** The main video: a student's day with Sparky, from the morning check to the plan for the week. */
export const DAY = toVideo([
  directMessageScene({
    title: "7:48 AM · What's due this week",
    turn: DUE,
    time: "Today at 7:48 AM",
    past: [],
    focus: { x: 900, y: 560, zoom: 1.25 },
  }),
  serverMentionScene({
    title: "12:20 PM · Between classes",
    turn: BETWEEN,
    time: "Today at 12:20 PM",
    sources: [toButton(LIVE.dining), toButton(LIVE.libraryHours)],
  }),
  directMessageScene({
    title: "3:40 PM · Book a study room",
    turn: BOOK,
    time: "Today at 3:40 PM",
    past: [{ turn: DUE, time: "Today at 7:48 AM" }],
    focus: { x: 900, y: 620, zoom: 1.3 },
  }),
  directMessageScene({
    title: "6:30 PM · What the final needs",
    turn: GRADE,
    time: "Today at 6:30 PM",
    past: [{ turn: BOOK, time: "Today at 3:40 PM" }],
    focus: { x: 900, y: 620, zoom: 1.3 },
  }),
  directMessageScene({
    title: "9:50 PM · Plan the week",
    turn: WEEK,
    time: "Today at 9:50 PM",
    past: [{ turn: GRADE, time: "Today at 6:30 PM" }],
    focus: { x: 900, y: 540, zoom: 1.2 },
  }),
]);
