import { CalendarDays, Check } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { fetchCanvasLinked, removeCanvasLink, saveCanvasLink } from "../../account/client";
import { EngineError, hasStatus } from "../../engine/request";
import { ErrorLine, Section } from "./ui";

type Status = "loading" | "linked" | "unlinked" | "off" | "error";

/** Settings, Connected accounts: the Canvas calendar feed. */
const Accounts = () => (
  <Section title="Connected accounts" hint="Accounts Sparky can read for you.">
    <Canvas />
  </Section>
);

const Canvas = () => {
  const [status, setStatus] = useState<Status>("loading");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const isLinked = status === "linked";

  useEffect(() => {
    fetchCanvasLinked()
      .then((linked) => setStatus(linked ? "linked" : "unlinked"))
      .catch((error: unknown) => setStatus(hasStatus(error, 503) ? "off" : "error"));
  }, []);

  /** Runs one change of the link and says why when it fails. Returns whether it worked. */
  const change = async (request: () => Promise<unknown>, next: Status, describe: (error: unknown) => string) => {
    setBusy(true);
    setError(null);
    try {
      await request();
      setStatus(next);
      return true;
    } catch (error) {
      setError(describe(error));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const save = (link: string) => change(() => saveCanvasLink(link), "linked", describeSaveError);
  const remove = () => change(removeCanvasLink, "unlinked", () => "Could not remove the link.");

  return (
    <section aria-label="Canvas" className="glass mt-6 rounded-2xl p-5">
      <div className="flex items-start gap-3">
        <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-sunk">
          <CalendarDays className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="font-medium">Canvas</h2>
            {isLinked && <LinkedBadge />}
          </div>
          <p className="mt-1 text-sm text-dim">Due dates and course events from your Canvas calendar feed. No grades.</p>
        </div>
        {isLinked && (
          <button type="button" onClick={remove} disabled={busy} className="h-9 rounded-lg border border-edge px-3 text-sm hover:bg-sunk disabled:opacity-50">
            Remove
          </button>
        )}
      </div>

      {status === "loading" && <div aria-hidden className="mt-4 h-9 animate-pulse rounded-lg bg-sunk" />}
      {status === "off" && <p className="mt-4 text-sm text-dim">Canvas is not on for this Sparky.</p>}
      {status === "error" && <ErrorLine text="Could not check your Canvas link." />}
      {(status === "unlinked" || isLinked) && (
        <LinkForm
          label={isLinked ? "Replace the link" : "In Canvas, open Calendar, then Calendar Feed, and paste the link"}
          busy={busy}
          onSave={save}
        />
      )}
      <ErrorLine text={error} />
    </section>
  );
};

/** The engine says itself what is wrong with a link it does not take. */
const describeSaveError = (error: unknown) =>
  error instanceof EngineError && error.status === 422 ? error.message : "Could not save the link.";

const LinkedBadge = () => (
  <span className="inline-flex items-center gap-1 rounded-md bg-good/15 px-1.5 py-0.5 text-xs font-medium text-good">
    <Check className="size-3" />
    Linked
  </span>
);

const LinkForm = ({ label, busy, onSave }: { label: string; busy: boolean; onSave: (link: string) => Promise<boolean> }) => {
  const [text, setText] = useState("");
  const link = text.trim();

  const onSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (!link || busy) return;
    if (await onSave(link)) setText("");
  };

  return (
    <form onSubmit={onSubmit} className="mt-4">
      <label htmlFor="canvas-link" className="text-sm text-dim">
        {label}
      </label>
      <div className="mt-2 flex gap-2">
        <input
          id="canvas-link"
          type="url"
          value={text}
          onChange={(event) => setText(event.target.value)}
          placeholder="https://canvas.asu.edu/feeds/calendars/user_....ics"
          autoComplete="off"
          className="h-9 min-w-0 flex-1 rounded-lg border border-edge bg-raised/60 px-3 text-sm outline-none focus:border-accent"
        />
        <button
          type="submit"
          disabled={busy || !link}
          className="h-9 rounded-lg bg-accent px-3 text-sm font-medium text-accent-fg hover:opacity-90 disabled:opacity-50"
        >
          Save
        </button>
      </div>
    </form>
  );
};

export default Accounts;
