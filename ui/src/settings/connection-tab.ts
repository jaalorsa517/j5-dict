import {
  j5Bridge,
  type EnvironmentDiagnostics,
  type LanConnectionSettings,
  type ThemePreference,
} from "../bridge";
import { applyThemePreference } from "../theme";

function renderDiagnosticsHtml(diag: EnvironmentDiagnostics): string {
  const { platform, shortcuts } = diag;
  const toolsList = Object.entries(platform.tools)
    .map(
      ([name, ok]) =>
        `<span class="badge ${ok ? "badge-ok" : "badge-warn"}" style="margin: 2px 4px 2px 0">${name}: ${ok ? "instalado" : "no detectado"}</span>`
    )
    .join("");

  const shortcutsHtml = shortcuts
    .map(
      (s) => `
      <div class="diag-box">
        <div class="diag-title">${s.label}: <span class="mono">${s.shortcut || "—"}</span></div>
        <div><span class="badge ${s.registered ? "badge-ok" : "badge-err"}">${s.registered ? "Activo" : "No registrado"}</span></div>
        <div style="margin-top:4px; color: var(--text-muted)">${s.detail}</div>
      </div>`
    )
    .join("");

  const envStatusBadge = platform.auto_paste_ready
    ? `<span class="badge badge-ok">Listo para pegar texto automáticamente</span>`
    : `<span class="badge badge-warn">Modo portapapeles (pega con Ctrl+V)</span>`;

  const envHelpText = platform.auto_paste_ready
    ? "No necesitas instalar nada adicional en este equipo."
    : platform.os === "linux" && platform.session_type === "Wayland"
      ? "Ya puedes dictar: el texto se copiará al portapapeles para pegarlo con Ctrl+V. Si deseas pegado automático, instala ydotool o dotool (ver Manual de Uso → Prerrequisitos)."
      : "El texto dictado se copiará al portapapeles para que puedas pegarlo con Ctrl+V.";

  const techDetails = toolsList
    ? `<details style="margin-top: 8px">
         <summary style="cursor: pointer; font-size: 11px; color: var(--text-muted)">Ver detalles técnicos del sistema</summary>
         <div style="margin-top: 6px">${toolsList}</div>
       </details>`
    : "";

  return `
    <div class="diag-grid">
      <div class="diag-box">
        <div class="diag-title">Estado de tu equipo</div>
        <div><strong>${platform.os}</strong> · ${platform.session_type}${platform.desktop && platform.desktop !== "unknown" ? ` (${platform.desktop})` : ""}</div>
        <div style="margin-top:6px">${envStatusBadge}</div>
        <div style="margin-top:6px; color: var(--text-secondary)">${envHelpText}</div>
        ${techDetails}
      </div>
      ${shortcutsHtml}
    </div>
    ${
      platform.os === "linux" && platform.session_type === "Wayland"
        ? `<div class="status-banner">
             <strong>Consejo para Linux Wayland:</strong> Si tu escritorio bloquea los atajos globales, crea un atajo personalizado en los ajustes de tu sistema apuntando al comando <code class="mono">j5-dict --toggle</code> (1ª pulsación graba, 2ª transcribe y pega).
           </div>`
        : ""
    }
  `;
}

