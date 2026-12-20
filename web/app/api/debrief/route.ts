import { proxyJson } from "@/lib/recorder";

export const dynamic = "force-dynamic";

/** The debrief of the newest lap: corners against the best lap, one tip, and the limits so far. */
export function GET(): Promise<Response> {
  return proxyJson("/live/debrief");
}
