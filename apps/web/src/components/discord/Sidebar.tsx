import type { ReactNode } from "react";
import Avatar, { AppBadge } from "./Avatar";
import { DiscordIcon, HashIcon } from "./icons";
import { PEOPLE, type Author } from "./people";

/** A Discord server: its name and the badge on its icon. */
export type Server = { name: string; badge: string; className: string };

/** Channels in the sidebar; the active one is highlighted. */
const CHANNELS = ["welcome", "general", "ask-sparky", "cs-majors", "housing"];

/** Friends listed above the bot in the direct message list. */
const FRIENDS: Author[] = [PEOPLE.devon, PEOPLE.sam];

/** The server rail, channel list or direct messages, and user panel of a Discord client. */
const Sidebar = ({ channel, me, server, dm }: { channel: string; me: Author; server: Server; dm?: Author }) => (
  <>
    <ServerRail server={server} isDm={dm !== undefined} />
    <aside className="flex w-[240px] shrink-0 flex-col bg-[#2b2d31]">
      {dm ? <DirectMessages open={dm} /> : <Channels server={server} open={channel} />}
      <UserPanel me={me} />
    </aside>
  </>
);

const ServerRail = ({ server, isDm }: { server: Server; isDm: boolean }) => (
  <nav className="flex w-[72px] shrink-0 flex-col items-center gap-2 bg-[#1e1f22] pt-3">
    <span className="relative flex h-12 w-12 items-center justify-center rounded-2xl bg-[#5865f2] text-white">
      {isDm && <OpenMark />}
      <DiscordIcon />
    </span>
    <span className="h-0.5 w-8 rounded bg-[#35363c]" />
    <span className={`relative flex h-12 w-12 items-center justify-center rounded-2xl font-serif text-sm font-bold ${server.className}`}>
      {!isDm && <OpenMark />}
      {server.badge}
    </span>
    <span className="h-12 w-12 rounded-full bg-[#313338]" />
    <span className="h-12 w-12 rounded-full bg-[#313338]" />
  </nav>
);

/** The white bar beside what is open. */
const OpenMark = () => <span className="absolute -left-3 h-10 w-1 rounded-r bg-white" />;

/** The channels of a server, with the open one highlighted. */
const Channels = ({ server, open }: { server: Server; open: string }) => (
  <>
    <p className="flex h-12 items-center border-b border-[#1f2023] px-4 font-semibold text-[#f2f3f5]">{server.name}</p>
    <List title="Text channels">
      {CHANNELS.map((channel) => (
        <p key={channel} className={`flex h-8 items-center gap-1.5 rounded px-2 ${rowColor(channel === open)}`}>
          <HashIcon className="h-5 w-5 opacity-70" />
          {channel}
        </p>
      ))}
    </List>
  </>
);

/** The direct message list, with the open conversation highlighted. */
const DirectMessages = ({ open }: { open: Author }) => (
  <>
    <p className="flex h-12 items-center border-b border-[#1f2023] px-4">
      <span className="w-full rounded bg-[#1e1f22] px-2 py-1 text-sm text-[#949ba4]">Find or start a conversation</span>
    </p>
    <List title="Direct messages">
      {[open, ...FRIENDS].map((author) => (
        <p key={author.name} className={`flex h-11 items-center gap-3 rounded px-2 ${rowColor(author === open)}`}>
          <Avatar author={author} size={32} />
          <span className="font-medium">{author.name}</span>
          {author.bot && <AppBadge />}
        </p>
      ))}
    </List>
  </>
);

const List = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="flex-1 px-2 pt-4">
    <p className="mb-1 px-2 text-xs font-semibold uppercase tracking-wide text-[#949ba4]">{title}</p>
    {children}
  </div>
);

const rowColor = (isOpen: boolean) => (isOpen ? "bg-[#404249] text-white" : "text-[#949ba4]");

const UserPanel = ({ me }: { me: Author }) => (
  <div className="flex h-[52px] items-center gap-2 bg-[#232428] px-2">
    <Avatar author={me} size={32} />
    <div className="leading-tight">
      <p className="text-sm font-semibold text-[#f2f3f5]">{me.name}</p>
      <p className="text-xs text-[#949ba4]">Online</p>
    </div>
  </div>
);

export default Sidebar;
