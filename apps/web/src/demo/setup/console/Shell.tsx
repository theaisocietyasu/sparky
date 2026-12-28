import Caret from "../../Caret";
import { typed } from "../../timeline";
import { Prompt } from "../Terminal";
import { AT } from "./beats";

/** The shell before the console takes over the terminal. */
const Shell = ({ t }: { t: number }) => (
  <div className="h-full bg-[#16161a] p-6 font-mono text-[19px] leading-7 text-[#c9d1d9]">
    <p>
      <Prompt dir="~/SparkyAI" />
      {typed("just cli", t, AT.shell[0], AT.shell[1])}
      <Caret t={t} />
    </p>
  </div>
);

export default Shell;