export async function mountConnectionTab(container: HTMLElement): Promise<void> {
  let currentSettings = await j5Bridge.getSettings();
  applyThemePreference(currentSettings.theme);

  let microphones: string[] = [];
  try {
    microphones = await j5Bridge.listMicrophones();
  } catch {
    microphones = [];
  }

  container.innerHTML = `
    <div class="section-header">
      <h1>Conexión & Ajustes</h1>
      <p>Conecta j5-dict a cualquier servidor compatible con la API estándar de OpenAI (en la nube o en tu propia red/equipo) y configura tus preferencias.</p>
    </div>

    <div class="card">
      <h2>Estado del Equipo & Indicador Flotante</h2>
      <div id="env-diagnostics">Comprobando estado del equipo...</div>
      <div class="actions-row" style="margin-top: 12px">
        <button id="btn-refresh-diag" class="btn btn-sm">Volver a comprobar</button>
        <button id="btn-preview-pill" class="btn btn-sm">Probar indicador flotante</button>
      </div>
    </div>

    <div class="card">
      <h2>Servidor de IA (API estándar OpenAI)</h2>
      <div class="field">
        <label for="cfg-base-url">URL Base de la API (compatible con OpenAI)</label>
        <input id="cfg-base-url" type="text" class="mono" placeholder="https://api.openai.com/v1 o http://localhost:8000/v1" />
      </div>

      <div class="field">
        <label for="cfg-api-key">
          API Key (opcional si tu servidor local no requiere clave)
          <span id="key-badge" class="badge"></span>
        </label>
        <input id="cfg-api-key" type="password" class="mono" placeholder="Dejar vacío para conservar la clave ya guardada" />
      </div>

      <div class="grid-2">
        <div class="field">
          <label for="cfg-stt-model">Modelo de Voz a Texto (STT · /audio/transcriptions)</label>
          <input id="cfg-stt-model" type="text" list="omlx-models-list" class="mono" placeholder="Ej. whisper-1, whisper-large-v3" />
        </div>
        <div class="field">
          <label for="cfg-llm-model">Modelo de Redacción IA (LLM · /chat/completions)</label>
          <input id="cfg-llm-model" type="text" list="omlx-models-list" class="mono" placeholder="Ej. gpt-4o-mini, llama-3.1-8b" />
        </div>
      </div>
      <datalist id="omlx-models-list"></datalist>

      <div class="actions-row">
        <button id="btn-probe-lan" class="btn">Probar conexión y listar modelos</button>
        <button id="btn-clear-key" class="btn btn-danger btn-sm">Borrar API Key guardada</button>
      </div>
      <div id="probe-banner" class="status-banner" hidden></div>
    </div>

    <div class="card">
      <h2>Apariencia, Dictado, Idioma y Audio</h2>
      <div class="grid-2">
        <div class="field">
          <label for="cfg-theme">Tema visual</label>
          <select id="cfg-theme">
            <option value="system">Automático del Sistema (Claro / Oscuro)</option>
            <option value="light">Claro</option>
            <option value="dark">Oscuro</option>
          </select>
        </div>
        <div class="field">
          <label for="cfg-lang">Idioma principal</label>
          <select id="cfg-lang">
            <option value="es">Español (es)</option>
            <option value="en">Inglés (en)</option>
            <option value="auto">Auto-detectar</option>
          </select>
        </div>
      </div>

      <div class="grid-2">
        <div class="field">
          <label for="cfg-default-mode">Modo de Dictado Predeterminado</label>
          <select id="cfg-default-mode">
            <option value="fast_literal">Directo con Diccionario Personal (más rápido)</option>
            <option value="ai_polished">Pulido con IA (limpia muletillas y mejora redacción)</option>
          </select>
        </div>
        <div class="field">
          <label for="cfg-hotkey-fast">Atajo Global de Dictado</label>
          <input id="cfg-hotkey-fast" type="text" class="mono" placeholder="Ctrl+Alt+Space" />
        </div>
      </div>

      <details style="margin: 2px 0 12px 0">
        <summary style="cursor: pointer; font-size: 12px; color: var(--text-muted)">
          Atajo secundario opcional (solo si deseas un segundo atajo para forzar Pulido IA)
        </summary>
        <div class="field" style="margin-top: 8px">
          <label for="cfg-hotkey-ai">Atajo Secundario Pulido IA (dejar vacío para usar un único dictado)</label>
          <input id="cfg-hotkey-ai" type="text" class="mono" placeholder="Opcional, ej. Ctrl+Alt+Shift+Space" />
        </div>
      </details>

      <label class="checkbox-row">
        <input id="cfg-ptt" type="checkbox" />
        <span>Modo <strong>Push-to-Talk</strong> (mantener presionado para hablar; desactívalo para modo <strong>Toggle</strong>: 1 toque inicia, 2º toque transcribe)</span>
      </label>

      <div class="field">
        <label>Micrófonos detectados por el SO</label>
        <input type="text" readonly value="${microphones.length > 0 ? microphones.join(" | ") : "Predeterminado del sistema"}" />
      </div>

      <div class="grid-2">
        <div class="field">
          <label for="cfg-vad">Sensibilidad de corte de silencio VAD (0.05 - 0.95)</label>
          <input id="cfg-vad" type="number" step="0.05" min="0.05" max="0.95" />
        </div>
        <div class="field">
          <label for="cfg-fuzzy">Tolerancia fonética difusa (0.05 estricto - 0.40 amplio)</label>
          <input id="cfg-fuzzy" type="number" step="0.02" min="0.05" max="0.45" />
        </div>
      </div>

      <div class="actions-row">
        <button id="btn-save-settings" class="btn btn-primary">Guardar Configuración</button>
        <span id="save-feedback" class="live-status"></span>
      </div>
    </div>
  `;

  const diagEl = container.querySelector("#env-diagnostics") as HTMLDivElement;
  const urlInput = container.querySelector("#cfg-base-url") as HTMLInputElement;
  const keyInput = container.querySelector("#cfg-api-key") as HTMLInputElement;
  const keyBadge = container.querySelector("#key-badge") as HTMLSpanElement;
  const sttInput = container.querySelector("#cfg-stt-model") as HTMLInputElement;
  const llmInput = container.querySelector("#cfg-llm-model") as HTMLInputElement;
  const modelsList = container.querySelector("#omlx-models-list") as HTMLDataListElement;
  const themeSelect = container.querySelector("#cfg-theme") as HTMLSelectElement;
  const defaultModeSelect = container.querySelector("#cfg-default-mode") as HTMLSelectElement;
  const hkFastInput = container.querySelector("#cfg-hotkey-fast") as HTMLInputElement;
  const hkAiInput = container.querySelector("#cfg-hotkey-ai") as HTMLInputElement;
  const pttInput = container.querySelector("#cfg-ptt") as HTMLInputElement;
  const langSelect = container.querySelector("#cfg-lang") as HTMLSelectElement;
  const vadInput = container.querySelector("#cfg-vad") as HTMLInputElement;
  const fuzzyInput = container.querySelector("#cfg-fuzzy") as HTMLInputElement;
  const probeBanner = container.querySelector("#probe-banner") as HTMLDivElement;
  const saveFeedback = container.querySelector("#save-feedback") as HTMLSpanElement;

  async function refreshDiagnostics(): Promise<void> {
    try {
      const diag = await j5Bridge.getEnvironmentDiagnostics();
      diagEl.innerHTML = renderDiagnosticsHtml(diag);
    } catch (err) {
      diagEl.textContent = `No se pudo leer diagnóstico: ${String(err)}`;
    }
  }

  function hydrate(s: LanConnectionSettings): void {
    urlInput.value = s.base_url;
    sttInput.value = s.stt_model;
    llmInput.value = s.llm_model;
    themeSelect.value = s.theme;
    defaultModeSelect.value = s.default_mode || "fast_literal";
    hkFastInput.value = s.hotkey_fast;
    hkAiInput.value = s.hotkey_ai;
    pttInput.checked = s.push_to_talk;
    langSelect.value = s.language;
    vadInput.value = s.vad_threshold.toFixed(2);
    fuzzyInput.value = s.fuzzy_threshold.toFixed(2);
    keyInput.value = "";
    applyThemePreference(s.theme);

    if (s.has_api_key) {
      keyBadge.className = "badge badge-ok";
      keyBadge.textContent = "Cifrada en bóveda del SO";
    } else {
      keyBadge.className = "badge badge-warn";
      keyBadge.textContent = "Sin configurar";
    }
  }

  function readDraft(): LanConnectionSettings {
    return {
      base_url: urlInput.value.trim(),
      stt_model: sttInput.value.trim(),
      llm_model: llmInput.value.trim(),
      language: langSelect.value,
      default_mode: defaultModeSelect.value as LanConnectionSettings["default_mode"],
      hotkey_fast: hkFastInput.value.trim(),
      hotkey_ai: hkAiInput.value.trim(),
      push_to_talk: pttInput.checked,
      vad_threshold: Number.parseFloat(vadInput.value) || 0.45,
      fuzzy_threshold: Number.parseFloat(fuzzyInput.value) || 0.24,
      has_api_key: currentSettings.has_api_key,
      theme: themeSelect.value as ThemePreference,
    };
  }

  hydrate(currentSettings);
  await refreshDiagnostics();

  themeSelect.addEventListener("change", () => {
    applyThemePreference(themeSelect.value as ThemePreference);
  });

  container.querySelector("#btn-refresh-diag")?.addEventListener("click", () => {
    void refreshDiagnostics();
  });

  container.querySelector("#btn-preview-pill")?.addEventListener("click", () => {
    void j5Bridge.previewOverlay();
  });

  container.querySelector("#btn-probe-lan")?.addEventListener("click", async () => {
    probeBanner.hidden = false;
    probeBanner.textContent = "Consultando modelos disponibles (/models)...";
    try {
      const candidateKey = keyInput.value.trim() || null;
      const report = await j5Bridge.testLanConnection(readDraft(), candidateKey);
      probeBanner.textContent = report.reachable
        ? `OK: ${report.message} -> [${report.available_models.join(", ")}]`
        : `Fallo: ${report.message}`;

      modelsList.innerHTML = "";
      for (const m of report.available_models) {
        const opt = document.createElement("option");
        opt.value = m;
        modelsList.appendChild(opt);
      }
    } catch (err) {
      probeBanner.textContent = `Error: ${String(err)}`;
    }
  });

  container.querySelector("#btn-save-settings")?.addEventListener("click", async () => {
    saveFeedback.textContent = "Guardando...";
    try {
      const newKey = keyInput.value.trim() || null;
      currentSettings = await j5Bridge.saveSettings(readDraft(), newKey, false);
      hydrate(currentSettings);
      await refreshDiagnostics();
      saveFeedback.textContent = "Configuración guardada correctamente.";
    } catch (err) {
      saveFeedback.textContent = `Error: ${String(err)}`;
    }
  });

  container.querySelector("#btn-clear-key")?.addEventListener("click", async () => {
    try {
      currentSettings = await j5Bridge.saveSettings(readDraft(), null, true);
      hydrate(currentSettings);
      saveFeedback.textContent = "API Key eliminada de la bóveda del SO.";
    } catch (err) {
      saveFeedback.textContent = `Error: ${String(err)}`;
    }
  });
}
