/** Base URL of the Rust recorder, read per request so the pod's environment applies at run time. */
export function recorderUrl(path: string): string {
  const base = process.env.RECORDER_URL || "http://localhost:9105";
  return base.replace(/\/+$/, "") + path;
}

/** A short plain-text reply for the cases where the recorder cannot be reached. */
export function unavailable(status: number, message: string): Response {
  return new Response(message + "\n", {
    status,
    headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" },
  });
}

/**
 * Forwards one JSON request to the recorder and passes its status and body through unchanged,
 * so the browser can tell "no database" (503) and "no such lap" (404) from an unreachable recorder (502).
 */
export async function proxyJson(path: string): Promise<Response> {
  try {
    const upstream = await fetch(recorderUrl(path), { cache: "no-store", signal: AbortSignal.timeout(10_000) });
    return new Response(await upstream.text(), {
      status: upstream.status,
      headers: {
        "Content-Type": upstream.headers.get("Content-Type") ?? "application/json",
        "Cache-Control": "no-store",
      },
    });
  } catch {
    return Response.json({ error: "recorder unreachable" }, { status: 502, headers: { "Cache-Control": "no-store" } });
  }
}
