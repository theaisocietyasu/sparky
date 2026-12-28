import type { ReactNode } from "react";
import { typed } from "../../timeline";
import { AT, SEARCH, TASK } from "./beats";
import { COLORS } from "./colors";
import Pane from "./Pane";
import { GROUPS, LOGS, UNITS, type Log, type Status, type Unit } from "./units";

/** What the keyboard goes to: moving around, the command line, or a search. */
type Mode = "NORMAL" | "COMMAND" | "SEARCH";

/** Seconds per keypress while the selection climbs to the engine. */
const STEP_SECS = 0.07;

/** Characters of a row of the unit list, for its name and port. */
const ROW_CHARS = 24;

/** The glyph and colour each unit status shows in the unit list. */
const GLYPHS: Record<Status, [string, string]> = {
  stopped: ["○", COLORS.dim],
  starting: ["◐", COLORS.yellow],
  running: ["●", COLORS.green],
  done: ["✓", COLORS.blue],
};

/** The key hints along the bottom line: each key and what it does. */
const HINTS = [
  ["j/k", "move"],
  ["⏎", "start/stop"],
  ["r", "restart"],
  ["l/h", "logs/units"],
  ["/", "search"],
  [":", "command"],
  ["o", "open url"],
  ["?", "help"],
  ["q", "quit"],
];

/**
 * The sparky developer console at scene time t, drawn as apps/cli/src/app/ui.rs draws it:
 * status bar, unit list by group, the selected unit's log pane, and the command line.
 */
const Console = ({ t }: { t: number }) => {
  const selected = selectedAt(t);
  const mode = modeAt(t);
  return (
    <div className="flex h-full flex-col bg-[#16161a] px-2 pb-1 pt-1 font-mono text-[15px] leading-[22px] text-[#abb2bf]">
      <StatusBar mode={mode} isEngineUp={t >= AT.engineUp + 0.4} />
      <div className="mt-3 flex min-h-0 flex-1 gap-0">
        <div className="w-[34ch] shrink-0">
          <UnitList selected={selected} t={t} />
        </div>
        <div className="min-w-0 flex-1">
          <LogPane unit={selected} t={t} />
        </div>
      </div>
      <CommandLine mode={mode} t={t} />
    </div>
  );
};

const StatusBar = ({ mode, isEngineUp }: { mode: Mode; isEngineUp: boolean }) => (
  <p className="whitespace-pre">
    <span className="bg-[#56b6c2] font-bold text-black"> sparky </span>
    <span className="bg-white text-black">{` ${mode} `}</span>
    <span style={{ color: isEngineUp ? COLORS.green : COLORS.red }}>{` ${isEngineUp ? "●" : "○"} engine`}</span>
    <span style={{ color: COLORS.green }}> ● model</span>
    <span style={{ color: COLORS.green }}> ● phoenix</span>
  </p>
);

const UnitList = ({ selected, t }: { selected: Unit; t: number }) => (
  <Pane title=" units " isFocused>
    {GROUPS.map(([group, units]) => (
      <div key={group}>
        <p className="whitespace-pre font-bold" style={{ color: COLORS.dim }}>{` ${group}`}</p>
        {units.map((unit) => (
          <UnitRow key={unit.id} unit={unit} isSelected={unit === selected} t={t} />
        ))}
      </div>
    ))}
  </Pane>
);

const UnitRow = ({ unit, isSelected, t }: { unit: Unit; isSelected: boolean; t: number }) => {
  const [glyph, color] = GLYPHS[statusOf(unit, t)];
  const port = unit.port ?? "";
  return (
    <p className={`whitespace-pre ${isSelected ? "bg-[#282c34] font-bold text-white" : ""}`}>
      <span style={{ color }}>{`  ${glyph} `}</span>
      {fitName(unit.id, ROW_CHARS - port.length)}
      <span style={{ color: COLORS.dim }}>{port}</span>
    </p>
  );
};

