import { recorderUrl, unavailable } from "@/lib/recorder";

export const dynamic = "force-dynamic";
export const runtime = "nodejs";

/**
 * Passes the recorder's Server-Sent Events through without buffering.
 * The upstream request is aborted as soon as the browser goes away, because the recorder
 * serves at most 8 streams and a dead connection would hold one of them.
 */
export async function GET(request: Request): Promise<Response> {
  const upstreamAbort = new AbortController();
  const abort = () => upstreamAbort.abort();
  request.signal.addEventListener("abort", abort, { once: true });

  let upstream: Response;
  try {
    upstream = await fetch(recorderUrl("/live"), {
      signal: upstreamAbort.signal,
      cache: "no-store",
      headers: { Accept: "text/event-stream" },
    });
  } catch {
    request.signal.removeEventListener("abort", abort);
    return unavailable(502, "recorder unreachable");
  }
  if (!upstream.ok || !upstream.body) {
    abort();
    return unavailable(upstream.status === 503 ? 503 : 502, `recorder answered ${upstream.status}`);
  }

  const reader = upstream.body.getReader();
  const body = new ReadableStream<Uint8Array>({
    async pull(controller) {
      try {
        const { done, value } = await reader.read();
        if (done) controller.close();
        else controller.enqueue(value);
      } catch (error) {
        controller.error(error);
      }
    },
    cancel() {
      abort();
      reader.cancel().catch(() => {});
    },
  });

  return new Response(body, {
    headers: {
      "Content-Type": "text/event-stream",
      "Cache-Control": "no-cache, no-transform",
      "X-Accel-Buffering": "no",
      Connection: "keep-alive",
    },
  });
}
