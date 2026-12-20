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
