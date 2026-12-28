import type { ReactNode } from "react";
import Composer from "./Composer";
import { HashIcon, ThreadIcon } from "./icons";
import type { Author } from "./people";
import Sidebar, { type Server } from "./Sidebar";

/** A thread open beside the channel, and how wide it is right now. */
type OpenThread = { name: string; body: ReactNode; width: number };

/** The server the landing page demo runs in. */
const STUDENTS: Server = { name: "Sun Devil Students", badge: "ASU", className: "bg-shu text-kin" };

/** A Discord client on one channel or direct message, with an optional thread open beside it. */
const Window = ({
  channel,
  topic,
  me,
  messages,
  composer,
  thread,
  server = STUDENTS,
  dm,
}: {
  server?: Server;
  /** Who the direct message is with, unset in a server channel. */
  dm?: Author;
  channel: string;
  topic: string;
  me: Author;
  messages: ReactNode;
  composer: ReactNode;
  thread?: OpenThread;
}) => (
  <div className="flex h-full w-full overflow-hidden rounded-xl bg-[#313338] font-sans text-base text-[#dbdee1] shadow-[0_40px_80px_-30px_rgba(0,0,0,0.6)] ring-1 ring-black/40">
    <Sidebar channel={channel} me={me} server={server} dm={dm} />
    <main className="flex min-w-0 flex-1 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-2 border-b border-[#1f2023] px-4">
        {dm ? <span className="text-2xl leading-none text-[#80848e]">@</span> : <HashIcon className="h-6 w-6 text-[#80848e]" />}
        <span className="shrink-0 whitespace-nowrap font-semibold text-[#f2f3f5]">{channel}</span>
        <span className="mx-2 h-6 w-px bg-[#3f4147]" />
        <span className="truncate text-sm text-[#949ba4]">{topic}</span>
      </header>
      <div className="flex min-h-0 flex-1 flex-col justify-end overflow-hidden pb-4">{messages}</div>
      {composer}
    </main>
    {thread && <ThreadPanel thread={thread} />}
  </div>
);

const ThreadPanel = ({ thread }: { thread: OpenThread }) => (
  <section className="flex shrink-0 flex-col overflow-hidden border-l border-[#1f2023] bg-[#313338]" style={{ width: thread.width }}>
    <header className="flex h-12 shrink-0 items-center gap-2 border-b border-[#1f2023] px-4">
      <ThreadIcon className="h-5 w-5 shrink-0 text-[#80848e]" />
      <span className="truncate font-semibold text-[#f2f3f5]">{thread.name}</span>
      <span className="ml-auto text-xl leading-none text-[#b5bac1]">&times;</span>
    </header>
    <div className="flex min-h-0 flex-1 flex-col justify-end overflow-hidden pb-4">{thread.body}</div>
    <Composer placeholder={`Message ${thread.name}`} />
  </section>
);

export default Window;
