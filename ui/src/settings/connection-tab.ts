import {
  j5Bridge,
  type EnvironmentDiagnostics,
  type LanConnectionSettings,
  type ThemePreference,
} from "../bridge";
import { applyThemePreference } from "../theme";

function formatCapturedShortcut(evt: KeyboardEvent): string | null {
  const ignoredKeys = new Set([
    "Control",
    "Alt",
    "Shift",
    "Meta",
    "AltGraph",
    "CapsLock",
    "Tab",
  ]);
  if (ignoredKeys.has(evt.key)) return null;

  const parts: string[] = [];
  if (evt.ctrlKey) parts.push("Ctrl");
  if (evt.altKey) parts.push("Alt");
  if (evt.shiftKey) parts.push("Shift");
  if (evt.metaKey) parts.push("Super");

  if (parts.length === 0) return null;

  let mainKey = evt.key;
  if (evt.code === "Space" || mainKey === " ") {
    mainKey = "Space";
  } else if (mainKey.length === 1) {
    mainKey = mainKey.toUpperCase();
  } else if (mainKey.startsWith("Arrow")) {
    mainKey = mainKey.replace("Arrow", "");
  }

  parts.push(mainKey);
  return parts.join("+");
}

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
    <div class="sticky-settings-header">
      <div class="section-header" style="margin-bottom: 0">
        <h1>Conexión & Ajustes</h1>
        <p>Configura tu servidor de IA, apariencia y dictado. El botón guarda todos los ajustes de esta vista.</p>
      </div>
      <div class="sticky-settings-actions">
        <span id="dirty-badge" class="badge badge-warn" hidden>Cambios sin guardar</span>
        <span id="save-feedback" class="live-status"></span>
        <button id="btn-save-settings" class="btn btn-primary" type="button">Guardar cambios</button>
      </div>
    </div>

    <div class="card">
      <h2>1. Servidor de IA (API estándar OpenAI)</h2>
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
        <button id="btn-probe-lan" class="btn" type="button">Probar conexión y listar modelos</button>
        <button id="btn-clear-key" class="btn btn-danger btn-sm" type="button">Borrar API Key guardada</button>
      </div>
      <div id="probe-banner" class="status-banner" hidden></div>
    </div>

    <div class="card">
      <h2>2. Dictado, Apariencia y Audio</h2>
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

        <div id="hotkey-native-wrap" class="field">
          <label for="cfg-hotkey-fast">Atajo Global de Dictado (registrado por j5-dict)</label>
          <div class="hotkey-input-row">
            <input id="cfg-hotkey-fast" type="text" class="mono" placeholder="Alt+Shift+D" />
            <button id="btn-capture-hotkey" class="btn btn-sm" type="button">Grabar</button>
          </div>
          <span class="field-hint">
            j5-dict registra este atajo en tu sistema automáticamente. Déjalo vacío si prefieres gestionarlo desde los ajustes del SO.
          </span>
        </div>

        <div id="hotkey-wayland-wrap" class="field" hidden>
          <label>Atajo Global en Linux Wayland</label>
          <div class="wayland-shortcut-box">
            <span>En Wayland, por seguridad del escritorio, el atajo global se configura en los ajustes de tu sistema apuntando a:</span>
            <div class="wayland-cmd-row">
              <code class="mono">j5-dict --toggle</code>
              <button id="btn-copy-wayland-cmd" class="btn btn-sm" type="button">Copiar comando</button>
            </div>
          </div>
        </div>
      </div>

      <details id="hotkey-secondary-wrap" style="margin: 2px 0 12px 0">
        <summary style="cursor: pointer; font-size: 12px; color: var(--text-muted)">
          Atajo secundario opcional (solo si deseas un segundo atajo para forzar Pulido IA)
        </summary>
        <div class="field" style="margin-top: 8px">
          <label for="cfg-hotkey-ai">Atajo Secundario Pulido IA (dejar vacío para usar un único dictado)</label>
          <input id="cfg-hotkey-ai" type="text" class="mono" placeholder="Opcional, ej. Ctrl+Alt+D" />
        </div>
      </details>

      <label class="checkbox-row">
        <input id="cfg-ptt" type="checkbox" />
        <span>Modo <strong>Push-to-Talk</strong> (mantener presionado para hablar; desactívalo para modo <strong>Toggle</strong>: 1 toque inicia, 2º toque transcribe)</span>
      </label>

      <details style="margin-top: 10px">
        <summary style="cursor: pointer; font-size: 12px; color: var(--text-muted)">
          Ajustes avanzados de audio y reconocimiento
        </summary>
        <div style="margin-top: 12px">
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
        </div>
      </details>
    </div>

    <div class="card">
      <h2>3. Estado del Equipo & Indicador Flotante</h2>
      <div id="env-diagnostics">Comprobando estado del equipo...</div>
      <div class="actions-row" style="margin-top: 12px">
        <button id="btn-refresh-diag" class="btn btn-sm" type="button">Volver a comprobar</button>
        <button id="btn-preview-pill" class="btn btn-sm" type="button">Probar indicador flotante</button>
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
  const hkNativeWrap = container.querySelector("#hotkey-native-wrap") as HTMLDivElement;
  const hkWaylandWrap = container.querySelector("#hotkey-wayland-wrap") as HTMLDivElement;
  const hkSecondaryWrap = container.querySelector("#hotkey-secondary-wrap") as HTMLDetailsElement;
  const captureHotkeyBtn = container.querySelector("#btn-capture-hotkey") as HTMLButtonElement;
  const copyWaylandBtn = container.querySelector("#btn-copy-wayland-cmd") as HTMLButtonElement;
  const pttInput = container.querySelector("#cfg-ptt") as HTMLInputElement;
  const langSelect = container.querySelector("#cfg-lang") as HTMLSelectElement;
  const vadInput = container.querySelector("#cfg-vad") as HTMLInputElement;
  const fuzzyInput = container.querySelector("#cfg-fuzzy") as HTMLInputElement;
  const probeBanner = container.querySelector("#probe-banner") as HTMLDivElement;
  const saveFeedback = container.querySelector("#save-feedback") as HTMLSpanElement;
  const dirtyBadge = container.querySelector("#dirty-badge") as HTMLSpanElement;

  let isCapturingHotkey = false;

  function setDirty(dirty: boolean): void {
    dirtyBadge.hidden = !dirty;
    if (dirty) {
      saveFeedback.textContent = "";
    }
  }

  function stopHotkeyCapture(): void {
    isCapturingHotkey = false;
    hkFastInput.classList.remove("hotkey-recording");
    captureHotkeyBtn.textContent = "Grabar";
  }

  function applyPlatformShortcutUi(diag: EnvironmentDiagnostics): void {
    const isWayland =
      diag.platform.os === "linux" && diag.platform.session_type === "Wayland";
    hkNativeWrap.hidden = isWayland;
    hkWaylandWrap.hidden = !isWayland;
    hkSecondaryWrap.hidden = isWayland;
  }

  async function refreshDiagnostics(): Promise<void> {
    try {
      const diag = await j5Bridge.getEnvironmentDiagnostics();
      diagEl.innerHTML = renderDiagnosticsHtml(diag);
      applyPlatformShortcutUi(diag);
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
    setDirty(false);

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

  const watchedInputs: HTMLElement[] = [
    urlInput,
    keyInput,
    sttInput,
    llmInput,
    themeSelect,
    langSelect,
    defaultModeSelect,
    hkFastInput,
    hkAiInput,
    pttInput,
    vadInput,
    fuzzyInput,
  ];
  watchedInputs.forEach((el) => {
    el.addEventListener("input", () => setDirty(true));
    el.addEventListener("change", () => setDirty(true));
  });

  captureHotkeyBtn.addEventListener("click", () => {
    if (isCapturingHotkey) {
      stopHotkeyCapture();
      return;
    }
    isCapturingHotkey = true;
    hkFastInput.classList.add("hotkey-recording");
    captureHotkeyBtn.textContent = "Pulsa teclas...";
    hkFastInput.focus();
  });

  hkFastInput.addEventListener("keydown", (evt) => {
    if (!isCapturingHotkey) return;
    evt.preventDefault();
    evt.stopPropagation();

    if (evt.key === "Escape") {
      stopHotkeyCapture();
      return;
    }
    const combo = formatCapturedShortcut(evt);
    if (combo) {
      hkFastInput.value = combo;
      setDirty(true);
      stopHotkeyCapture();
    }
  });

  hkFastInput.addEventListener("blur", () => {
    if (isCapturingHotkey) {
      stopHotkeyCapture();
    }
  });

  copyWaylandBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText("j5-dict --toggle");
      copyWaylandBtn.textContent = "¡Copiado!";
      setTimeout(() => {
        copyWaylandBtn.textContent = "Copiar comando";
      }, 1600);
    } catch {
      copyWaylandBtn.textContent = "j5-dict --toggle";
    }
  });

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
      saveFeedback.textContent = "Guardado ✓";
    } catch (err) {
      saveFeedback.textContent = `Error: ${String(err)}`;
    }
  });

  container.querySelector("#btn-clear-key")?.addEventListener("click", async () => {
    try {
      currentSettings = await j5Bridge.saveSettings(readDraft(), null, true);
      hydrate(currentSettings);
      saveFeedback.textContent = "API Key eliminada.";
    } catch (err) {
      saveFeedback.textContent = `Error: ${String(err)}`;
    }
  });
}
