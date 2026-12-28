import { History as HistoryIcon, RotateCcw, ScrollText, Wrench } from "lucide-react";
import { type Change, fetchHistory, rollBack } from "../../admin/client";
import { describeChange, formatTime } from "../../admin/format";
import { useAdminLoad } from "../../admin/useAdminLoad";
import { Alert, Button, Card, Empty, Loading, PageHeader } from "./ui";

/** /admin/history: every admin change, newest first, with rollback. */
const History = () => {
  const { data: changes, error, change } = useAdminLoad(fetchHistory);
  return (
    <section aria-label="History">
      <PageHeader title="History" description="Every change a moderator made. Roll back to any of them." />
      <Alert text={error} />
      <Card>
        {!changes && !error && <Loading />}
        {changes?.length === 0 && <Empty icon={HistoryIcon} title="No changes yet." />}
        <ol className="divide-y divide-edge">
          {changes?.map((recorded) => (
            <Row key={recorded.id} change={recorded} onRollBack={() => change(rollBack(recorded.id))} />
          ))}
        </ol>
      </Card>
    </section>
  );
};

const Row = ({ change, onRollBack }: { change: Change; onRollBack: () => void }) => {
  const Icon = change.kind === "tool" ? Wrench : ScrollText;
  return (
    <li className="flex items-center gap-4 px-4 py-3.5">
      <span className="grid size-8 shrink-0 place-items-center rounded-lg bg-sunk text-dim">
        <Icon className="size-4" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm">{describeChange(change)}</p>
        <p className="mt-0.5 text-xs text-dim">
          {formatTime(change.created_at)} by {change.actor}
        </p>
      </div>
      <Button kind="secondary" onClick={onRollBack} label={`Roll back to change ${change.id}`}>
        <RotateCcw className="size-3.5" />
        Roll back
      </Button>
    </li>
  );
};

export default History;
