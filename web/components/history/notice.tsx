import { DatabaseZap, LoaderCircle, PlugZap, SearchX, TriangleAlert } from "lucide-react";
import type { Loaded } from "@/lib/history";

const TEXT = {
  loading: { icon: LoaderCircle, title: "Loading…", body: "" },
  "no-database": {
    icon: DatabaseZap,
    title: "Lap history is off",
    body: "The recorder runs without a database, so it does not save laps. The live page still works.",
  },
  "database-down": {
    icon: DatabaseZap,
    title: "The lap database is not answering",
    body: "The recorder cannot reach its database right now. Try again in a minute. The live page still works.",
  },
  unreachable: {
    icon: PlugZap,
    title: "Cannot reach the recorder",
    body: "Make sure the recorder runs, then reload this page.",
  },
  missing: { icon: SearchX, title: "Not found", body: "The recorder has no saved data for this." },
  error: { icon: TriangleAlert, title: "Something went wrong", body: "The recorder answered with an error." },
} as const;

/** A calm message in place of data that is loading, switched off, or missing. */
export function Notice({
  state,
  title,
  body,
  className = "",
}: {
  state: Exclude<Loaded<unknown>["state"], "ok"> | "empty";
  title?: string;
  body?: string;
  className?: string;
}) {
  const t = state === "empty" ? { icon: SearchX, title: "", body: "" } : TEXT[state];
  const Icon = t.icon;
  return (
    <div
      className={`flex flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-border p-8 text-center ${className}`}
      role={state === "loading" ? "status" : undefined}
    >
      <Icon className={`size-6 text-muted-foreground ${state === "loading" ? "animate-spin" : ""}`} aria-hidden />
      <p className="font-medium">{title ?? t.title}</p>
      {(body ?? t.body) && <p className="max-w-md text-sm text-muted-foreground">{body ?? t.body}</p>}
    </div>
  );
}
