import brandLogoUrl from "../../assets/logo-jaalorsa.svg";
import { j5Bridge } from "../bridge";

export async function mountAboutTab(container: HTMLElement): Promise<void> {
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
      <h2>Control y Privacidad</h2>
      <ul class="manual-list">
        <li><strong>Tú eliges el servidor y el modelo:</strong> Funciona con servicios en la nube (OpenAI, Groq, etc.) o servidores propios/locales (Ollama, LM Studio, vLLM, Whisper-server, oMLX, entre otros).</li>
        <li><strong>Sin telemetría oculta:</strong> j5-dict únicamente se comunica con la URL que configures en Ajustes.</li>
        <li><strong>Credenciales seguras:</strong> Tu API Key se guarda cifrada en el gestor de credenciales del sistema operativo y nunca en archivos de texto plano.</li>
        <li><strong>Código abierto (MIT):</strong> Libre para usar, estudiar, modificar y distribuir.</li>
      </ul>
    </div>

    <div class="card">
      <h2>Cómo funciona por dentro</h2>
      <div class="diag-grid">
        <div class="diag-box">
          <div class="diag-title">Aplicación de escritorio</div>
          <div>Construida con Rust, Tauri v2 y TypeScript Vanilla (ligera y rápida)</div>
        </div>
        <div class="diag-box">
          <div class="diag-title">Captura de audio inteligente</div>
          <div>Recorta silencios localmente antes de enviar el audio para ahorrar tiempo y ancho de banda</div>
        </div>
        <div class="diag-box">
          <div class="diag-title">Estándar OpenAI</div>
          <div>Usa <code>/audio/transcriptions</code> para voz a texto y <code>/chat/completions</code> para pulido opcional</div>
        </div>
        <div class="diag-box">
          <div class="diag-title">Diccionario y Perfiles</div>
          <div>Personaliza términos frecuentes, alias fonéticos y comportamiento por aplicación</div>
        </div>
      </div>
    </div>

    <div class="card">
      <h2>Repositorio y Reporte de Bugs</h2>
      <ul class="manual-list">
        <li><strong>Código fuente y Releases:</strong> <code>https://github.com/jaalorsa517/j5-dict</code></li>
        <li><strong>Reportar un error o sugerir mejora:</strong> <code>https://github.com/jaalorsa517/j5-dict/issues</code></li>
      </ul>
    </div>
  `;
}
