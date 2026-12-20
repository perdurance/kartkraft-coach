export const dynamic = "force-dynamic";

/** Liveness and readiness for Kubernetes; it does not ask the recorder, so a recorder restart never restarts this pod. */
export function GET(): Response {
  return new Response("ok\n", {
    headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" },
  });
}
