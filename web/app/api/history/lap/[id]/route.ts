import { proxyJson } from "@/lib/recorder";

export const dynamic = "force-dynamic";

/** One saved lap with its telemetry sampled at 500 points along the lap. */
export async function GET(_request: Request, { params }: { params: Promise<{ id: string }> }): Promise<Response> {
  const { id } = await params;
  if (!/^\d+$/.test(id)) return Response.json({ error: "bad lap id" }, { status: 400 });
  return proxyJson(`/history/lap/${id}`);
}
