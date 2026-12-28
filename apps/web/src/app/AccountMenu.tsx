import { ChevronsUpDown, LayoutDashboard, LogOut, Moon, Settings, Sun } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { EASE, useStill } from "./motion";
import { useDismiss } from "./useDismiss";
import { initialOf, isModerator, useMe } from "./useMe";
import { useTheme } from "./useTheme";

const ITEM = "flex h-9 w-full items-center gap-2.5 rounded-lg px-2.5 text-sm text-fg hover:bg-sunk";
const ICON = "size-4 text-dim";

/** The profile button and its menu: settings, admin, theme and sign out. compact shows the avatar alone and opens downward. */
const AccountMenu = ({ compact = false }: { compact?: boolean }) => {
  const [isOpen, setIsOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const close = useCallback(() => setIsOpen(false), []);
  useDismiss(box, isOpen, close);

  const Trigger = compact ? AvatarButton : NameButton;
  return (
    <div ref={box} className={compact ? "relative" : "relative p-3"}>
      <AnimatePresence>{isOpen && <Menu compact={compact} onClose={close} />}</AnimatePresence>
      <Trigger isOpen={isOpen} onClick={() => setIsOpen(!isOpen)} />
    </div>
  );
};

const Menu = ({ compact, onClose }: { compact: boolean; onClose: () => void }) => {
  const { me, signOut } = useMe();
  const { theme, toggle } = useTheme();
  const still = useStill();
  // the compact one hangs under the bar and drops down, the other sits over its button and comes up.
  const side = compact ? -1 : 1;
  const ThemeIcon = theme === "dark" ? Sun : Moon;
  return (
    <motion.div
      role="menu"
      aria-label="Account"
      initial={still ? false : { opacity: 0, y: 6 * side, scale: 0.96 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={still ? undefined : { opacity: 0, y: 4 * side, scale: 0.96 }}
      transition={{ duration: 0.16, ease: EASE }}
      className={
        compact
          ? "glass absolute right-0 top-full z-50 mt-2 w-56 origin-top-right rounded-2xl p-1.5 shadow-xl shadow-black/10"
          : "glass absolute inset-x-3 bottom-full mb-1 origin-bottom rounded-xl p-1.5"
      }
    >
      <Link role="menuitem" to="/settings" onClick={onClose} className={ITEM}>
        <Settings className={ICON} />
        Settings
      </Link>
      {isModerator(me) && (
        <Link role="menuitem" to="/admin" onClick={onClose} className={ITEM}>
          <LayoutDashboard className={ICON} />
          Admin
        </Link>
      )}
      <button role="menuitem" type="button" onClick={toggle} className={ITEM}>
        <ThemeIcon className={ICON} />
        {theme === "dark" ? "Light theme" : "Dark theme"}
      </button>
      <div className="my-1 border-t border-edge" />
      <button role="menuitem" type="button" onClick={signOut} className={ITEM}>
        <LogOut className={ICON} />
        Sign out
      </button>
    </motion.div>
  );
};

type TriggerProps = { isOpen: boolean; onClick: () => void };

const AvatarButton = ({ isOpen, onClick }: TriggerProps) => {
  const { me } = useMe();
  const still = useStill();
  return (
    <motion.button
      type="button"
      onClick={onClick}
      aria-haspopup="menu"
      aria-expanded={isOpen}
      aria-label="Account menu"
      whileTap={still ? undefined : { scale: 0.92 }}
      className="grid size-9 place-items-center rounded-full bg-accent text-sm font-semibold text-accent-fg ring-2 ring-transparent transition-shadow hover:ring-accent/25"
    >
      {initialOf(me)}
    </motion.button>
  );
};

const NameButton = ({ isOpen, onClick }: TriggerProps) => {
  const { me } = useMe();
  return (
    <button
      type="button"
      onClick={onClick}
      aria-haspopup="menu"
      aria-expanded={isOpen}
      aria-label="Account menu"
      className="flex h-11 w-full items-center gap-2.5 rounded-xl px-2 text-left transition-colors hover:bg-sunk/70"
    >
      <span aria-hidden className="grid size-8 shrink-0 place-items-center rounded-full bg-accent text-sm font-semibold text-accent-fg">
        {initialOf(me)}
      </span>
      <span className="min-w-0 flex-1 truncate text-sm font-medium">{me.name}</span>
      <ChevronsUpDown className="size-4 shrink-0 text-dim" />
    </button>
  );
};

export default AccountMenu;
