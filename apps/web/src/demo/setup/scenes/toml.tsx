import { typed, WHOLE_STAGE, type Scene } from "../../timeline";
import { onCode, POINTER_AT_REST } from "../camera";
import { CAMPUS, MCP } from "../campus";
import { code, countChars, firstChars, type Code } from "../code";
import Editor from "../Editor";

/** When each setting changes. */
const AT = {
  offset: 0.9,
  offsetNote: [1.0, 1.8],
  campusName: [2.1, 2.6],
  calendarOn: 3.6,
  maxItems: [4.0, 4.6],
  server: [5.6, 8.6],
  save: 9.3,
};

/** Index of each line that changes, and of the first line of the new server. */
const LINE = { offset: 1, campusName: 6, calendarOn: 13, maxItems: 14, server: 25 };

/** The MCP server the developer types at the end of the file. */
const SERVER: Code[] = [
  code(["[[mcp.servers]]", "keyword"]),
  code(["name", "key"], " = ", [`"${MCP.name}"`, "string"]),
  code(["url", "key"], " = ", [`"${MCP.url}"`, "string"]),
  code(["tools", "key"], " = [", MCP.tools.map((tool) => `"${tool}"`).join(", "), "]"),
  code(["risks", "key"], " = { ", MCP.tools.map((tool) => `${tool} = "read_public"`).join(", "), " }"),
];

const table = (name: string) => code([`[${name}]`, "keyword"]);
const setting = (key: string, value: string) => code([key, "key"], " = ", [value, "number"]);

/** sparky.toml at time t: the time zone, the campus name, Google Calendar on, and an MCP server. */
const tomlLines = (t: number): Code[] => {
  const isOffsetSet = t >= AT.offset;
  const offsetNote = isOffsetSet ? typed("Eastern, standard time", t, AT.offsetNote[0], AT.offsetNote[1]) : "Arizona, no daylight saving";
  const campusName = t >= AT.campusName[0] ? typed(CAMPUS.name, t, AT.campusName[0], AT.campusName[1]) : "ASU";
  const maxItems = t >= AT.maxItems[0] ? typed("25", t, AT.maxItems[0], AT.maxItems[1]) : "15";
  return [
    table("prompt"),
    code(["utc_offset_hours", "key"], " = ", [isOffsetSet ? "-5" : "-7", "number"], [`          # ${offsetNote}`, "comment"]),
    [],
    table("tools"),
    code(["disabled", "key"], " = []"),
    setting("search", "true"),
    code(["knowledge_description", "key"], " = ", [`"Search the stored knowledge base of ${campusName} pages: programs, policies…"`, "string"]),
    [],
    table("sandbox"),
    setting("enabled", "true"),
    setting("egress", "true"),
    [],
    table("gcal"),
    setting("enabled", t >= AT.calendarOn ? "true" : "false"),
    setting("max_items", maxItems),
    [],
    table("papers"),
    setting("enabled", "true"),
    [],
    table("wikipedia"),
    setting("enabled", "true"),
    [],
    table("mcp"),
    setting("required_props_only", "true"),
    [],
    ...typedServer(t),
  ];
};

const typedServer = (t: number) => {
  const [from, to] = AT.server;
  if (t < from) return [];
  const share = Math.min(1, (t - from) / (to - from));
  return firstChars(SERVER, Math.floor(countChars(SERVER) * share));
};

/** Indexes of the lines that are changed at time t. */
const addedLines = (t: number) => {
  const added: number[] = [];
  if (t >= AT.offset) added.push(LINE.offset);
  if (t >= AT.campusName[0]) added.push(LINE.campusName);
  if (t >= AT.calendarOn) added.push(LINE.calendarOn);
  if (t >= AT.maxItems[0]) added.push(LINE.maxItems);
  typedServer(t).forEach((_, index) => added.push(LINE.server + index));
  return added;
};

/** The line the caret is on; the last one while the server is typed. */
const cursorAt = (t: number, lineCount: number) => {
  if (t < 1.9) return LINE.offset;
  if (t < 2.9) return LINE.campusName;
  if (t < 3.9) return LINE.calendarOn;
  if (t < 5.4) return LINE.maxItems;
  return lineCount - 1;
};

/** Scene: set the time zone and campus name, turn on Google Calendar, and add an MCP server in sparky.toml. */
export const toml: Scene = {
  title: "Turn on tools and add an MCP server",
  length: 10.4,
  shots: [
    { t: 0, ...WHOLE_STAGE },
    { t: 0.5, ...onCode(4, 34, 1.35) },
    { t: 2.8, ...onCode(5, 34, 1.35) },
    { t: 3.3, ...onCode(13, 24, 1.45) },
    { t: 4.9, ...onCode(13, 24, 1.45) },
    { t: 5.6, ...onCode(21, 34, 1.3) },
    { t: 9.8, ...onCode(22, 34, 1.3) },
  ],
  pointer: [POINTER_AT_REST],
  clicks: [],
  keys: [{ keys: ["⌘", "S"], t: AT.save }],
  view: (t) => {
    const lines = tomlLines(t);
    return (
      <Editor
        tabs={["sparky.toml"]}
        open="sparky.toml"
        lines={lines}
        added={addedLines(t)}
        cursor={cursorAt(t, lines.length)}
        t={t}
      />
    );
  },
};
