import { useState } from "react";
import { fetchInstructions, saveInstructions } from "../../admin/client";
import { useAdminLoad } from "../../admin/useAdminLoad";
import { Alert, Badge, Button, Card, Loading, PageHeader } from "./ui";

/** /admin/instructions: the system instructions editor with save and reset. */
const Instructions = () => {
  const { data: instructions, error, change } = useAdminLoad(fetchInstructions);
  // null = nothing typed yet, so the page shows what the engine has.
  const [draft, setDraft] = useState<string | null>(null);
  const text = draft ?? instructions?.text ?? "";
  const isTooLong = instructions ? text.length > instructions.max_chars : false;
  const save = (next: string | null) => change(saveInstructions(next).then(() => setDraft(null)));

  const actions = instructions && (
    <>
      <Button kind="secondary" disabled={!instructions.changed} onClick={() => save(null)}>
        Use the configured instructions
      </Button>
      <Button kind="primary" disabled={draft === null || isTooLong} onClick={() => save(text)}>
        Save
      </Button>
    </>
  );

  return (
    <section aria-label="Instructions">
      <PageHeader title="Instructions" description="The system instructions every turn starts with." actions={actions} />
      <Alert text={error} />
      <Card>
        {!instructions && !error && <Loading rows={6} />}
        {instructions && (
          <>
            <div className="flex items-center justify-between border-b border-edge px-4 py-2.5 text-sm">
              {instructions.changed ? <Badge tone="warn">Changed by a moderator</Badge> : <Badge>Configured in sparky.toml</Badge>}
              {draft !== null && <span className="text-xs text-dim">Unsaved changes</span>}
            </div>
            <label htmlFor="instructions" className="sr-only">
              Instructions
            </label>
            <textarea
              id="instructions"
              value={text}
              onChange={(event) => setDraft(event.target.value)}
              rows={18}
              className="block w-full resize-y bg-transparent p-4 font-mono text-[13px] leading-relaxed outline-none"
            />
            <p className={`border-t border-edge px-4 py-2 text-right text-xs tabular-nums ${isTooLong ? "text-bad" : "text-dim"}`}>
              {text.length} / {instructions.max_chars} characters
            </p>
          </>
        )}
      </Card>
    </section>
  );
};

export default Instructions;
