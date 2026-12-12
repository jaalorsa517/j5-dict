import { j5Bridge, type DictationMode, type DictationPhase } from "./bridge";
import { applyThemePreference } from "./theme";

const BAR_COUNT = 16;
const pillEl = document.getElementById("pill") as HTMLDivElement;
const phaseLabelEl = document.getElementById("phase-label") as HTMLSpanElement;
const profileBadgeEl = document.getElementById("profile-badge") as HTMLSpanElement;
const canvas = document.getElementById("wave-canvas") as HTMLCanvasElement;
const ctx = canvas.getContext("2d");

let targetBars: number[] = new Array<number>(BAR_COUNT).fill(0.1);
let currentBars: number[] = new Array<number>(BAR_COUNT).fill(0.1);
let currentPhase: DictationPhase = "idle";
let tick = 0;

function applyPhaseVisual(
  phase: DictationPhase,
  mode: DictationMode,
  profileName: string,
  targetExe: string,
  message: string
): void {
  currentPhase = phase;
  pillEl.dataset.phase = phase;
  phaseLabelEl.textContent = message;
  const modeTag = mode === "ai_polished" ? "IA" : "Rápido";
  const exePart = targetExe ? ` · ${targetExe}` : "";
  profileBadgeEl.textContent = `${profileName} (${modeTag})${exePart}`;
}

function renderLoop(): void {
  tick += 0.09;
  if (ctx) {
    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    const gap = 2;
    const barWidth = Math.max(
      2,
      Math.floor((w - gap * (BAR_COUNT - 1)) / BAR_COUNT)
    );

    for (let i = 0; i < BAR_COUNT; i++) {
      let goal = targetBars[i] ?? 0.1;
      if (currentPhase === "transcribing" || currentPhase === "refining") {
        goal = 0.28 + 0.38 * Math.abs(Math.sin(tick + i * 0.38));
      } else if (currentPhase !== "recording") {
        goal = 0.12;
      }

      currentBars[i] += (goal - currentBars[i]) * 0.3;
      const barH = Math.max(3, Math.round(currentBars[i] * (h - 2)));
      const x = i * (barWidth + gap);
      const y = Math.round((h - barH) / 2);

      if (currentPhase === "refining" || currentPhase === "transcribing") {
        ctx.fillStyle = "#5a48f0";
      } else if (currentPhase === "error") {
        ctx.fillStyle = "#a11616";
      } else if (currentPhase === "recording") {
        ctx.fillStyle = i % 2 === 0 ? "#8dc124" : "#008937";
      } else {
        ctx.fillStyle = "#438c40";
      }

      ctx.beginPath();
      ctx.roundRect(x, y, barWidth, barH, 2);
      ctx.fill();
    }
  }
  requestAnimationFrame(renderLoop);
}

async function initOverlay(): Promise<void> {
  await j5Bridge.onDictationEvent((evt) => {
    if (evt.kind === "phase_changed") {
      applyPhaseVisual(
        evt.phase,
        evt.mode,
        evt.profile_name,
        evt.target_exe,
        evt.message
      );
    } else if (evt.kind === "audio_spectrum") {
      for (let i = 0; i < BAR_COUNT; i++) {
        targetBars[i] = evt.levels[i] ?? 0.1;
      }
    } else if (evt.kind === "theme_changed") {
      applyThemePreference(evt.theme);
    }
  });

  try {
    const snap = await j5Bridge.getDictationSnapshot();
    applyThemePreference(snap.theme);
    applyPhaseVisual(
      snap.phase,
      snap.mode,
      snap.profile_name,
      snap.target_exe,
      snap.message
    );
  } catch {
    applyThemePreference("system");
  }

  requestAnimationFrame(renderLoop);
}

void initOverlay();
