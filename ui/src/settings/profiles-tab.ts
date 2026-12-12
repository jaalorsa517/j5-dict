import { j5Bridge, type AppProfile, type DictationMode } from "../bridge";

export async function mountProfilesTab(container: HTMLElement): Promise<void> {
  let profiles: AppProfile[] = [];
  let editingId = 0;

  container.innerHTML = `
    <div class="section-header-row">
      <div>
        <h1>Perfiles Automáticos por Aplicación</h1>
        <p>j5-dict detecta qué aplicación tiene el foco al iniciar el dictado y ajusta el vocabulario y si aplica pulido IA.</p>
      </div>
      <div class="actions-row">
        <button id="btn-new-prof" class="btn btn-primary">+ Nuevo Perfil</button>
      </div>
    </div>

    <div id="prof-feedback" class="status-banner" hidden style="margin-bottom: 14px"></div>

    <div id="prof-form-card" class="card form-drawer" hidden>
      <div class="drawer-header">
        <h2 id="prof-form-title">Nuevo Perfil</h2>
        <button id="btn-cancel-prof" class="btn btn-sm">Cancelar</button>
      </div>
      <div class="grid-2">
        <div class="field">
          <label for="prof-name">Nombre del Perfil</label>
          <input id="prof-name" type="text" placeholder="Ej. Código & Terminal" />
        </div>
        <div class="field">
          <label for="prof-regex">Patrón de Aplicación / Proceso (Regex)</label>
          <input id="prof-regex" type="text" class="mono" placeholder="(?i)(code|cursor|konsole|wezterm)" />
        </div>
      </div>

      <div class="grid-2">
        <div class="field">
          <label for="prof-mode">Modo de dictado para esta App</label>
          <select id="prof-mode">
            <option value="fast_literal">Directo con Diccionario (más rápido)</option>
            <option value="ai_polished">Pulido con IA (mejor redacción)</option>
          </select>
        </div>
        <div class="field">
          <label for="prof-cats">Categorías activas (separadas por coma, o *)</label>
          <input id="prof-cats" type="text" value="tech, global" />
        </div>
      </div>

      <div class="field">
        <label for="prof-style">Instrucciones de estilo para modo IA (opcional)</label>
        <input id="prof-style" type="text" placeholder="Ej. Mantén nombres técnicos en inglés y formato conciso." />
      </div>

      <div class="actions-row">
        <button id="btn-save-prof" class="btn btn-primary">Guardar Perfil</button>
        <button id="btn-reset-prof" class="btn">Limpiar campos</button>
      </div>
    </div>

    <div class="card">
      <div class="table-wrap">
        <table class="table">
          <colgroup>
            <col style="width: 18%" />
            <col style="width: 34%" />
            <col style="width: 13%" />
            <col style="width: 15%" />
            <col style="width: 20%" />
          </colgroup>
          <thead>
            <tr>
              <th>Perfil</th>
              <th>Patrón de App / .exe</th>
              <th>Modo</th>
              <th>Categorías</th>
              <th>Acciones</th>
            </tr>
          </thead>
          <tbody id="profiles-tbody"></tbody>
        </table>
      </div>
    </div>
  `;

  const formCard = container.querySelector("#prof-form-card") as HTMLDivElement;
  const nameInput = container.querySelector("#prof-name") as HTMLInputElement;
  const regexInput = container.querySelector("#prof-regex") as HTMLInputElement;
  const modeSelect = container.querySelector("#prof-mode") as HTMLSelectElement;
  const catsInput = container.querySelector("#prof-cats") as HTMLInputElement;
  const styleInput = container.querySelector("#prof-style") as HTMLInputElement;
  const formTitle = container.querySelector("#prof-form-title") as HTMLHeadingElement;
  const feedback = container.querySelector("#prof-feedback") as HTMLDivElement;
  const tbody = container.querySelector("#profiles-tbody") as HTMLTableSectionElement;

  function showFeedback(msg: string): void {
    feedback.hidden = false;
    feedback.textContent = msg;
  }

  function resetForm(): void {
    editingId = 0;
    formTitle.textContent = "Nuevo Perfil";
    nameInput.value = "";
    regexInput.value = "";
    modeSelect.value = "fast_literal";
    catsInput.value = "*";
    styleInput.value = "";
  }

  function openForm(): void {
    formCard.hidden = false;
    formCard.scrollIntoView({ behavior: "smooth", block: "nearest" });
    nameInput.focus();
  }

  function closeForm(): void {
    formCard.hidden = true;
    resetForm();
  }

  function render(): void {
    tbody.innerHTML = "";
    if (profiles.length === 0) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 5;
      td.textContent = "No hay perfiles configurados. Pulsa '+ Nuevo Perfil' para crear uno.";
      tr.appendChild(td);
      tbody.appendChild(tr);
      return;
    }

    for (const p of profiles) {
      const tr = document.createElement("tr");

      const tdName = document.createElement("td");
      tdName.textContent = p.name;

      const tdRegex = document.createElement("td");
      tdRegex.className = "mono";
      tdRegex.textContent = p.exe_pattern;

      const tdMode = document.createElement("td");
      const modeBadge = document.createElement("span");
      modeBadge.className = p.default_mode === "ai_polished" ? "badge badge-ok" : "badge";
      modeBadge.textContent = p.default_mode === "ai_polished" ? "Pulido IA" : "Directo";
      tdMode.appendChild(modeBadge);

      const tdCats = document.createElement("td");
      tdCats.textContent = p.categories.join(", ");

      const tdAct = document.createElement("td");
      const actWrap = document.createElement("div");
      actWrap.className = "actions-cell";

      const editBtn = document.createElement("button");
      editBtn.className = "btn btn-sm";
      editBtn.textContent = "Editar";
      editBtn.addEventListener("click", () => {
        editingId = p.id;
        formTitle.textContent = `Editando: ${p.name}`;
        nameInput.value = p.name;
        regexInput.value = p.exe_pattern;
        modeSelect.value = p.default_mode;
        catsInput.value = p.categories.join(", ");
        styleInput.value = p.style_prompt;
        openForm();
      });

      const delBtn = document.createElement("button");
      delBtn.className = "btn btn-danger btn-sm";
      delBtn.textContent = "Borrar";
      delBtn.addEventListener("click", async () => {
        await j5Bridge.deleteProfile(p.id);
        showFeedback(`Perfil "${p.name}" eliminado.`);
        await reload();
      });

      actWrap.append(editBtn, delBtn);
      tdAct.appendChild(actWrap);
      tr.append(tdName, tdRegex, tdMode, tdCats, tdAct);
      tbody.appendChild(tr);
    }
  }

  async function reload(): Promise<void> {
    profiles = await j5Bridge.listProfiles();
    render();
  }

  container.querySelector("#btn-new-prof")?.addEventListener("click", () => {
    resetForm();
    openForm();
  });

  container.querySelector("#btn-cancel-prof")?.addEventListener("click", closeForm);
  container.querySelector("#btn-reset-prof")?.addEventListener("click", resetForm);

  container.querySelector("#btn-save-prof")?.addEventListener("click", async () => {
    try {
      const cats = catsInput.value
        .split(",")
        .map((c) => c.trim())
        .filter(Boolean);
      const name = nameInput.value.trim() || "Perfil";
      await j5Bridge.saveProfile({
        id: editingId,
        name,
        exe_pattern: regexInput.value.trim(),
        default_mode: modeSelect.value as DictationMode,
        categories: cats.length > 0 ? cats : ["*"],
        style_prompt: styleInput.value.trim(),
        enabled: true,
      });
      closeForm();
      showFeedback(`Perfil "${name}" guardado correctamente.`);
      await reload();
    } catch (err) {
      showFeedback(`Error: ${String(err)}`);
    }
  });

  await reload();
}
