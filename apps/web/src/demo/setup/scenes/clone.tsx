import { WHOLE_STAGE, type Scene } from "../../timeline";
import { POINTER_AT_REST } from "../camera";
import Terminal, { type Line } from "../Terminal";

/** Clone the repository and bootstrap it. Output is what git and the justfile print. */
const LINES: Line[] = [
  { at: 0.5, until: 2.0, text: "git clone https://github.com/theaisocietyasu/sparky && cd sparky" },
  { at: 2.2, text: "Cloning into 'SparkyAI'...", tone: "dim" },
  { at: 2.5, text: "Receiving objects: 100% (9418/9418), 6.12 MiB | 18.4 MiB/s, done.", tone: "dim" },
  { at: 2.8, text: "Resolving deltas: 100% (5873/5873), done.", tone: "dim" },
  { at: 3.1, until: 3.7, text: "just bootstrap" },
  { at: 3.9, text: "created .env, fill in tokens and model URLs" },
  { at: 4.1, text: "hooks installed: .githooks/pre-commit" },
  { at: 4.4, text: "Installed 38 packages in 1.21s", tone: "ok" },
  { at: 4.6, text: "added 412 packages, and audited 413 packages in 9s", tone: "ok" },
  { at: 4.8, text: "cargo fetch: dependencies downloaded" },
  { at: 5.0, text: "ready. Next a model, because the engine answers nothing without one:" },
  { at: 5.1, text: "  GPU:    just model       llama-server on CUDA", tone: "dim" },
  { at: 5.2, text: "  no GPU: just model-cpu   the same models on the processor, slowly", tone: "dim" },
  { at: 5.3, text: "  hosted: set SPARKY_MODEL__BASE_URL and SPARKY_MODEL__API_KEY in .env", tone: "dim" },
];

/** Scene: clone the repository and bootstrap it in a terminal. */
export const clone: Scene = {
  title: "Clone and bootstrap",
  length: 5.8,
  shots: [
    { t: 0, ...WHOLE_STAGE },
    { t: 0.4, ...WHOLE_STAGE },
    { t: 1.1, x: 640, y: 300, zoom: 1.35 },
    { t: 3.4, x: 640, y: 380, zoom: 1.35 },
    { t: 5.4, x: 700, y: 500, zoom: 1.2 },
  ],
  pointer: [POINTER_AT_REST],
  clicks: [],
  keys: [],
  // the first command is typed in the home folder, and cd moves us into the repository.
  view: (t) => <Terminal lines={LINES} t={t} dirOf={(index) => (index === 0 ? "~" : "~/SparkyAI")} />,
};
