import type { Metadata } from "next";
import { SiteHeader } from "@/components/site-header";
import { TrackHistory } from "@/components/history/track-history";

type Props = {
  params: Promise<{ track: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
};

/** Next hands the segment over still encoded in some versions; decoding twice would break a name with `%`. */
function trackName(segment: string): string {
  try {
    return decodeURIComponent(segment);
  } catch {
    return segment;
  }
}

function lapId(v: string | string[] | undefined): number | null {
  const n = Number(Array.isArray(v) ? v[0] : v);
  return Number.isInteger(n) && n > 0 ? n : null;
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  return { title: `${trackName((await params).track)} · KartKraft coach` };
}

export default async function TrackPage({ params, searchParams }: Props) {
  const track = trackName((await params).track);
  const query = await searchParams;
  return (
    <>
      <SiteHeader />
      <TrackHistory key={track} track={track} a={lapId(query.a)} b={lapId(query.b)} />
    </>
  );
}
