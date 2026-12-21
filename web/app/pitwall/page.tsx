import type { Metadata } from "next";
import { PitWall } from "@/components/pitwall/pit-wall";

export const metadata: Metadata = { title: "Pit wall · KartKraft coach" };

/** The pit-wall route; all of the page is live, so it renders on the client. */
export default function PitWallPage() {
  return <PitWall />;
}
