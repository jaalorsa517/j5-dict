import { j5Bridge, type VocabularyTerm } from "../bridge";

export async function mountVocabularyTab(container: HTMLElement): Promise<void> {
  let terms: VocabularyTerm[] = [];
  let editingId: number | null = null;

  container.innerHTML = `
    <div class="section-header-row">
      <div>
        <h1>Mis Palabras Comunes (Diccionario Personal)</h1>
        <p>Ayudan a tu servidor de IA a reconocer términos propios, corrigen confusiones fonéticas al instante y guían la redacción.</p>
      </div>
      <div class="actions-row">
        <button id="btn-new-term" class="btn btn-primary">+ Nueva Palabra</button>
        <button id="btn-toggle-json" class="btn">Importar / Exportar JSON</button>
      </div>
    </div>

    <div id="term-feedback" class="status-banner" hidden style="margin-bottom: 14px"></div>

    <div id="term-form-card" class="card form-drawer" hidden>
      <div class="drawer-header">
        <h2 id="term-form-title">Nueva Palabra</h2>
        <button id="btn-cancel-term" class="btn btn-sm">Cancelar</button>
      </div>
      <div class="grid-2">
        <div class="field">
          <label for="term-canonical">Palabra o Frase Exacta (Canónica)</label>
          <input id="term-canonical" type="text" placeholder="Ej. LiteLLM, CosmosMock, j5-dict" />
        </div>
        <div class="field">
          <label for="term-aliases">Variantes mal escuchadas (separadas por coma)</label>
          <input id="term-aliases" type="text" placeholder="Ej. light llm, laite ele ele eme" />
        </div>
      </div>

      <div class="grid-2">
        <div class="field">
          <label for="term-category">Categoría (ej. global, tech, negocio)</label>
          <input id="term-category" type="text" value="tech" />
        </div>
        <div class="field">
          <label for="term-priority">Prioridad en prompt STT (1 a 10)</label>
          <input id="term-priority" type="number" min="1" max="10" value="9" />
        </div>
      </div>

      <div class="actions-row">
        <button id="btn-save-term" class="btn btn-primary">Guardar Palabra</button>
        <button id="btn-reset-term" class="btn">Limpiar campos</button>
      </div>
    </div>

    <div id="json-card" class="card form-drawer" hidden>
      <div class="drawer-header">
        <h2>Portabilidad JSON (Importar / Exportar)</h2>
        <button id="btn-close-json" class="btn btn-sm">Cerrar</button>
      </div>
      <div class="actions-row" style="margin-bottom: 10px">
        <button id="btn-export-json" class="btn btn-sm">Cargar respaldo actual</button>
        <button id="btn-apply-import" class="btn btn-primary btn-sm">Aplicar Importación desde texto</button>
      </div>
      <div class="field" style="margin-bottom: 0">
        <textarea id="json-area" rows="6" class="mono" placeholder="Pega aquí tu respaldo JSON de j5-dict o pulsa 'Cargar respaldo actual'..."></textarea>
      </div>
    </div>

    <div class="card">
      <div class="field">
        <input id="term-search" type="text" placeholder="Filtrar mis palabras..." />
      </div>
      <div class="table-wrap">
        <table class="table">
          <colgroup>
            <col style="width: 22%" />
            <col style="width: 34%" />
            <col style="width: 14%" />
            <col style="width: 10%" />
            <col style="width: 20%" />
          </colgroup>
          <thead>
            <tr>
              <th>Término</th>
              <th>Alias Fonéticos</th>
              <th>Categoría</th>
              <th>Prioridad</th>
              <th>Acciones</th>
            </tr>
          </thead>
          <tbody id="terms-tbody"></tbody>
        </table>
      </div>
    </div>
  `;

  const formCard = container.querySelector("#term-form-card") as HTMLDivElement;
  const jsonCard = container.querySelector("#json-card") as HTMLDivElement;
  const canonicalInput = container.querySelector("#term-canonical") as HTMLInputElement;
  const aliasesInput = container.querySelector("#term-aliases") as HTMLInputElement;
  const categoryInput = container.querySelector("#term-category") as HTMLInputElement;
  const priorityInput = container.querySelector("#term-priority") as HTMLInputElement;
  const formTitle = container.querySelector("#term-form-title") as HTMLHeadingElement;
  const feedback = container.querySelector("#term-feedback") as HTMLDivElement;
  const searchInput = container.querySelector("#term-search") as HTMLInputElement;
  const tbody = container.querySelector("#terms-tbody") as HTMLTableSectionElement;
  const jsonArea = container.querySelector("#json-area") as HTMLTextAreaElement;

  function showFeedback(msg: string): void {
    feedback.hidden = false;
    feedback.textContent = msg;
  }

  function resetForm(): void {
    editingId = null;
    formTitle.textContent = "Nueva Palabra";
    canonicalInput.value = "";
    aliasesInput.value = "";
    categoryInput.value = "tech";
    priorityInput.value = "9";
  }

  function openForm(): void {
    jsonCard.hidden = true;
    formCard.hidden = false;
    formCard.scrollIntoView({ behavior: "smooth", block: "nearest" });
    canonicalInput.focus();
  }

  function closeForm(): void {
    formCard.hidden = true;
    resetForm();
  }

  function renderTable(): void {
    const q = searchInput.value.trim().toLowerCase();
    tbody.innerHTML = "";
    const filtered = terms.filter(
      (t) =>
        !q ||
        t.canonical.toLowerCase().includes(q) ||
        t.category.toLowerCase().includes(q) ||
        t.phonetic_aliases.some((a) => a.toLowerCase().includes(q))
    );

    if (filtered.length === 0) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 5;
      td.textContent = q
        ? "Ninguna palabra coincide con el filtro."
        : "Tu diccionario está vacío. Pulsa '+ Nueva Palabra' para agregar términos.";
      tr.appendChild(td);
      tbody.appendChild(tr);
      return;
    }

    for (const term of filtered) {
      const tr = document.createElement("tr");

      const tdWord = document.createElement("td");
      const strong = document.createElement("strong");
      strong.textContent = term.canonical;
      tdWord.appendChild(strong);

      const tdAliases = document.createElement("td");
      tdAliases.className = "mono";
      tdAliases.textContent = term.phonetic_aliases.join(", ") || "—";

      const tdCat = document.createElement("td");
      const badge = document.createElement("span");
      badge.className = "badge";
      badge.textContent = term.category;
      tdCat.appendChild(badge);

      const tdPrio = document.createElement("td");
      tdPrio.textContent = String(term.priority);

      const tdAct = document.createElement("td");
      const actWrap = document.createElement("div");
      actWrap.className = "actions-cell";

      const editBtn = document.createElement("button");
      editBtn.className = "btn btn-sm";
      editBtn.textContent = "Editar";
      editBtn.addEventListener("click", () => {
        editingId = term.id;
        formTitle.textContent = `Editando: ${term.canonical}`;
        canonicalInput.value = term.canonical;
        aliasesInput.value = term.phonetic_aliases.join(", ");
        categoryInput.value = term.category;
        priorityInput.value = String(term.priority);
        openForm();
      });

      const delBtn = document.createElement("button");
      delBtn.className = "btn btn-danger btn-sm";
      delBtn.textContent = "Borrar";
      delBtn.addEventListener("click", async () => {
        await j5Bridge.deleteTerm(term.id);
        showFeedback(`Palabra "${term.canonical}" eliminada.`);
        await reload();
      });

      actWrap.append(editBtn, delBtn);
      tdAct.appendChild(actWrap);
      tr.append(tdWord, tdAliases, tdCat, tdPrio, tdAct);
      tbody.appendChild(tr);
    }
  }

  async function reload(): Promise<void> {
    terms = await j5Bridge.listTerms();
    renderTable();
  }

  searchInput.addEventListener("input", renderTable);

  container.querySelector("#btn-new-term")?.addEventListener("click", () => {
    resetForm();
    openForm();
  });

  container.querySelector("#btn-cancel-term")?.addEventListener("click", closeForm);
  container.querySelector("#btn-reset-term")?.addEventListener("click", resetForm);

  container.querySelector("#btn-toggle-json")?.addEventListener("click", () => {
    formCard.hidden = true;
    jsonCard.hidden = !jsonCard.hidden;
  });

  container.querySelector("#btn-close-json")?.addEventListener("click", () => {
    jsonCard.hidden = true;
  });

  container.querySelector("#btn-save-term")?.addEventListener("click", async () => {
    try {
      const canonical = canonicalInput.value.trim();
      const aliases = aliasesInput.value
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      await j5Bridge.saveTerm({
        id: editingId,
        canonical,
        phonetic_aliases: aliases,
        category: categoryInput.value.trim() || "global",
        priority: Number.parseInt(priorityInput.value, 10) || 8,
        enabled: true,
      });
      closeForm();
      showFeedback(`Palabra "${canonical}" guardada correctamente.`);
      await reload();
    } catch (err) {
      showFeedback(`Error: ${String(err)}`);
    }
  });

  container.querySelector("#btn-export-json")?.addEventListener("click", async () => {
    jsonArea.value = await j5Bridge.exportVocabularyJson();
    showFeedback("JSON exportado listo para copiar.");
  });

  container.querySelector("#btn-apply-import")?.addEventListener("click", async () => {
    try {
      const imported = await j5Bridge.importVocabularyJson(jsonArea.value);
      jsonCard.hidden = true;
      showFeedback(`Se importaron ${imported} términos correctamente.`);
      await reload();
    } catch (err) {
      showFeedback(`Error importando: ${String(err)}`);
    }
  });

  await reload();
}
