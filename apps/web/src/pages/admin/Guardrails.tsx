import { ShieldCheck } from "lucide-react";
import type { ReactNode } from "react";
import { fetchGuardrails, fetchTraces, type Guardrails as Settings } from "../../admin/client";
import { describeGuardrail } from "../../admin/format";
import { useAdminLoad } from "../../admin/useAdminLoad";
import TraceTable from "./TraceTable";
import { Alert, Badge, Card, Empty, Loading, PageHeader } from "./ui";

/** /admin/guardrails: what Sparky refuses or hides, what needs a moderator, and recent requests it stopped. */
const Guardrails = () => {
  const { data: settings, error } = useAdminLoad(fetchGuardrails);
  return (
    <section aria-label="Guardrails">
      <PageHeader title="Guardrails" description="These come from sparky.toml and change with a redeploy." />
      <Alert text={error} />
      {!settings && !error && (
        <Card>
          <Loading rows={5} />
        </Card>
      )}
      {settings && (
        <div className="space-y-6">
          <Answers settings={settings} />
          <Actions settings={settings} />
          <RecentBlocks />
        </div>
      )}
    </section>
  );
};

const Answers = ({ settings }: { settings: Settings }) => {
  const { max_answer_chars: maxChars } = settings;
  return (
    <SettingsCard title="Answers">
      <Row label="Guardrail" hint="Checks every response before it is shown.">
        <OnOff on={settings.enabled} isGood={settings.enabled} />
      </Row>
      <Row label="Blocked phrases" hint="A response with one is replaced.">
        <Terms terms={settings.denied_phrases} empty="None" />
      </Row>
      <Row label="Hidden terms" hint={`Shown as ${settings.redaction}.`}>
        <Terms terms={settings.protected_terms} empty="None" />
      </Row>
      <Row label="Longest answer">
        <span className="tabular-nums">{maxChars ? `${maxChars.toLocaleString()} characters` : "No limit"}</span>
      </Row>
      <Row label="Shown when blocked">
        <p className="text-dim">{settings.replacement}</p>
      </Row>
    </SettingsCard>
  );
};

const Actions = ({ settings }: { settings: Settings }) => (
  <SettingsCard title="Actions">
    <Row label="Roles that can write" hint="Everyone else is refused.">
      <Terms terms={settings.write_roles} empty="Nobody" />
    </Row>
    <Row label="Needs confirmation from" hint="This risk and above waits for the student.">
      <span className="font-mono text-xs">{settings.confirm_from}</span>
    </Row>
    <Row label="Linked-account reads" hint="Tools read inside a student's own account.">
      <OnOff on={settings.allow_authenticated_reads} isGood={!settings.allow_authenticated_reads} />
    </Row>
  </SettingsCard>
);

const RecentBlocks = () => {
  const { data: traces, error } = useAdminLoad(fetchTraces);
  const stopped = traces?.filter((trace) => describeGuardrail(trace) !== null);
  return (
    <Card>
      <CardTitle>Recent blocks</CardTitle>
      {!stopped && !error && <Loading rows={2} />}
      {stopped?.length === 0 && <Empty icon={ShieldCheck} title="Nothing blocked lately." hint="Requests the guardrail stopped show here." />}
      {stopped && stopped.length > 0 && <TraceTable traces={stopped} />}
    </Card>
  );
};

const SettingsCard = ({ title, children }: { title: string; children: ReactNode }) => (
  <Card>
    <CardTitle>{title}</CardTitle>
    <dl className="divide-y divide-edge">{children}</dl>
  </Card>
);

const CardTitle = ({ children }: { children: string }) => (
  <h2 className="border-b border-edge px-4 py-3 text-sm font-semibold">{children}</h2>
);

/** One labelled setting. */
const Row = ({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) => (
  <div className="grid gap-1.5 px-4 py-3.5 sm:grid-cols-[14rem_1fr] sm:gap-4">
    <dt>
      <p className="text-sm font-medium">{label}</p>
      {hint && <p className="text-xs text-dim">{hint}</p>}
    </dt>
    <dd className="min-w-0 text-sm">{children}</dd>
  </div>
);

const OnOff = ({ on, isGood }: { on: boolean; isGood: boolean }) => <Badge tone={isGood ? "good" : "warn"}>{on ? "On" : "Off"}</Badge>;

/** A list of terms as chips, or a word for none. */
const Terms = ({ terms, empty }: { terms: string[]; empty: string }) => {
  if (terms.length === 0) return <p className="text-sm text-dim">{empty}</p>;
  return (
    <ul className="flex flex-wrap gap-1.5">
      {terms.map((term) => (
        <li key={term} className="rounded-md bg-sunk px-2 py-0.5 font-mono text-xs">
          {term}
        </li>
      ))}
    </ul>
  );
};

export default Guardrails;
