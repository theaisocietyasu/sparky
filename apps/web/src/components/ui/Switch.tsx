/** An on and off switch. color is what it turns to when it is on. */
const Switch = ({
  on,
  onChange,
  label,
  color = "bg-good",
}: {
  on: boolean;
  onChange: (on: boolean) => void;
  label: string;
  color?: "bg-good" | "bg-kin";
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={on}
    aria-label={label}
    onClick={() => onChange(!on)}
    className={`relative h-5 w-9 shrink-0 rounded-full transition-colors ${on ? color : "bg-edge"}`}
  >
    <span className={`absolute left-0.5 top-0.5 size-4 rounded-full bg-white shadow-sm transition-transform ${on ? "translate-x-4" : ""}`} />
  </button>
);

export default Switch;
