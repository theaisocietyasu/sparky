import { ListChecks } from "lucide-react";
import { fetchTraces } from "../../admin/client";
import { useAdminLoad } from "../../admin/useAdminLoad";
import TraceTable from "./TraceTable";
import { Alert, Card, Empty, Loading, PageHeader } from "./ui";

/** /admin/traces: the newest requests; each opens to its own page. */
const Traces = () => {
  const { data: traces, error } = useAdminLoad(fetchTraces);
  return (
    <section aria-label="Traces">
      <PageHeader title="Traces" description="The newest requests and what the agent did on each. Linked-account results are masked." />
      <Alert text={error} />
      <Card>
        {!traces && !error && <Loading rows={6} />}
        {traces?.length === 0 && <Empty icon={ListChecks} title="No traces yet." hint="A trace appears after the first question." />}
        {traces && traces.length > 0 && <TraceTable traces={traces} />}
      </Card>
    </section>
  );
};

export default Traces;
