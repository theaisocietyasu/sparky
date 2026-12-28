import { LogOut } from "lucide-react";
import { Link } from "react-router-dom";
import { fetchMemories } from "../../account/client";
import type { Memory } from "../../account/types";
import { initialOf, useMe } from "../../app/useMe";
import { useLoad } from "../../engine/useLoad";
import { Section } from "./ui";

/** Settings, Profile: who is signed in, the facts Sparky knows about them, and sign out. */
const Profile = () => {
  const { me, signOut } = useMe();
  return (
    <Section title="Profile">
      <div className="glass mt-6 flex items-center gap-4 rounded-2xl p-5">
        <span aria-hidden className="grid size-12 shrink-0 place-items-center rounded-full bg-accent text-lg font-semibold text-accent-fg">
          {initialOf(me)}
        </span>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{me.name}</p>
          <p className="text-sm text-dim">Signed in with Discord</p>
        </div>
        <button type="button" onClick={signOut} className="inline-flex h-9 items-center gap-2 rounded-lg border border-edge px-3 text-sm hover:bg-sunk">
          <LogOut className="size-4" />
          Sign out
        </button>
      </div>
      <AboutYou />
    </Section>
  );
};

const AboutYou = () => {
  const { data: memories, error } = useLoad(fetchMemories, "Could not load your memories.");
  // this card is only a preview of the memories page, so a failed load just reads as nothing yet.
  const isLoading = !memories && !error;
  const facts = (memories ?? []).filter((memory) => memory.kind === "fact");
  return (
    <div className="glass mt-4 rounded-2xl p-5">
      <div className="flex items-baseline justify-between gap-4">
        <h3 className="font-medium">About you</h3>
        <Link to="/settings/memories" className="text-sm text-dim hover:text-fg">
          All memories
        </Link>
      </div>
      {isLoading ? <div aria-hidden className="mt-3 h-12 animate-pulse rounded-lg bg-sunk" /> : <Facts facts={facts} />}
    </div>
  );
};

const Facts = ({ facts }: { facts: Memory[] }) => {
  if (facts.length === 0) {
    return <p className="mt-2 text-sm text-dim">Nothing yet. Tell Sparky your major, year and campus in a chat and it keeps them here.</p>;
  }
  return (
    <ul aria-label="About you" className="mt-3 flex flex-wrap gap-2">
      {facts.map((fact) => (
        <li key={fact.id} className="rounded-lg bg-sunk px-2.5 py-1 text-sm">
          {fact.text}
        </li>
      ))}
    </ul>
  );
};

export default Profile;
