import { Trash2 } from "lucide-react";

/** Forgets one memory. It shows fully only while its row is pointed at. */
const ForgetButton = ({ number, onForget }: { number: number; onForget: (number: number) => void }) => (
  <button
    type="button"
    onClick={() => onForget(number)}
    aria-label={`Forget memory ${number}`}
    className="grid size-8 shrink-0 place-items-center rounded-lg text-dim opacity-60 transition hover:bg-sunk hover:text-bad group-hover:opacity-100 focus-visible:opacity-100"
  >
    <Trash2 className="size-4" />
  </button>
);

export default ForgetButton;
