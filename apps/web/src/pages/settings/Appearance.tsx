import { Check, type LucideIcon, Moon, Sun } from "lucide-react";
import { type Theme, useTheme } from "../../app/useTheme";
import { Section } from "./ui";

const THEMES: { theme: Theme; label: string; icon: LucideIcon }[] = [
  { theme: "light", label: "Light", icon: Sun },
  { theme: "dark", label: "Dark", icon: Moon },
];

/** Settings, Appearance: the app theme. */
const Appearance = () => {
  const { theme: current, choose } = useTheme();
  return (
    <Section title="Appearance">
      <div role="radiogroup" aria-label="Theme" className="mt-6 grid gap-3 sm:grid-cols-2">
        {THEMES.map(({ theme, label, icon: Icon }) => {
          const isChosen = theme === current;
          return (
            <button
              key={theme}
              type="button"
              role="radio"
              aria-checked={isChosen}
              onClick={() => choose(theme)}
              className={`glass flex h-16 items-center gap-3 rounded-2xl px-4 text-left transition ${isChosen ? "ring-2 ring-accent" : "hover:bg-sunk/40"}`}
            >
              <Icon className="size-5 text-dim" />
              <span className="flex-1 text-sm font-medium">{label}</span>
              {isChosen && <Check className="size-4 text-accent" />}
            </button>
          );
        })}
      </div>
    </Section>
  );
};

export default Appearance;
