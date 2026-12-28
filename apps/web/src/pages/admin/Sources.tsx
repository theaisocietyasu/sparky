import { Database } from "lucide-react";
import { fetchSources, type Source } from "../../admin/client";
import { useAdminLoad } from "../../admin/useAdminLoad";
import { Alert, Card, Empty, Loading, PageHeader } from "./ui";

/** /admin/sources: the live query sources Platform publishes, read only. */
const Sources = () => {
  const { data: sources, error } = useAdminLoad(fetchSources);
  return (
    <section aria-label="Sources">
      <PageHeader title="Sources" description="Live sources Platform search can name. Stored pages are managed on the Platform dashboard." />
      <Alert text={error} />
      <Card className="overflow-x-auto">
        {!sources && !error && <Loading />}
        {sources?.length === 0 && <Empty icon={Database} title="Platform publishes no live sources." />}
        {sources && sources.length > 0 && <SourceTable sources={sources} />}
      </Card>
    </section>
  );
};

const SourceTable = ({ sources }: { sources: Source[] }) => (
  <table className="w-full text-sm">
    <thead className="border-b border-edge text-left text-xs text-dim">
      <tr>
        <th className="px-4 py-2.5 font-medium">Source</th>
        <th className="px-4 py-2.5 font-medium">Parameters</th>
        <th className="px-4 py-2.5 font-medium">Answers</th>
      </tr>
    </thead>
    <tbody className="divide-y divide-edge">
      {sources.map((source) => (
        <tr key={source.key}>
          <td className="px-4 py-3 font-mono">{source.key}</td>
          <td className="px-4 py-3 text-dim">{describeParams(source)}</td>
          <td className="px-4 py-3 text-dim">{source.description}</td>
        </tr>
      ))}
    </tbody>
  </table>
);

/** The parameters of a source, a star on each one it needs. */
const describeParams = ({ params }: Source) => {
  if (params.length === 0) return "no parameters";
  return params.map((param) => (param.required ? `${param.name}*` : param.name)).join(", ");
};

export default Sources;
