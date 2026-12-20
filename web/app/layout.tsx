import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import { TooltipProvider } from "@/components/ui/tooltip";
import "./globals.css";

/** Archivo, served from the image: the cluster has no route to font CDNs. Its width axis gives the wide numerals. */
const archivo = localFont({
  src: "./fonts/Archivo-Variable.woff2",
  variable: "--font-archivo",
  weight: "100 900",
  display: "swap",
  declarations: [{ prop: "font-stretch", value: "62% 125%" }],
});

export const metadata: Metadata = {
  title: "KartKraft coach",
  description: "Live telemetry from the KartKraft recorder: speed, grip, track map and lap times.",
};

export const viewport: Viewport = {
  themeColor: "#15171a",
  colorScheme: "dark",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`dark ${archivo.variable} antialiased`}>
      <body className="min-h-dvh">
        <TooltipProvider delay={150}>{children}</TooltipProvider>
      </body>
    </html>
  );
}
