"use client";

import { Radio, RadioTower, RotateCcw, VolumeX } from "lucide-react";
import { useEffect, useRef, useSyncExternalStore } from "react";
import { cn } from "cn";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { PW, type RadioKind, type RadioMessage } from "@/lib/pitwall";
import { useEngineer } from "./engineer-context";
import { Empty, Panel } from "./frame";

const KEY = "kartkraft.pitwall.radio";
const listeners = new Set<() => void>();

const KIND: Record<RadioKind, { label: string; colour: string }> = {
  best: { label: "Best lap", colour: PW.purple },
  lap: { label: "Lap", colour: PW.ink },
  loss: { label: "Time lost", colour: PW.red },
  gain: { label: "Time gained", colour: PW.green },
  tradeoff: { label: "Trade-off", colour: PW.yellow },
  info: { label: "Info", colour: PW.dim },
};

function subscribe(listener: () => void) {
  listeners.add(listener);
  window.addEventListener("storage", listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener("storage", listener);
  };
}

const radioOn = () => localStorage.getItem(KEY) === "on";

/** Browsers allow speech only after the user has clicked or typed on the page; a reload resets that. */
function subscribeActivation(listener: () => void) {
  const events = ["pointerdown", "keydown", "click"] as const;
  for (const e of events) window.addEventListener(e, listener, { capture: true });
  return () => {
    for (const e of events) window.removeEventListener(e, listener, { capture: true });
  };
}

const activated = () => navigator.userActivation?.hasBeenActive ?? true;

function setRadio(on: boolean) {
  localStorage.setItem(KEY, on ? "on" : "off");
  for (const l of listeners) l();
}

/** An English voice, British first, because the report's speech text is written for one. */
function englishVoice(): SpeechSynthesisVoice | undefined {
  const voices = speechSynthesis.getVoices();
  return voices.find((v) => v.lang === "en-GB") ?? voices.find((v) => v.lang.startsWith("en"));
}

/** Speaks the lines in order, after it stops whatever is still being said, so old news never queues behind new. */
function speak(lines: string[]) {
  if (typeof speechSynthesis === "undefined") return;
  // Chrome can drop the next utterance after a cancel() with nothing to cancel.
  if (speechSynthesis.speaking || speechSynthesis.pending) speechSynthesis.cancel();
  const voice = englishVoice();
  for (const text of lines) {
    const u = new SpeechSynthesisUtterance(text);
    u.lang = voice?.lang ?? "en-GB";
    if (voice) u.voice = voice;
    u.rate = 1.05;
    speechSynthesis.speak(u);
  }
}

/**
 * The race engineer's messages for the newest lap as a team-radio transcript, and the switch that reads them aloud.
 * It speaks only when a newer report arrives after the page has loaded, never the report the page opened with.
 */
export function TeamRadio() {
  const { report } = useEngineer();
  const on = useSyncExternalStore(subscribe, radioOn, () => false);
  const active = useSyncExternalStore(subscribeActivation, activated, () => true);
  const blocked = on && !active;
  const heard = useRef<number | null>(null);
  const messages = report?.radio ?? [];
  const lap = report?.last?.lap;

  useEffect(() => {
    if (!report) return;
    if (heard.current === null || report.version === heard.current) {
      heard.current = report.version;
      return;
    }
    heard.current = report.version;
    if (on && report.radio?.length) speak(report.radio.map((m) => m.speech || m.text));
  }, [report, on]);

  const toggle = () => {
    if (blocked) {
      speak(["Radio check."]);
      return;
    }
    setRadio(!on);
    if (on) {
      if (typeof speechSynthesis !== "undefined") speechSynthesis.cancel();
    }
    else speak(["Radio check."]);
  };

  return (
    <Panel
      title="Team radio"
      aside={
        <>
          <Tooltip>
            <TooltipTrigger
              onClick={toggle}
              aria-pressed={on}
              className={cn(
                "flex h-9 items-center gap-2 border px-3 text-sm font-bold tracking-[0.1em] uppercase transition-colors",
                blocked
                  ? "border-(--pw-yellow) text-(--pw-yellow)"
                  : on
                    ? "border-(--pw-green) bg-(--pw-green) text-black"
                    : "border-(--pw-rule) text-(--pw-ink) hover:border-(--pw-dim)",
              )}
            >
              {on ? <RadioTower className="size-4" aria-hidden /> : <VolumeX className="size-4" aria-hidden />}
              {blocked ? "Click to enable radio" : on ? "Radio on" : "Radio off"}
            </TooltipTrigger>
            <TooltipContent className="max-w-72">
              {blocked
                ? "The radio is on, but after a page reload the browser allows speech only after one click on the page. Click here once."
                : on
                ? "The engineer reads each new lap report aloud. Click to stop."
                : "Click to hear each new lap report. Browsers allow speech only after a click on the page, so this click turns it on."}
            </TooltipContent>
          </Tooltip>
          <button
            type="button"
            onClick={() => speak(messages.map((m) => m.speech || m.text))}
            disabled={!messages.length}
            className="flex h-9 items-center gap-2 border border-(--pw-rule) px-3 text-sm font-bold tracking-[0.1em] text-(--pw-ink) uppercase hover:border-(--pw-dim) disabled:opacity-40"
          >
            <RotateCcw className="size-4" aria-hidden />
            Repeat
          </button>
        </>
      }
    >
      {messages.length ? (
        <ol className="flex flex-col" aria-live="polite">
          {messages.map((m, i) => (
            <Message key={`${report?.version}-${i}`} m={m} lap={lap} />
          ))}
        </ol>
      ) : (
        <Empty>
          <span className="flex flex-col items-center gap-3">
            <Radio className="size-6" aria-hidden />
            The engineer speaks after your first full lap.
          </span>
        </Empty>
      )}
    </Panel>
  );
}

/** One radio call: what kind of news it is, the corner and lap it is about, and the words. */
function Message({ m, lap }: { m: RadioMessage; lap: number | undefined }) {
  const kind = KIND[m.kind] ?? KIND.info;
  return (
    <li className="flex gap-3 border-b border-(--pw-rule) px-4 py-3 last:border-b-0">
      <span className="w-1 shrink-0" style={{ background: kind.colour }} aria-hidden />
      <div className="flex min-w-0 flex-col gap-1">
        <span className="flex flex-wrap items-center gap-x-3 text-xs font-bold tracking-[0.12em] uppercase">
          <span style={{ color: kind.colour }}>{kind.label}</span>
          {m.corner != null && <span className="text-(--pw-ink)">T{m.corner}</span>}
          {lap != null && <span className="text-(--pw-dim)">Lap {lap}</span>}
        </span>
        <p className="text-lg leading-snug text-(--pw-ink) xl:text-xl">{m.text}</p>
      </div>
    </li>
  );
}
