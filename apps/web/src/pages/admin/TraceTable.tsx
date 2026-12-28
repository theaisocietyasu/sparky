import { ExternalLink, ShieldX } from "lucide-react";
import { Link } from "react-router-dom";
import type { TraceSummary } from "../../admin/client";
import { describeGuardrail, formatDuration, formatTime } from "../../admin/format";
import { StatusBadge } from "./ui";

const HEAD = "px-4 py-2.5 font-medium";
const NUMBER = "px-4 py-3 text-right tabular-nums text-dim";
/** A column with no room on a phone. */
const WIDE_ONLY = "hidden sm:table-cell";

/** The trace table, shared by the overview and the Traces and Guardrails pages. */
const TraceTable = ({ traces }: { traces: TraceSummary[] }) => (
  <div className="overflow-x-auto">
    <table className="w-full text-sm">
      <thead className="border-b border-edge text-left text-xs text-dim">
        <tr>
          <th className={HEAD}>Request</th>
          <th className={HEAD}>Status</th>
          <th className={`${HEAD} ${WIDE_ONLY} text-right`}>Steps</th>
          <th className={`${HEAD} ${WIDE_ONLY} text-right`}>Tokens</th>
          <th className={`${HEAD} text-right`}>Time</th>
          <th className="w-10 py-2.5 pr-3">
            <span className="sr-only">Phoenix</span>
          </th>
        </tr>
      </thead>
      <tbody className="divide-y divide-edge">
        {traces.map((trace) => (
          <Row key={trace.request_id} trace={trace} />
        ))}
      </tbody>
    </table>
  </div>
);

const Row = ({ trace }: { trace: TraceSummary }) => {
  const guardrail = describeGuardrail(trace);
  return (
    <tr className="hover:bg-sunk/60">
      <td className="w-full max-w-0 px-4 py-3">
        <Link to={`/admin/traces/${encodeURIComponent(trace.request_id)}`} aria-label={`Open trace ${trace.request_id}`} className="block">
          <span className="block truncate font-medium">{trace.input || "(no text)"}</span>
          <span className="block truncate text-xs text-dim">
            {formatTime(trace.at)} by {trace.user_id}
          </span>
        </Link>
      </td>
      <td className="px-4 py-3">
        <span className="flex items-center gap-1.5">
          <StatusBadge status={trace.status} />
          {guardrail && (
            <span title={guardrail} aria-label={guardrail} className="text-warn">
              <ShieldX className="size-3.5" />
            </span>
          )}
        </span>
      </td>
      <td className={`${NUMBER} ${WIDE_ONLY}`}>{trace.steps}</td>
      <td className={`${NUMBER} ${WIDE_ONLY}`}>{trace.tokens.toLocaleString()}</td>
      <td className={`${NUMBER} whitespace-nowrap`}>{formatDuration(trace.duration_ms)}</td>
      <td className="py-3 pr-3">{trace.phoenix_url && <PhoenixLink url={trace.phoenix_url} requestId={trace.request_id} />}</td>
    </tr>
  );
};

const PhoenixLink = ({ url, requestId }: { url: string; requestId: string }) => (
  <a
    href={url}
    target="_blank"
    rel="noreferrer"
    aria-label={`Open trace ${requestId} in Phoenix`}
    title="Open in Phoenix"
    className="grid size-7 place-items-center rounded-md text-dim hover:bg-sunk hover:text-fg"
  >
    <ExternalLink className="size-3.5" />
  </a>
);

export default TraceTable;
