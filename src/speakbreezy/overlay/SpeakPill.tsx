import { listen } from "@tauri-apps/api/event";
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Trans } from "react-i18next";
import type { Notice } from "@/bindings";
import { createVoiceTracker } from "./levels";
import {
  isLive,
  pillStateOf,
  showsMessage,
  type PillState,
  type SessionState,
} from "./state";
import { MODE_COLOR, MODE_EVENT, modeOf, type Mode } from "./mode";
import { VoiceWave, WAVE_HEIGHT, WAVE_WIDTH } from "./wave";
import "./SpeakPill.css";

// Badge margins, badge, gap, wave and the right padding.
const BODY_WIDTH = 7 + 22 + 6 + WAVE_WIDTH + 11;
const MESSAGE_START = 35;
const MESSAGE_END = 14;
const MAX_WIDTH = 320;

const reducedMotionQuery = "(prefers-reduced-motion: reduce)";

// Kept for the app's life so the room and speech range carry over.
const trackVoice = createVoiceTracker();

/**
 * Call as a recording's overlay is asked for, before anything awaits, so the
 * first levels of the session are already read against a fresh start.
 */
export const beginVoice = () => trackVoice.begin();

export interface SpeakPillProps {
  visible: boolean;
  state: SessionState;
  captureReady: boolean;
  notice: Notice | null;
  noticeTitle: string;
  position: "top" | "bottom";
  direction: "ltr" | "rtl";
  onDismiss?: () => void;
}

