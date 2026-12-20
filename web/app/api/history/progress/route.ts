import { proxyJson } from "@/lib/recorder";

export const dynamic = "force-dynamic";

/** The best lap of each session on one track, oldest session first. */
export function GET(request: Request): Promise<Response> {
  const track = new URL(request.url).searchParams.get("track");
  if (!track) return Promise.resolve(Response.json({ error: "track is required" }, { status: 400 }));
  return proxyJson(`/history/progress?track=${encodeURIComponent(track)}`);
}
