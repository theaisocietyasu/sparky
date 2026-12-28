/** How many times per second the caret goes on or off. */
const BLINKS_PER_SEC = 2.2;

/** A blinking caret, a terminal block unless className sizes it. */
const Caret = ({ t, className = "h-6 w-2.5 translate-y-1 bg-[#c9d1d9]" }: { t: number; className?: string }) => {
  const isOn = Math.floor(t * BLINKS_PER_SEC) % 2 === 0;
  return <span className={`inline-block ${className} ${isOn ? "" : "opacity-0"}`} />;
};

export default Caret;
