import { recorderUrl, unavailable } from "@/lib/recorder";

export const dynamic = "force-dynamic";
export const runtime = "nodejs";

/** The last completed lap path and the current lap so far, fetched fresh on every call. */
export async function GET(): Promise<Response> {
  try {
    const upstream = await fetch(recorderUrl("/live/map"), {
      cache: "no-store",
      signal: AbortSignal.timeout(5000),
    });
    if (!upstream.ok) return unavailable(502, `recorder answered ${upstream.status}`);
    return new Response(await upstream.text(), {
      headers: { "Content-Type": "application/json", "Cache-Control": "no-store" },
    });
  } catch {
    return unavailable(502, "recorder unreachable");
  }
}
