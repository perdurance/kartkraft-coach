import { proxyJson } from "@/lib/recorder";

export const dynamic = "force-dynamic";

/** Every track with saved laps, with its best lap and when it was last driven. */
export function GET(): Promise<Response> {
  return proxyJson("/history/tracks");
}
