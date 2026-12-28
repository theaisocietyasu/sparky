import { fetchNudgePrefs, saveNudgePrefs } from "../../account/client";
import { NUDGES } from "../../account/nudges";
import type { NudgeKind, NudgePrefs } from "../../account/types";
import Switch from "../../components/ui/Switch";
import { useLoad } from "../../engine/useLoad";
import Reminders from "./Reminders";
import { ErrorLine, Loading, Section } from "./ui";

const HOURS = Array.from({ length: 24 }, (_, hour) => hour);

/** Settings, Notifications: which check-ins Sparky sends, quiet hours, and the student's reminders. */
const Notifications = () => {
  const { data: prefs, error, setData: setPrefs, setError } = useLoad(fetchNudgePrefs, "Could not load your check-in settings.");

  // switch it on screen first, then tell the server. if the server says no, put the old value
  // back.
  const save = async (next: NudgePrefs) => {
    setPrefs(next);
    try {
      await saveNudgePrefs(next);
      setError(null);
    } catch {
      setPrefs(prefs);
      setError("Could not save that change.");
    }
  };

  return (
    <div className="space-y-10">
      <Section title="Notifications" hint="Sparky checks in on its own, here and in your Discord DMs. At most a few a day.">
        <ErrorLine text={error} />
        {!prefs && !error && <Loading className="h-40 rounded-2xl" />}
        {prefs && (
          <>
            <CheckIns off={prefs.off} onChange={(off) => save({ ...prefs, off })} />
            <QuietHours prefs={prefs} onChange={save} />
          </>
        )}
      </Section>
      <Reminders />
    </div>
  );
};

const CheckIns = ({ off, onChange }: { off: NudgeKind[]; onChange: (off: NudgeKind[]) => void }) => {
  const flip = (kind: NudgeKind, on: boolean) => onChange(on ? off.filter((other) => other !== kind) : [...off, kind]);
  return (
    <ul aria-label="Check-ins" className="glass mt-6 divide-y divide-edge overflow-hidden rounded-2xl">
      {NUDGES.map(({ kind, label, detail }) => (
        <li key={kind} className="flex items-center gap-4 px-4 py-3.5">
          <div className="min-w-0 flex-1">
            <p className="text-[15px]">{label}</p>
            <p className="mt-0.5 text-xs text-dim">{detail}</p>
          </div>
          <Switch on={!off.includes(kind)} onChange={(on) => flip(kind, on)} label={label} color="bg-kin" />
        </li>
      ))}
    </ul>
  );
};

const QuietHours = ({ prefs, onChange }: { prefs: NudgePrefs; onChange: (prefs: NudgePrefs) => void }) => (
  <div className="glass mt-4 flex flex-wrap items-center gap-3 rounded-2xl px-4 py-3.5 text-[15px]">
    <span className="flex-1">Quiet hours</span>
    <HourPicker id="quiet-start" label="Quiet from" hour={prefs.quiet_start} onChange={(hour) => onChange({ ...prefs, quiet_start: hour })} />
    <span className="text-sm text-dim">to</span>
    <HourPicker id="quiet-end" label="Quiet until" hour={prefs.quiet_end} onChange={(hour) => onChange({ ...prefs, quiet_end: hour })} />
  </div>
);

const HourPicker = ({ id, label, hour, onChange }: { id: string; label: string; hour: number; onChange: (hour: number) => void }) => (
  <>
    <label className="sr-only" htmlFor={id}>
      {label}
    </label>
    <select
      id={id}
      value={hour}
      onChange={(event) => onChange(Number(event.target.value))}
      className="rounded-lg border border-edge bg-transparent px-2 py-1 text-sm"
    >
      {HOURS.map((option) => (
        <option key={option} value={option}>
          {formatHour(option)}
        </option>
      ))}
    </select>
  </>
);

/** An hour of the day as a clock reads it. */
const formatHour = (hour: number) => new Date(2000, 0, 1, hour).toLocaleTimeString(undefined, { hour: "numeric" });

export default Notifications;
