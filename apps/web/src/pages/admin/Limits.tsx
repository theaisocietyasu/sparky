import { fetchLimits } from "../../admin/client";
import { useAdminLoad } from "../../admin/useAdminLoad";
import { Alert, Card, Loading, PageHeader } from "./ui";

/** The limits in words, by the name the engine gives them. */
const LIMITS: Record<string, { label: string; hint?: string }> = {
  max_turns: { label: "Turns at once", hint: "Requests the engine runs at the same time." },
  model_slots: { label: "Model requests at once", hint: "0 is unlimited." },
  rate_limit_per_min: { label: "Requests per user per minute", hint: "0 is unlimited." },
  memory_max_per_user: { label: "Memories per user" },
  conversation_idle_days: { label: "Days an idle conversation is kept", hint: "0 keeps it." },
};

/** /admin/limits: the settings that bound load, read only. */
const Limits = () => {
  const { data: limits, error } = useAdminLoad(fetchLimits);
  return (
    <section aria-label="Limits">
      <PageHeader title="Limits" description="These come from sparky.toml and change with a redeploy." />
      <Alert text={error} />
      {!limits && !error && (
        <Card>
          <Loading rows={3} />
        </Card>
      )}
      {limits && (
        <dl className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {Object.entries(limits).map(([name, value]) => (
            <Limit key={name} name={name} value={value} />
          ))}
        </dl>
      )}
    </section>
  );
};

const Limit = ({ name, value }: { name: string; value: number }) => {
  const { label, hint } = LIMITS[name] ?? { label: name };
  return (
    <Card className="p-4">
      <dt className="text-sm text-dim">{label}</dt>
      <dd className="mt-1 text-2xl font-semibold tabular-nums">{value}</dd>
      {hint && <dd className="mt-1 text-xs text-dim">{hint}</dd>}
    </Card>
  );
};

export default Limits;
