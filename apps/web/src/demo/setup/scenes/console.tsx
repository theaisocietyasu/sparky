import { WHOLE_STAGE, type Scene } from "../../timeline";
import { POINTER_AT_REST } from "../camera";
import { AT } from "../console/beats";
import Console from "../console/Console";
import Shell from "../console/Shell";
import MacWindow from "../MacWindow";

/** Scene: start the console, build the sandbox images, then start the engine, the bot and the web app. */
export const sparkyConsole: Scene = {
  title: "Run it all from the sparky console",
  length: 13.6,
  shots: [
    { t: 0, ...WHOLE_STAGE },
    { t: 0.3, x: 640, y: 300, zoom: 1.35 },
    { t: 1.2, x: 640, y: 300, zoom: 1.35 },
    { t: 1.8, ...WHOLE_STAGE },
    { t: 2.3, x: 560, y: 760, zoom: 1.45 },
    { t: 3.6, x: 560, y: 760, zoom: 1.45 },
    { t: 4.1, x: 760, y: 420, zoom: 1.2 },
    { t: 6.4, x: 760, y: 440, zoom: 1.2 },
    { t: 7.0, x: 900, y: 250, zoom: 1.4 },
    { t: 9.6, x: 900, y: 250, zoom: 1.4 },
    { t: 10.1, x: 760, y: 440, zoom: 1.15 },
    { t: 13.0, ...WHOLE_STAGE },
  ],
  pointer: [POINTER_AT_REST],
  clicks: [],
  keys: [
    { keys: ["↵"], t: AT.shell[1] + 0.1 },
    { keys: [":"], t: AT.colon },
    { keys: ["↵"], t: AT.run - 0.1 },
    { keys: ["k"], t: AT.climb },
    { keys: ["↵"], t: AT.engine - 0.1 },
    { keys: ["/"], t: AT.slash },
    { keys: ["j"], t: AT.discordSelected },
    { keys: ["↵"], t: AT.discord },
    { keys: ["j"], t: AT.webSelected },
    { keys: ["↵"], t: AT.web },
  ],
  view: (t) => <MacWindow title="~/SparkyAI — just cli">{t < AT.console ? <Shell t={t} /> : <Console t={t} />}</MacWindow>,
};
