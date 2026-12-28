import { AlarmClock, X } from "lucide-react";
import { cancelReminder, fetchReminders } from "../../account/client";
import type { Reminder } from "../../account/types";
import { useLoad } from "../../engine/useLoad";
import { Empty, ErrorLine, Loading } from "./ui";

/** Settings, Reminders: what Sparky will remind the student of, with cancel per item. */
const Reminders = () => {
  const { data: reminders, error, reload, setError } = useLoad(fetchReminders, "Could not load your reminders.");

  const cancel = async (id: string) => {
    try {
      await cancelReminder(id);
    } catch {
      setError("Could not cancel that reminder.");
    }
    reload();
  };

  return (
    <section aria-labelledby="reminders-title">
      <h3 id="reminders-title" className="text-base font-semibold tracking-tight">
        Reminders
      </h3>
      <p className="mt-1 text-sm text-dim">Ask Sparky in a chat, for example: remind me to submit the lab at 9pm. It messages you on Discord and here.</p>
      <ErrorLine text={error} />
      {!reminders && !error && <Loading className="h-16 rounded-2xl" />}
      {reminders?.length === 0 && <Empty title="No reminders set" />}
      {reminders && reminders.length > 0 && (
        <ul aria-label="Reminders" className="glass mt-6 divide-y divide-edge overflow-hidden rounded-2xl">
          {reminders.map((reminder) => (
            <Row key={reminder.id} reminder={reminder} onCancel={() => cancel(reminder.id)} />
          ))}
        </ul>
      )}
    </section>
  );
};

const Row = ({ reminder, onCancel }: { reminder: Reminder; onCancel: () => void }) => (
  <li className="flex items-center gap-4 px-4 py-3.5">
    <AlarmClock className="size-4 shrink-0 text-dim" />
    <div className="min-w-0 flex-1">
      <p className="text-[15px]">{reminder.text}</p>
      <p className="mt-0.5 text-xs text-dim">
        {formatDue(reminder.due_at)}
        {reminder.repeat !== "once" && `, repeats ${reminder.repeat}`}
      </p>
    </div>
    <button
      type="button"
      onClick={onCancel}
      aria-label={`Cancel reminder ${reminder.text}`}
      className="grid size-8 shrink-0 place-items-center rounded-lg text-dim hover:bg-sunk hover:text-bad"
    >
      <X className="size-4" />
    </button>
  </li>
);

/** A reminder time in the reader's own words. */
const formatDue = (iso: string) =>
  new Date(iso).toLocaleString(undefined, { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

export default Reminders;
