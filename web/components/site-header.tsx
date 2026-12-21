"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

const PAGES = [
  { href: "/", label: "Live" },
  { href: "/pitwall", label: "Pit wall" },
  { href: "/history", label: "History" },
] as const;

/** The bar on top of every page: the name, the page switch, and whatever the page adds on the right. */
export function SiteHeader({ children }: { children?: React.ReactNode }) {
  const path = usePathname();
  return (
    <header className="flex flex-wrap items-center gap-x-5 gap-y-3 px-4 pt-5 pb-1 sm:px-6">
      <Link href="/" className="font-wide text-xl font-extrabold tracking-tight">
        KartKraft coach
      </Link>
      <nav aria-label="Pages" className="flex gap-1 rounded-lg bg-raised p-1">
        {PAGES.map((p) => {
          const active = p.href === "/" ? path === "/" : path.startsWith(p.href);
          return (
            <Link
              key={p.href}
              href={p.href}
              aria-current={active ? "page" : undefined}
              className={`rounded-md px-3 py-1 text-sm font-medium transition-colors ${
                active ? "bg-card text-foreground shadow-sm" : "text-muted-foreground hover:text-foreground"
              }`}
            >
              {p.label}
            </Link>
          );
        })}
      </nav>
      {children}
    </header>
  );
}
