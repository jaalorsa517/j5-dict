import { j5Bridge, type DictationRecord } from "../bridge";

export interface HistoryTabController {
  refresh: () => Promise<void>;
}

export async function mountHistoryTab(
  container: HTMLElement,
  onLearned: () => Promise<void>
): Promise<HistoryTabController> {
  container.innerHTML = `
    <div class="section-header-row">
      <div>
        <h1>Historial Local & Aprendizaje en 1 Clic</h1>
        <p>Todo este registro vive únicamente en tu base local j5-dict.db. Si el STT confundió una palabra, enséñasela para que no vuelva a fallar.</p>
      </div>
      <div class="actions-row">
        <button id="btn-open-learn" class="btn btn-primary">+ Enseñar Corrección</button>
        <button id="btn-clear-history" class="btn btn-danger">Vaciar Historial</button>
      </div>
    </div>

    <div id="learn-feedback" class="status-banner" hidden style="margin-bottom: 14px"></div>

    <div id="learn-form-card" class="card form-drawer" hidden>
      <div class="drawer-header">
        <h2>Enseñar Corrección Rápida al Diccionario</h2>
        <button id="btn-cancel-learn" class="btn btn-sm">Cancelar</button>
      </div>
      <div class="grid-2">
        <div class="field">
          <label for="learn-wrong">Lo que transcribió mal (fonético)</label>
          <input id="learn-wrong" type="text" placeholder="Ej. light llm" />
        </div>
        <div class="field">
          <label for="learn-right">Tu palabra correcta (canónica)</label>
          <input id="learn-right" type="text" placeholder="Ej. LiteLLM" />
        </div>
      </div>
      <div class="actions-row">
        <input id="learn-cat" type="text" value="global" placeholder="Categoría" style="width: 140px; background: var(--bg-input); border: 1px solid var(--border-strong); color: var(--text-primary); border-radius: 6px; padding: 7px 10px;" />
        <button id="btn-learn" class="btn btn-primary">Guardar Corrección</button>
      </div>
    </div>

    <div class="card">
      <h2>Últimos Dictados</h2>
      <div id="history-list"></div>
    </div>
  `;

  const formCard = container.querySelector("#learn-form-card") as HTMLDivElement;
  const wrongInput = container.querySelector("#learn-wrong") as HTMLInputElement;
  const rightInput = container.querySelector("#learn-right") as HTMLInputElement;
  const catInput = container.querySelector("#learn-cat") as HTMLInputElement;
  const feedback = container.querySelector("#learn-feedback") as HTMLDivElement;
  const listEl = container.querySelector("#history-list") as HTMLDivElement;

  function showFeedback(msg: string): void {
    feedback.hidden = false;
    feedback.textContent = msg;
  }

  function openLearnForm(prefillWrong = ""): void {
    wrongInput.value = prefillWrong;
    rightInput.value = "";
    formCard.hidden = false;
    formCard.scrollIntoView({ behavior: "smooth", block: "nearest" });
    if (prefillWrong) {
      rightInput.focus();
    } else {
      wrongInput.focus();
    }
  }

  function closeLearnForm(): void {
    formCard.hidden = true;
    wrongInput.value = "";
    rightInput.value = "";
  }

  function renderRecords(records: DictationRecord[]): void {
    listEl.innerHTML = "";
    if (records.length === 0) {
      listEl.innerHTML = `<div class="live-status">Aún no hay dictados registrados en este equipo.</div>`;
      return;
    }

    for (const rec of records) {
      const row = document.createElement("div");
      row.className = "history-item";

      const headerRow = document.createElement("div");
      headerRow.className = "history-header-row";

      const meta = document.createElement("div");
      meta.className = "history-meta";
      const modeLabel = rec.mode === "ai_polished" ? "Pulido IA" : "Directo";
      const llmInfo = rec.llm_latency_ms > 0 ? ` · LLM ${rec.llm_latency_ms} ms` : "";
      meta.textContent = `${rec.profile_name} (${modeLabel}) · ${rec.target_exe || "SO"} · STT ${rec.stt_latency_ms} ms${llmInfo}`;

      const learnBtn = document.createElement("button");
      learnBtn.className = "btn btn-sm";
      learnBtn.textContent = "+ Aprender palabra";
      learnBtn.addEventListener("click", () => {
        openLearnForm(rec.raw_text);
      });

      headerRow.append(meta, learnBtn);

      const raw = document.createElement("div");
      raw.className = "history-raw";
      raw.textContent = `STT crudo: ${rec.raw_text}`;

      const fin = document.createElement("div");
      fin.className = "history-final";
      fin.textContent = rec.final_text;

      row.append(headerRow, raw, fin);
      listEl.appendChild(row);
    }
  }

  async function refresh(): Promise<void> {
    const records = await j5Bridge.listHistory(40);
    renderRecords(records);
  }

  container.querySelector("#btn-open-learn")?.addEventListener("click", () => {
    openLearnForm();
  });

  container.querySelector("#btn-cancel-learn")?.addEventListener("click", closeLearnForm);

  container.querySelector("#btn-learn")?.addEventListener("click", async () => {
    try {
      const saved = await j5Bridge.learnCorrection(
        wrongInput.value.trim(),
        rightInput.value.trim(),
        catInput.value.trim() || "global"
      );
      closeLearnForm();
      showFeedback(
        `Aprendida: "${saved.canonical}" (alias: ${saved.phonetic_aliases.join(", ")})`
      );
      await onLearned();
    } catch (err) {
      showFeedback(`Error: ${String(err)}`);
    }
  });

  container.querySelector("#btn-clear-history")?.addEventListener("click", async () => {
    await j5Bridge.clearHistory();
    showFeedback("Historial local vaciado.");
    await refresh();
  });

  await refresh();
  return { refresh };
}
