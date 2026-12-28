/** The task the developer runs from the command line. */
export const TASK = "sandbox-images";

/** What the developer searches the engine log for. */
export const SEARCH = "mcp";

/** When each beat of the console scene happens. A pair is from when until when something is typed or pressed. */
export const AT = {
  shell: [0.3, 1.0],
  console: 1.4,
  colon: 2.2,
  command: [2.35, 3.6],
  run: 3.8,
  indexed: 4.5,
  exited: 4.8,
  climb: 5.2,
  engine: 6.3,
  engineUp: 8.2,
  slash: 8.5,
  search: [8.6, 8.9],
  hit: 9.1,
  discordSelected: 9.9,
  discord: 10.2,
  discordUp: 11.0,
  webSelected: 11.4,
  web: 11.7,
  webUp: 12.4,
};
