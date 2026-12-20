import { proxyJson } from "@/lib/recorder";

export const dynamic = "force-dynamic";

/** All saved laps of one track, fastest first. */
export function GET(request: Request): Promise<Response> {
  const track = new URL(request.url).searchParams.get("track");
  if (!track) return Promise.resolve(Response.json({ error: "track is required" }, { status: 400 }));
  return proxyJson(`/history/laps?track=${encodeURIComponent(track)}`);
}
