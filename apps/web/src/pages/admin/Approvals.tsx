import { ShieldCheck } from "lucide-react";
import { denyApproval, fetchApprovals } from "../../admin/client";
import { formatTime } from "../../admin/format";
import { useAdminLoad } from "../../admin/useAdminLoad";
import { Alert, Button, Card, Empty, Loading, PageHeader } from "./ui";

/** /admin/approvals: actions waiting on a student, with deny. */
const Approvals = () => {
  const { data: approvals, error, change } = useAdminLoad(fetchApprovals);
  return (
    <section aria-label="Approvals">
      <PageHeader title="Approvals" description="Actions Sparky holds until the student approves them. Deny one to cancel it." />
      <Alert text={error} />
      <Card>
        {!approvals && !error && <Loading rows={3} />}
        {approvals?.length === 0 && <Empty icon={ShieldCheck} title="Nothing is waiting." />}
        <ul className="divide-y divide-edge">
          {approvals?.map(({ token, tool, user_id: userId, expires_at: expiresAt }) => (
            <li key={token} className="flex items-center gap-4 px-4 py-3.5">
              <div className="min-w-0 flex-1">
                <p className="font-mono text-sm">{tool}</p>
                <p className="mt-0.5 text-xs text-dim">
                  for {userId}, expires {formatTime(expiresAt)}
                </p>
              </div>
              <Button kind="danger" onClick={() => change(denyApproval(token))} label={`Deny ${tool} for ${userId}`}>
                Deny
              </Button>
            </li>
          ))}
        </ul>
      </Card>
    </section>
  );
};

export default Approvals;
