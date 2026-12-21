import { proxyJson } from "@/lib/recorder";

export const dynamic = "force-dynamic";

/** The pit-wall report of the newest lap: timing, corners against the reference lap, and team radio. */
export function GET(): Promise<Response> {
  return proxyJson("/live/engineer");
}
