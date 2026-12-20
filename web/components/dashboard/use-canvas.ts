"use client";

import { useEffect, useRef } from "react";
import { useTelemetryStore } from "./telemetry-context";
import type { TelemetryStore } from "@/lib/telemetry";

export type Draw = (ctx: CanvasRenderingContext2D, width: number, height: number, store: TelemetryStore) => void;

/**
 * Redraws a canvas on every animation frame from the store, never through React state.
 * The canvas fills its parent; the backing store follows the device pixel ratio.
 */
export function useCanvas(draw: Draw) {
  const ref = useRef<HTMLCanvasElement>(null);
  const store = useTelemetryStore();
  const drawRef = useRef(draw);

  useEffect(() => {
    drawRef.current = draw;
  });

  useEffect(() => {
    const canvas = ref.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    let frame = 0;
    const loop = () => {
      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
        canvas.width = Math.round(w * dpr);
        canvas.height = Math.round(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      if (w > 0 && h > 0) drawRef.current(ctx, w, h, store);
      frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(frame);
  }, [store]);

  return ref;
}

/** The page font's family list, so canvas text matches the HTML around it. */
export function canvasFont(size: number, weight = 500): string {
  const family = typeof document === "undefined" ? "system-ui" : getComputedStyle(document.body).fontFamily;
  return `${weight} ${size}px ${family}`;
}