const Icon: React.FC<{ state: PillState }> = ({ state }) => {
  const common = {
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 2,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
  if (state === "copied") {
    return (
      <svg {...common}>
        <rect x="3" y="3.5" width="10" height="10.5" rx="2" />
        <path d="M6 3.5V3a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v.5M6 8h4M6 11h2.5" />
      </svg>
    );
  }
  if (state === "error") {
    return (
      <svg {...common}>
        <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
      </svg>
    );
  }
  if (state === "warning") {
    return (
      <svg {...common}>
        <circle cx="8" cy="8" r="6.2" />
        <path d="M8 7.4v3.8" />
        <circle cx="8" cy="5" r="1" fill="currentColor" stroke="none" />
      </svg>
    );
  }
  // Text mode: a window with lines of text.
  return (
    <svg {...common}>
      <rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2" />
      <path d="M4.6 6.4h6.8M4.6 9.6h4.2" />
    </svg>
  );
};

/**
 * SpeakBreezy's recording pill (mocks/overlay-v5.html): no words while it
 * works, a voice wave that flows while the mic is live, and words only when
 * the user has something to do.
 */
export const SpeakPill: React.FC<SpeakPillProps> = ({
  visible,
  state,
  captureReady,
  notice,
  noticeTitle,
  position,
  direction,
  onDismiss,
}) => {
  const [mode, setMode] = useState<Mode>("text");
  // While hiding, keep the face that was shown, so it fades out unchanged.
  const shownRef = useRef<PillState>("prep");
  if (visible) shownRef.current = pillStateOf(state, captureReady, notice);
  const pillState = shownRef.current;
  const hasMessage = showsMessage(pillState);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const messageRef = useRef<HTMLSpanElement>(null);
  const waveRef = useRef(new VoiceWave());
  const stateRef = useRef<PillState>(pillState);
  const stateStartRef = useRef(performance.now());
  const [entered, setEntered] = useState(false);
  const [width, setWidth] = useState(BODY_WIDTH);
  const [reducedMotion, setReducedMotion] = useState(
    () => window.matchMedia(reducedMotionQuery).matches,
  );
  const reducedRef = useRef(reducedMotion);

  // A session that follows a notice without hiding still starts fresh.
  if (stateRef.current !== pillState) {
    const recording = (s: PillState) => s === "prep" || s === "rec";
    if (recording(pillState) && !recording(stateRef.current)) {
      waveRef.current.reset();
    }
    stateRef.current = pillState;
    stateStartRef.current = performance.now();
  }

  // The pill stays mounted between sessions, so each showing starts fresh.
  useLayoutEffect(() => {
    if (!visible) return;
    waveRef.current.reset();
    stateStartRef.current = performance.now();
  }, [visible]);

  useEffect(() => {
    const id = requestAnimationFrame(() => setEntered(true));
    return () => cancelAnimationFrame(id);
  }, []);

  useEffect(() => {
    const query = window.matchMedia(reducedMotionQuery);
    const onChange = () => {
      reducedRef.current = query.matches;
      setReducedMotion(query.matches);
    };
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    const unlisten = listen(MODE_EVENT, (event) =>
      setMode(modeOf(event.payload)),
    );
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  // Levels go straight to the wave, never through React state.
  useEffect(() => {
    let last = performance.now();
    const unlisten = listen<number[]>("mic-level", (event) => {
      const now = performance.now();
      const dt = Math.min(0.2, Math.max(0.005, (now - last) / 1000));
      last = now;
      const voice = trackVoice(event.payload, dt);
      if (stateRef.current === "rec") waveRef.current.push(voice, dt);
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  // Draws only while shown; the last frame stays up as the pill fades out.
  useEffect(() => {
    if (!visible) return;
    let frame = 0;
    let last = performance.now();
    let live = 0;
    let tidy = 0;
    let scale = 0;
    const draw = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const canvas = canvasRef.current;
      const s = stateRef.current;
      const ease = (tau: number) => 1 - Math.exp(-dt / tau);
      live += ((isLive(s) ? 1 : 0) - live) * ease(0.1);
      tidy += ((s === "llm" ? 1 : 0) - tidy) * ease(0.35);
      waveRef.current.tick(dt);
      if (
        canvas &&
        (s === "prep" || s === "rec" || s === "stt" || s === "llm")
      ) {
        // Re-read the pixel ratio so a move to another monitor stays sharp.
        const ratio = Math.min(
          4,
          Math.max(2, Math.ceil(window.devicePixelRatio * 2)),
        );
        if (ratio !== scale) {
          scale = ratio;
          canvas.width = WAVE_WIDTH * ratio;
          canvas.height = WAVE_HEIGHT * ratio;
        }
        const ctx = canvas.getContext("2d");
        if (ctx) {
          ctx.setTransform(scale, 0, 0, scale, 0, 0);
          waveRef.current.draw(ctx, {
            state: s,
            color: MODE_COLOR[mode],
            live,
            tidy,
            stateSeconds: (now - stateStartRef.current) / 1000,
            reducedMotion: reducedRef.current,
          });
        }
      }
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [mode, visible]);

  // CSS can't animate to an intrinsic width, so the message is measured.
  useLayoutEffect(() => {
    if (!hasMessage) {
      setWidth(BODY_WIDTH);
      return;
    }
    const measure = () => {
      const el = messageRef.current;
      if (!el) return;
      setWidth(
        Math.min(
          MAX_WIDTH,
          Math.ceil(el.scrollWidth) + MESSAGE_START + MESSAGE_END,
        ),
      );
    };
    measure();
    document.fonts?.ready.then(measure);
  }, [hasMessage, pillState, noticeTitle]);

  return (
    <div dir={direction} className={`sb-stage ${position}`}>
      <div
        className={`sb-pill ${reducedMotion ? "sb-reduced" : ""}`}
        data-state={pillState}
        data-mode={mode}
        data-shown={entered && visible ? "true" : "false"}
        style={{ "--sb-mode": MODE_COLOR[mode] } as React.CSSProperties}
        onClick={hasMessage ? onDismiss : undefined}
      >
        <div className="sb-body" style={{ width }} aria-live="polite">
          <span className="sb-badge">
            <Icon state={pillState} />
          </span>
          <canvas
            ref={canvasRef}
            className="sb-wave"
            style={{ width: WAVE_WIDTH, height: WAVE_HEIGHT }}
            aria-hidden="true"
          />
          {hasMessage && (
            <span ref={messageRef} className="sb-message">
              <span className="sb-title">{noticeTitle}</span>
              {pillState === "copied" && (
                <span className="sb-hint">
                  <Trans
                    i18nKey="overlay.pasteHint"
                    components={{ key: <kbd /> }}
                  />
                </span>
              )}
            </span>
          )}
        </div>
      </div>
    </div>
  );
};
