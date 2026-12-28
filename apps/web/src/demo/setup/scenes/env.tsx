import { typed, WHOLE_STAGE, type Scene } from "../../timeline";
import { onCode, POINTER_AT_REST } from "../camera";
import { CAMPUS } from "../campus";
import { code, type Code } from "../code";
import Editor from "../Editor";

/** When each line of .env is filled in. */
const AT = { discordToken: [0.4, 0.8], guildId: 0.95, platformLine: 1.2, platformToken: [1.5, 1.9], save: 2.4 };

/** Secrets show as dots. */
const secret = (length: number, t: number, [from, to]: number[]) => typed("•".repeat(length), t, from, to);

/** .env at time t: the Discord bot and the Platform token. */
const envLines = (t: number): Code[] => {
  const lines = [
    code(["SPARKY_DISCORD__TOKEN", "key"], "=", [secret(28, t, AT.discordToken), "string"]),
    code(["SPARKY_DISCORD__GUILD_ID", "key"], "=", [t >= AT.guildId ? CAMPUS.guildId : "0", "number"]),
  ];
  if (t >= AT.platformLine) lines.push(code(["SPARKY_PLATFORM__TOKEN", "key"], "=", [secret(24, t, AT.platformToken), "string"]));
  lines.push(code(["SPARKY_MODEL__BASE_URL", "key"], "=", ["http://localhost:8000/v1", "string"]));
  return lines;
};

const cursorAt = (t: number) => {
  if (t < 0.9) return 0;
  return t < AT.platformLine ? 1 : 2;
};

/** Scene: add the Discord and Platform secrets to .env. */
export const env: Scene = {
  title: "Add the secrets",
  length: 3.4,
  shots: [
    { t: 0, ...WHOLE_STAGE },
    { t: 0.4, ...onCode(1, 22, 1.55) },
    { t: 3.0, ...onCode(1, 22, 1.55) },
  ],
  pointer: [POINTER_AT_REST],
  clicks: [],
  keys: [{ keys: ["⌘", "S"], t: AT.save }],
  view: (t) => (
    <Editor
      tabs={["sparky.toml", ".env"]}
      open=".env"
      lines={envLines(t)}
      added={t >= AT.platformLine ? [2] : []}
      cursor={cursorAt(t)}
      t={t}
    />
  ),
};
