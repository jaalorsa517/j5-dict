import brandLogoUrl from "../../assets/logo-jaalorsa.svg";
import { j5Bridge, type UpdateCheckResult } from "../bridge";

const LINKS = {
  repo: "https://github.com/jaalorsa517/j5-dict",
  releases: "https://github.com/jaalorsa517/j5-dict/releases",
  issues: "https://github.com/jaalorsa517/j5-dict/issues",
  bugReport:
    "https://github.com/jaalorsa517/j5-dict/issues/new?template=bug_report.yml",
  featureRequest:
    "https://github.com/jaalorsa517/j5-dict/issues/new?template=feature_request.yml",
  donate: "https://paypal.me/jaalorsa",
} as const;

export interface AboutTabController {
  checkSilently: () => Promise<void>;
}

export async function mountAboutTab(
  container: HTMLElement,
  onUpdateAvailable?: (result: UpdateCheckResult) => void
): Promise<AboutTabController> {
  let version = "1.0.0";
  try {
    version = await j5Bridge.getAppVersion();
  } catch {
    version = "1.0.0";
  }

  container.innerHTML = `
    <div class="section-header">
      <h1>Acerca de j5-dict</h1>
      <p>Aplicación abierta de dictado por voz con IA para escritorio.</p>
    </div>

    <div class="card">
      <div class="about-hero">
        <img class="about-logo" src="${brandLogoUrl}" alt="j5-dict logo" />
        <div>
          <h2 style="margin: 0 0 6px 0; font-size: 20px">j5-dict</h2>
          <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 8px">
            <span class="badge badge-ok">Versión v${version}</span>
            <span class="badge">Licencia MIT (Open Source)</span>
            <span class="badge">API estándar OpenAI</span>
          </div>
          <p style="margin: 0; font-size: 13px; color: var(--text-secondary)">
            Dictado por voz multiplataforma diseñado para conectarse a cualquier servidor compatible con la API estándar de OpenAI y usar el modelo que tú elijas.
          </p>
        </div>
      </div>
    </div>

    <div class="card">
      <div class="about-update-row">
        <div>
          <h2 style="margin: 0 0 4px 0">Actualizaciones</h2>
          <p style="margin: 0; font-size: 13px; color: var(--text-secondary)">
            Comprueba en GitHub Releases si existe una versión más reciente de j5-dict.
          </p>
        </div>
        <button id="btn-check-updates" class="btn btn-sm">
          Buscar actualizaciones
        </button>
      </div>
      <div id="about-update-status" class="status-banner" style="display: none"></div>
    </div>

    <div class="card">
      <h2>Soporte, Reportes y Donación</h2>
      <p style="margin: 0 0 14px 0; font-size: 13px; color: var(--text-secondary)">
        Si encuentras un error, necesitas ayuda o tienes una sugerencia, repórtalo en GitHub. Si <strong>j5-dict</strong> te resulta útil en tu día a día, considera apoyar su desarrollo y mantenimiento.
      </p>
      <div class="actions-row">
        <button class="btn btn-primary about-action-btn" data-open-url="${LINKS.donate}">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M20.062 8.447c-.727-2.125-2.534-3.499-5.422-4.125l-.421-.101-.328 2.063.421.071c2.148.421 2.898 1.414 3.031 2.921.141 1.625-.664 2.821-2.391 3.563-1.031.438-2.227.601-3.562.484l-.531-.039-.422 2.641.531.047c2.375.219 4.281.016 5.688-.601 2.156-.953 3.656-3.141 3.406-6.924z"/>
            <path d="M13.547 15.009c-1.344-.117-2.656-.281-3.938-.492l-.531-.086-.422 2.641.531.094c1.461.258 2.961.445 4.5.578l.421-2.656-.561-.079z"/>
            <path d="M8.531 3.415C6.469 3.095 5 4.251 4.25 6.649c-.648 2.094-.469 4.148.531 6.101.938 1.836 2.375 3.141 4.281 3.875l-.422 2.641c-2.828-.906-4.906-2.656-6.234-5.25-1.313-2.547-1.469-5.188-.469-7.906C3.125 3.095 5.562 1.251 8.953 1.345l-.422 2.07z"/>
          </svg>
          Donar con PayPal
        </button>
        <button class="btn about-action-btn" data-open-url="${LINKS.bugReport}">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0zM12 9v4M12 17h.01"></path>
          </svg>
          Reportar problema
        </button>
        <button class="btn about-action-btn" data-open-url="${LINKS.featureRequest}">
          Sugerir mejora
        </button>
        <button class="btn about-action-btn" data-open-url="${LINKS.releases}">
          Ver Releases
        </button>
      </div>
      <div id="about-link-status" class="status-banner" style="display: none"></div>
      <ul class="manual-list about-links-list">
        <li><strong>Soporte y Reportes (Issues):</strong> <code>${LINKS.issues}</code></li>
        <li><strong>Código fuente y Releases:</strong> <code>${LINKS.repo}</code></li>
        <li><strong>Donaciones (PayPal):</strong> <code>${LINKS.donate}</code></li>
      </ul>
    </div>

    <div class="card">
      <h2>Control y Privacidad</h2>
      <ul class="manual-list">
        <li><strong>Tú eliges el servidor y el modelo:</strong> Funciona con servicios en la nube (OpenAI, Groq, etc.) o servidores propios/locales (Ollama, LM Studio, vLLM, Whisper-server, oMLX, entre otros).</li>
        <li><strong>Sin telemetría oculta:</strong> j5-dict únicamente se comunica con la URL que configures en Ajustes (y con GitHub solo para comprobar nuevas versiones).</li>
        <li><strong>Credenciales seguras:</strong> Tu API Key se guarda cifrada en el gestor de credenciales del sistema operativo y nunca en archivos de texto plano.</li>
        <li><strong>Código abierto (MIT):</strong> Libre para usar, estudiar, modificar y distribuir.</li>
      </ul>
    </div>
  `;

  const statusEl = container.querySelector<HTMLDivElement>("#about-link-status");
  const updateBtn = container.querySelector<HTMLButtonElement>("#btn-check-updates");
  const updateStatusEl = container.querySelector<HTMLDivElement>("#about-update-status");

  async function openUrl(url: string): Promise<void> {
    try {
      await j5Bridge.openExternalUrl(url);
      if (statusEl) statusEl.style.display = "none";
    } catch (err) {
      if (statusEl) {
        statusEl.style.display = "block";
        statusEl.textContent = `No se pudo abrir el enlace automáticamente (${String(err)}). Puedes copiar la URL desde la lista inferior.`;
      }
    }
  }

  function renderUpdateResult(result: UpdateCheckResult): void {
    if (!updateStatusEl) return;
    updateStatusEl.style.display = "block";
    updateStatusEl.classList.remove("status-banner-ok", "status-banner-err");

    if (result.update_available) {
      updateStatusEl.classList.add("status-banner-ok");
      updateStatusEl.innerHTML = "";

      const row = document.createElement("div");
      row.className = "about-update-row";

      const text = document.createElement("span");
      text.textContent = result.message;

      const downloadBtn = document.createElement("button");
      downloadBtn.className = "btn btn-primary btn-sm";
      downloadBtn.textContent = "Descargar actualización";
      downloadBtn.addEventListener("click", () => {
        void openUrl(result.release_url);
      });

      row.append(text, downloadBtn);
      updateStatusEl.appendChild(row);
      onUpdateAvailable?.(result);
    } else {
      updateStatusEl.textContent = result.message;
    }
  }

  async function runUpdateCheck(silent: boolean): Promise<void> {
    if (updateBtn) {
      updateBtn.disabled = true;
      updateBtn.textContent = "Buscando...";
    }
    if (!silent && updateStatusEl) {
      updateStatusEl.style.display = "block";
      updateStatusEl.classList.remove("status-banner-ok", "status-banner-err");
      updateStatusEl.textContent = "Buscando nuevas versiones en GitHub...";
    }

    try {
      const result = await j5Bridge.checkForUpdates();
      if (!silent || result.update_available) {
        renderUpdateResult(result);
      }
    } catch (err) {
      if (!silent && updateStatusEl) {
        updateStatusEl.style.display = "block";
        updateStatusEl.classList.remove("status-banner-ok");
        updateStatusEl.classList.add("status-banner-err");
        updateStatusEl.textContent = `Error al comprobar actualizaciones: ${String(err)}`;
      }
    } finally {
      if (updateBtn) {
        updateBtn.disabled = false;
        updateBtn.textContent = "Buscar actualizaciones";
      }
    }
  }

  updateBtn?.addEventListener("click", () => {
    void runUpdateCheck(false);
  });

  container.querySelectorAll<HTMLButtonElement>("[data-open-url]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const url = btn.dataset.openUrl;
      if (url) {
        void openUrl(url);
      }
    });
  });

  return {
    checkSilently: () => runUpdateCheck(true),
  };
}
