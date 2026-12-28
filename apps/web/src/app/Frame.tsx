import { type LucideIcon, Menu, X } from "lucide-react";
import { type MouseEvent, type ReactNode, useState } from "react";
import { Link, NavLink } from "react-router-dom";
import Sparky from "../components/sparky/Sparky";
import { useCue } from "../components/sparky/cue";
import AccountMenu from "./AccountMenu";

/** One sidebar link. */
export type NavItem = { to: string; label: string; icon: LucideIcon; end?: boolean };

/** A titled group of sidebar links; a group with no title has no heading. */
export type NavGroup = { title?: string; items: NavItem[] };

/** The app page frame: a sidebar with the brand, actions, links and the account menu, and the page beside it. */
const Frame = ({
  label,
  badge,
  actions,
  groups,
  children,
}: {
  label: string;
  badge?: string;
  actions?: ReactNode;
  groups: NavGroup[];
  children: ReactNode;
}) => {
  const [isOpen, setIsOpen] = useState(false);
  const close = () => setIsOpen(false);
  const closeOnLink = (event: MouseEvent) => {
    if ((event.target as HTMLElement).closest("a")) close();
  };

  return (
    <div className="aura flex h-dvh text-fg">
      {isOpen && <button type="button" aria-label="Close the menu" onClick={close} className="fixed inset-0 z-30 bg-black/40 md:hidden" />}
      <aside
        onClick={closeOnLink}
        className={`fixed inset-y-0 left-0 z-40 flex w-64 flex-col border-r border-glass-edge bg-side/80 backdrop-blur-xl transition-transform md:static md:translate-x-0 ${
          isOpen ? "translate-x-0" : "-translate-x-full"
        }`}
      >
        <div className="flex h-14 items-center justify-between gap-2 px-4">
          <Brand badge={badge} />
          <button type="button" aria-label="Close the menu" onClick={close} className="grid size-8 place-items-center text-dim md:hidden">
            <X className="size-5" />
          </button>
        </div>
        {actions && <div className="px-3 pb-2">{actions}</div>}
        <Links groups={groups} label={label} />
        <AccountMenu />
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center gap-3 border-b border-glass-edge px-4 md:hidden">
          <button type="button" aria-label="Open the menu" onClick={() => setIsOpen(true)} className="text-dim">
            <Menu className="size-5" />
          </button>
          <Brand badge={badge} />
        </header>
        {children}
      </div>
    </div>
  );
};

/** The dragon and the name, linked to the landing page. The dragon hops when something good happens elsewhere on the page. */
const Brand = ({ badge }: { badge?: string }) => {
  const mood = useCue();
  return (
    <Link to="/" className="flex items-center gap-2 text-[15px] font-semibold tracking-tight">
      <Sparky mood={mood} className="h-6 w-auto" />
      Sparky
      {badge && <span className="rounded-md bg-sunk px-1.5 py-0.5 text-xs font-medium text-dim">{badge}</span>}
    </Link>
  );
};

const Links = ({ groups, label }: { groups: NavGroup[]; label: string }) => (
  <nav aria-label={label} className="flex-1 overflow-y-auto px-3 py-2">
    {groups.map((group, index) => (
      <div key={group.title ?? index} className="mb-4">
        {group.title && <p className="px-2 pb-1 text-xs font-medium text-dim">{group.title}</p>}
        <ul className="space-y-0.5">
          {group.items.map((item) => (
            <li key={item.to}>
              <SidebarLink item={item} />
            </li>
          ))}
        </ul>
      </div>
    ))}
  </nav>
);

const SidebarLink = ({ item }: { item: NavItem }) => (
  <NavLink
    to={item.to}
    end={item.end}
    className={({ isActive }) =>
      `flex h-9 items-center gap-2.5 rounded-lg px-2 text-sm transition-colors ${
        isActive ? "bg-sunk font-medium text-fg" : "text-dim hover:bg-sunk/70 hover:text-fg"
      }`
    }
  >
    <item.icon className="size-4 shrink-0" />
    {item.label}
  </NavLink>
);

export default Frame;
