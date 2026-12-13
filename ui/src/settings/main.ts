import { j5Bridge, type DictationPhase } from "../bridge";
import { applyThemePreference } from "../theme";
import { mountAboutTab } from "./about-tab";
import { mountConnectionTab } from "./connection-tab";
import { mountHistoryTab } from "./history-tab";
import { mountManualTab } from "./manual-tab";
import { mountProfilesTab } from "./profiles-tab";
import { mountVocabularyTab } from "./vocabulary-tab";

const TAB_ID_MAP: Record<string, string> = {
  connection: "tab-connection",
  vocabulary: "tab-vocabulary",
  profiles: "tab-profiles",
  history: "tab-history",
  manual: "tab-manual",
  about: "tab-about",
};

function updateDictationButton(
  btn: HTMLButtonElement,
  phase: DictationPhase
): void {
  if (phase === "recording") {
    btn.disabled = false;
    btn.textContent = "Detener Dictado";
    btn.classList.remove("btn-primary");
    btn.classList.add("btn-danger");
  } else if (
    phase === "transcribing" ||
    phase === "refining" ||
    phase === "injecting"
  ) {
    btn.disabled = true;
    btn.textContent = "Procesando...";
    btn.classList.remove("btn-danger");
    btn.classList.add("btn-primary");
  } else {
    btn.disabled = false;
    btn.textContent = "Iniciar Dictado";
    btn.classList.remove("btn-danger");
    btn.classList.add("btn-primary");
  }
}

async function bootstrap(): Promise<void> {
  const connPanel = document.getElementById("tab-connection") as HTMLElement;
  const vocabPanel = document.getElementById("tab-vocabulary") as HTMLElement;
  const profPanel = document.getElementById("tab-profiles") as HTMLElement;
  const histPanel = document.getElementById("tab-history") as HTMLElement;
  const manualPanel = document.getElementById("tab-manual") as HTMLElement;
  const aboutPanel = document.getElementById("tab-about") as HTMLElement;
  const sidebarIndicator = document.getElementById(
    "sidebar-indicator"
  ) as HTMLElement;
  const sidebarPhase = document.getElementById("sidebar-phase") as HTMLElement;
  const globalErrorBanner = document.getElementById(
    "global-error-banner"
  ) as HTMLElement;
  const globalErrorMessage = document.getElementById(
    "global-error-message"
  ) as HTMLElement;
  const dismissErrorBtn = document.getElementById(
    "btn-dismiss-error"
  ) as HTMLButtonElement;
  const toggleBtn = document.getElementById(
    "btn-toggle-dictation"
  ) as HTMLButtonElement;

  function applyPhaseToUi(phase: DictationPhase, message: string): void {
    sidebarIndicator.dataset.phase = phase;
    updateDictationButton(toggleBtn, phase);

    if (phase === "error") {
      sidebarPhase.textContent = "Error — ver aviso";
      sidebarIndicator.title = message;
      globalErrorMessage.textContent = message;
      globalErrorBanner.hidden = false;
    } else {
      sidebarPhase.textContent = message;
      sidebarIndicator.title = message;
      globalErrorBanner.hidden = true;
    }
  }

  const navButtons = document.querySelectorAll<HTMLButtonElement>(".nav-btn");
  const panels = document.querySelectorAll<HTMLElement>(".tab-panel");

  function activateTab(rawId: string): void {
    const resolvedId = TAB_ID_MAP[rawId] ?? rawId;
    navButtons.forEach((b) =>
      b.classList.toggle("active", b.dataset.tab === resolvedId)
    );
    panels.forEach((p) => p.classList.toggle("active", p.id === resolvedId));
  }

  navButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      if (btn.dataset.tab) {
        activateTab(btn.dataset.tab);
      }
    });
  });

  await mountConnectionTab(connPanel);
  await mountVocabularyTab(vocabPanel);
  await mountProfilesTab(profPanel);
  const historyCtrl = await mountHistoryTab(histPanel, async () => {
    await mountVocabularyTab(vocabPanel);
  });
  mountManualTab(manualPanel);
  const aboutNavBtn = document.querySelector<HTMLButtonElement>(
    '.nav-btn[data-tab="tab-about"]'
  );
  const aboutCtrl = await mountAboutTab(aboutPanel, (update) => {
    if (aboutNavBtn && !aboutNavBtn.querySelector(".nav-update-badge")) {
      const badge = document.createElement("span");
      badge.className = "nav-update-badge";
      badge.textContent = update.latest_version
        ? `v${update.latest_version}`
        : "Nueva";
      aboutNavBtn.appendChild(badge);
    }
  });
  void aboutCtrl.checkSilently();

  try {
    const snap = await j5Bridge.getDictationSnapshot();
    applyPhaseToUi(snap.phase, snap.message);
    applyThemePreference(snap.theme);
  } catch {
    // Fallback con estado por defecto si la ventana arranca antes del snapshot
  }

  try {
    const pendingTab = await j5Bridge.takePendingTab();
    if (pendingTab) {
      activateTab(pendingTab);
    }
  } catch {
    // Ignorar si no existe pestaña pendiente
  }

  dismissErrorBtn.addEventListener("click", () => {
    globalErrorBanner.hidden = true;
    applyPhaseToUi("idle", "j5-dict listo");
    void j5Bridge.clearError();
  });

  toggleBtn.addEventListener("click", async () => {
    try {
      await j5Bridge.toggleDictation(null);
    } catch (err) {
      applyPhaseToUi("error", String(err));
    }
  });

  document.getElementById("btn-exit-app")?.addEventListener("click", () => {
    void j5Bridge.exitApp();
  });

  await j5Bridge.onDictationEvent((evt) => {
    if (evt.kind === "phase_changed") {
      applyPhaseToUi(evt.phase, evt.message);
    } else if (evt.kind === "dictation_completed") {
      void historyCtrl.refresh();
    } else if (evt.kind === "theme_changed") {
      applyThemePreference(evt.theme);
    } else if (evt.kind === "navigate_tab") {
      activateTab(evt.tab_id);
    }
  });
}

void bootstrap();
