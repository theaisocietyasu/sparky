import { Search, Wrench } from "lucide-react";
import { useState } from "react";
import { fetchTools, switchTool, type Tool } from "../../admin/client";
import { useAdminLoad } from "../../admin/useAdminLoad";
import Switch from "../../components/ui/Switch";
import { Alert, Badge, Card, Empty, Loading, PageHeader } from "./ui";

/** /admin/tools: every tool with an on and off switch, filtered by name or description. */
const Tools = () => {
  const { data: tools, error, change } = useAdminLoad(fetchTools);
  const [filter, setFilter] = useState("");
  const shown = tools?.filter((tool) => matches(tool, filter));
  const onCount = tools?.filter((tool) => tool.on).length ?? 0;
  return (
    <section aria-label="Tools">
      <PageHeader title="Tools" description={tools ? `${onCount} of ${tools.length} tools are offered to the model.` : "What the model may call."} />
      <Alert text={error} />
      <Card>
        <FilterBox text={filter} onChange={setFilter} />
        {!tools && !error && <Loading />}
        {shown?.length === 0 && <Empty icon={Wrench} title="No tool matches that filter." />}
        <ul className="divide-y divide-edge">
          {shown?.map((tool) => (
            <Row key={tool.name} tool={tool} onSwitch={(on) => change(switchTool(tool.name, on))} />
          ))}
        </ul>
      </Card>
    </section>
  );
};

const matches = (tool: Tool, filter: string) => {
  const words = filter.trim().toLowerCase();
  return tool.name.toLowerCase().includes(words) || tool.description.toLowerCase().includes(words);
};

const FilterBox = ({ text, onChange }: { text: string; onChange: (text: string) => void }) => (
  <div className="flex items-center gap-2 border-b border-edge px-4">
    <Search className="size-4 text-dim" />
    <label htmlFor="tool-search" className="sr-only">
      Filter tools
    </label>
    <input
      id="tool-search"
      value={text}
      onChange={(event) => onChange(event.target.value)}
      placeholder="Filter by name or description"
      className="h-11 flex-1 bg-transparent text-sm outline-none placeholder:text-dim"
    />
  </div>
);

const Row = ({ tool, onSwitch }: { tool: Tool; onSwitch: (on: boolean) => void }) => (
  <li className="flex items-start gap-4 px-4 py-3.5">
    <div className="min-w-0 flex-1">
      <p className="flex flex-wrap items-center gap-2">
        <span className="font-mono text-sm">{tool.name}</span>
        {tool.private && <Badge>direct messages only</Badge>}
      </p>
      <p className="mt-1 line-clamp-2 text-sm text-dim">{tool.description}</p>
    </div>
    <Switch on={tool.on} onChange={onSwitch} label={`Offer ${tool.name}`} />
  </li>
);

export default Tools;