const LogPane = ({ unit, t }: { unit: Unit; t: number }) => {
  const logs = (LOGS[unit.id] ?? []).filter((log) => log.at <= t);
  // the search jumps to the first match, thats the one with the strong background.
  const matches = t >= AT.hit ? logs.filter((log) => log.text.toLowerCase().includes(SEARCH)) : [];
  return (
    <Pane title={` ${unit.id} · ${describeStatus(unit, t)} · ${logs.length} lines · follow `} footer={unit.hint}>
      {logs.length === 0 ? (
        <p className="whitespace-pre" style={{ color: COLORS.dim }}>
          {"  nothing captured yet — press enter to start"}
        </p>
      ) : (
        logs.map((log) => <LogLine key={log.text} log={log} isMatch={matches.includes(log)} isHit={log === matches[0]} />)
      )}
    </Pane>
  );
};

const LogLine = ({ log, isMatch, isHit }: { log: Log; isMatch: boolean; isHit: boolean }) => (
  <p className="whitespace-pre">
    <span style={{ color: COLORS.dim }}>{`${clock(log.at)} `}</span>
    <span
      className={`${log.isMeta ? "italic" : ""} ${isHit ? "bg-[#e5c07b] font-bold text-[#16161a]" : ""}`}
      style={logColor(log, isMatch && !isHit)}
    >
      {log.text}
    </span>
  </p>
);

const logColor = (log: Log, isOtherMatch: boolean) => {
  if (isOtherMatch) return { color: COLORS.yellow };
  return log.isMeta ? { color: COLORS.accent } : undefined;
};

/** The bottom line: what is being typed, or the key hints. */
const CommandLine = ({ mode, t }: { mode: Mode; t: number }) => {
  if (mode === "COMMAND") return <Typing prefix=":" color={COLORS.accent} text={typed(TASK, t, AT.command[0], AT.command[1])} />;
  if (mode === "SEARCH") return <Typing prefix="/" color={COLORS.yellow} text={typed(SEARCH, t, AT.search[0], AT.search[1])} />;
  return (
    <BottomLine>
      {HINTS.map(([key, action]) => (
        <span key={key}>
          <span className="font-bold" style={{ color: COLORS.accent }}>{` ${key}`}</span>
          <span style={{ color: COLORS.dim }}>{` ${action}`}</span>
        </span>
      ))}
      <span style={{ color: COLORS.dim }}>{"   engine http://localhost:8080 · phoenix http://localhost:6006"}</span>
    </BottomLine>
  );
};

const Typing = ({ prefix, color, text }: { prefix: string; color: string; text: string }) => (
  <BottomLine>
    <span style={{ color }}>{prefix}</span>
    {text}
    <span style={{ color }}>█</span>
  </BottomLine>
);

const BottomLine = ({ children }: { children: ReactNode }) => <p className="mt-3 whitespace-pre">{children}</p>;

const modeAt = (t: number): Mode => {
  if (t >= AT.colon && t < AT.run) return "COMMAND";
  if (t >= AT.slash && t < AT.hit) return "SEARCH";
  return "NORMAL";
};

/** The unit selected at time t. */
const selectedAt = (t: number): Unit => {
  if (t < AT.run) return UNITS[0];
  if (t < AT.climb) return unitById(TASK);
  if (t < AT.discordSelected) {
    const task = UNITS.indexOf(unitById(TASK));
    const engine = UNITS.indexOf(unitById("engine"));
    const steps = Math.floor((t - AT.climb) / STEP_SECS);
    return UNITS[Math.max(engine, task - steps)];
  }
  return unitById(t < AT.webSelected ? "discord" : "web");
};

const unitById = (id: string) => UNITS.find((unit) => unit.id === id) ?? UNITS[0];

const statusOf = (unit: Unit, t: number): Status => unit.statusAt?.(t) ?? "stopped";

/** The status in words, with how long the unit runs when this scene started it. */
const describeStatus = (unit: Unit, t: number) => {
  const status = statusOf(unit, t);
  if (status === "done") return "exit 0";
  if (unit.startedAt === undefined || status === "stopped") return status;
  return `${status} · ${Math.floor(t - unit.startedAt)}s`;
};

/** The name of a unit padded to a width, or cut to it. */
const fitName = (name: string, width: number) => (name.length > width ? `${name.slice(0, width - 1)}…` : name.padEnd(width));

/** The wall clock the log pane prints, counting from the scene start. */
const clock = (at: number) => `09:02:${String(10 + Math.floor(at)).padStart(2, "0")}`;

export default Console;
