import { cn } from "cn";

/** Condensed, bold, tabular figures: times stay narrow and their digits do not jump as they change. */
export const FIG = "[font-stretch:68%] font-bold tabular-nums tracking-tight";

/** The small uppercase label that names every figure on the wall. */
export function Label({ children, className }: { children: React.ReactNode; className?: string }) {
  return <span className={cn("text-xs font-semibold tracking-[0.12em] text-(--pw-dim) uppercase", className)}>{children}</span>;
}

/** One block of the wall: a thin rule around it and a title row, the way timing screens separate their columns. */
export function Panel({
  title,
  aside,
  children,
  className,
}: {
  title: string;
  aside?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section className={cn("flex min-w-0 flex-col border border-(--pw-rule) bg-(--pw-panel)", className)}>
      <header className="flex min-h-11 flex-wrap items-center gap-x-4 gap-y-2 border-b border-(--pw-rule) px-4 py-2">
        <h2 className="text-sm font-bold tracking-[0.14em] text-(--pw-ink) uppercase">{title}</h2>
        {aside && <div className="ml-auto flex flex-wrap items-center gap-2">{aside}</div>}
      </header>
      {children}
    </section>
  );
}

/** Says why a panel is empty and what makes it fill. */
export function Empty({ children, className }: { children: React.ReactNode; className?: string }) {
  return <div className={cn("grid min-h-40 place-items-center p-6 text-center text-base text-(--pw-dim)", className)}>{children}</div>;
}
