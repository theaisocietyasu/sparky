import { WHOLE_STAGE, type Scene } from "../../timeline";
import CampusDiscord from "../CampusDiscord";
import { POINTER_AT_REST } from "../camera";

/** Scene: a student mentions the deployed bot and it answers in a thread. */
export const discord: Scene = {
  title: "Live on your campus Discord",
  length: 11.6,
  shots: [
    { t: 0, ...WHOLE_STAGE },
    { t: 1.2, ...WHOLE_STAGE },
    { t: 2.0, x: 1220, y: 600, zoom: 1.35 },
    { t: 9.4, x: 1220, y: 600, zoom: 1.35 },
    { t: 10.8, ...WHOLE_STAGE },
  ],
  pointer: [
    POINTER_AT_REST,
    { ...POINTER_AT_REST, t: 2.0 },
    { t: 9.8, x: 1290, y: 832, zoom: 1 },
  ],
  clicks: [],
  keys: [],
  view: (t) => <CampusDiscord t={t} />,
};
