import { ArrowRight, ListChecks } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { type Change, fetchApprovals, fetchHistory, fetchTools, fetchTraces, type TraceSummary } from "../../admin/client";
import { describeChange, formatDuration, formatTime, summarizeTraces } from "../../admin/format";
import { useAdminLoad } from "../../admin/useAdminLoad";
import TraceTable from "./TraceTable";
import { Alert, Card, Empty, Loading, PageHeader } from "./ui";

/** What a figure shows until it is known. */
const UNKNOWN = "-";

/** How many of the newest requests and changes the overview shows. */
const RECENT = 6;

/** /admin: the state of Sparky at a glance, from the newest traces, the tools, approvals and changes. */
const Overview = () => {
  const traces = useAdminLoad(fetchTraces);
  const tools = useAdminLoad(fetchTools);
  const approvals = useAdminLoad(fetchApprovals);
  const history = useAdminLoad(fetchHistory);
  return (
    <section aria-label="Overview">
      <PageHeader title="Overview" description="Figures cover the newest requests the engine keeps traces for." />
      <Alert text={traces.error ?? tools.error ?? approvals.error ?? history.error} />
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <TraceStats traces={traces.data} />
        <Stat
          label="Tools on"
          value={tools.data ? `${tools.data.filter((tool) => tool.on).length} / ${tools.data.length}` : UNKNOWN}
          hint={approvals.data ? `${approvals.data.length} waiting for approval` : undefined}
          to="/admin/tools"
        />
      </div>
      <div className="mt-6 grid gap-6 lg:grid-cols-3">
        <div className="lg:col-span-2">
          <Section title="Recent requests" to="/admin/traces">
            {!traces.data && !traces.error && <Loading />}
            {traces.data?.length === 0 && <Empty icon={ListChecks} title="No traces yet." />}
            {traces.data && traces.data.length > 0 && <TraceTable traces={traces.data.slice(0, RECENT)} />}
          </Section>
        </div>
        <Section title="Recent changes" to="/admin/history">
          {!history.data && !history.error && <Loading rows={3} />}
          {history.data?.length === 0 && <p className="px-4 py-6 text-sm text-dim">No changes yet.</p>}
          {history.data && <Changes changes={history.data.slice(0, RECENT)} />}
        </Section>
      </div>
    </section>
  );
};

const TraceStats = ({ traces }: { traces: TraceSummary[] | null }) => {
  if (!traces) {
    return (
      <>
        <Stat label="Requests" value={UNKNOWN} to="/admin/traces" />
        <Stat label="Answered" value={UNKNOWN} hint="of finished requests" />
        <Stat label="Median time" value={UNKNOWN} />
      </>
    );
  }
  const { requests, users, answeredPercent, medianMs, tokens } = summarizeTraces(traces);
  return (
    <>
      <Stat label="Requests" value={requests} hint={`from ${users} ${users === 1 ? "person" : "people"}`} to="/admin/traces" />
      <Stat label="Answered" value={answeredPercent === null ? UNKNOWN : `${answeredPercent}%`} hint="of finished requests" />
      <Stat label="Median time" value={medianMs === null ? UNKNOWN : formatDuration(medianMs)} hint={`${tokens.toLocaleString()} tokens in all`} />
    </>
  );
};

const Stat = ({ label, value, hint, to }: { label: string; value: ReactNode; hint?: string; to?: string }) => {
  const content = (
    <>
      <p className="text-sm text-dim">{label}</p>
      <p className="mt-1.5 text-2xl font-semibold tabular-nums tracking-tight">{value}</p>
      {hint && <p className="mt-1 text-xs text-dim">{hint}</p>}
    </>
  );
  if (!to) return <Card className="p-4">{content}</Card>;
  return (
    <Link to={to} className="block rounded-xl border border-edge bg-raised p-4 transition-colors hover:border-dim">
      {content}
    </Link>
  );
};

const Section = ({ title, to, children }: { title: string; to: string; children: ReactNode }) => (
  <Card>
    <div className="flex items-center justify-between border-b border-edge px-4 py-3">
      <h2 className="text-sm font-semibold">{title}</h2>
      <Link to={to} className="inline-flex items-center gap-1 text-xs text-dim hover:text-fg">
        View all
        <ArrowRight className="size-3.5" />
      </Link>
    </div>
    {children}
  </Card>
);

const Changes = ({ changes }: { changes: Change[] }) => (
  <ol className="divide-y divide-edge">
    {changes.map((change) => (
      <li key={change.id} className="px-4 py-3">
        <p className="truncate text-sm">{describeChange(change)}</p>
        <p className="mt-0.5 text-xs text-dim">
          {formatTime(change.created_at)} by {change.actor}
        </p>
      </li>
    ))}
  </ol>
);

export default Overview;
