export function mountManualTab(container: HTMLElement): void {
  container.innerHTML = `
    <div class="section-header">
      <h1>Manual de Uso de j5-dict</h1>
      <p>Todo lo que necesitas para instalar prerrequisitos, conectar tu API compatible con OpenAI y dictar cómodamente en cualquier aplicación.</p>
    </div>

    <div class="card">
      <h2>1. Prerrequisitos</h2>
      <ul class="manual-list">
        <li><strong>Un servidor compatible con la API estándar de OpenAI (requerido):</strong> Puede ser un servicio en la nube (OpenAI, Groq, etc.) o un servidor propio/local (Ollama, LM Studio, vLLM, Whisper-server, Speaches, oMLX, etc.) que exponga <code>/audio/transcriptions</code> (y <code>/chat/completions</code> si usas el modo Pulido con IA).</li>
        <li><strong>Windows:</strong> No requiere instalar nada adicional.</li>
        <li><strong>Linux (X11):</strong> No requiere instalar nada adicional; el atajo global y el pegado automático funcionan de forma nativa.</li>
        <li><strong>Linux (Wayland — KDE Plasma / GNOME):</strong> Funciona de inmediato copiando tu dictado al portapapeles (pega con <span class="kbd-chip">Ctrl+V</span>). Para <em>pegado automático</em> instala <code>wl-clipboard</code> junto con <code>ydotool</code> o <code>dotool</code>. Para el atajo global, crea un atajo personalizado en tu escritorio que ejecute <code>j5-dict --toggle</code>.</li>
        <li><strong>Micrófono:</strong> Un micrófono activo y seleccionado como entrada predeterminada en tu sistema operativo.</li>
      </ul>
    </div>

    <div class="card">
      <h2>2. Cómo dictar en 3 pasos</h2>
      <div class="manual-grid">
        <div class="manual-step">
          <h3>Paso 1 · Coloca el cursor</h3>
          <p>Haz clic en el cuadro de texto o editor donde quieres escribir (navegador, editor de código, chat, documento, terminal, etc.).</p>
        </div>
        <div class="manual-step">
          <h3>Paso 2 · Activa el dictado</h3>
          <p>Pulsa tu atajo global (<span class="kbd-chip">Alt+Shift+D</span> en Windows/Linux X11, <span class="kbd-chip">Option+Shift+D</span> en macOS, o <span class="kbd-chip">j5-dict --toggle</span> en Wayland) o usa el icono en la bandeja del sistema.</p>
        </div>
        <div class="manual-step">
          <h3>Paso 3 · Habla y suelta</h3>
          <p>Mientras grabas, verás el <strong>icono de la bandeja con punto rojo</strong> y el <strong>indicador flotante animado</strong>. Al detener la grabación, el texto se transcribe y se pega (o copia) automáticamente.</p>
        </div>
      </div>
    </div>

    <div class="card">
      <h2>3. Semáforo del Icono en la Barra de Tareas</h2>
      <ul class="manual-list">
        <li><strong>Icono normal:</strong> Listo y esperando tu atajo.</li>
        <li><strong>Punto rojo:</strong> Micrófono abierto — grabando tu voz.</li>
        <li><strong>Punto índigo:</strong> Enviando audio a tu servidor de IA y preparando el texto.</li>
        <li><strong>Punto naranja (<code>!</code>):</strong> Ocurrió un error — haz clic en el icono para abrir la ventana y revisar el detalle.</li>
      </ul>
    </div>

    <div class="card">
      <h2>4. Directo con Diccionario vs Pulido con IA</h2>
      <p style="font-size: 13px; color: var(--text-secondary); margin-top: 0">
        Siempre usas un <strong>único atajo de dictado</strong>. En <em>Conexión &amp; Ajustes</em> eliges tu modo predeterminado (y puedes personalizarlo por aplicación en <em>Perfiles por App</em>):
      </p>
      <ul class="manual-list">
        <li><strong>Directo con Diccionario Personal:</strong> Transcribe tu voz usando tus palabras prioritarias y aplica correcciones fonéticas al instante. Es el modo más rápido y fiel a lo que dices.</li>
        <li><strong>Pulido con IA:</strong> Pasa el texto transcrito por tu modelo LLM configurado para limpiar muletillas, mejorar puntuación y aplicar el estilo que prefieras sin cambiar tus términos técnicos.</li>
      </ul>
    </div>

    <div class="card">
      <h2>5. Mis Palabras (Diccionario Personal)</h2>
      <ul class="manual-list">
        <li><strong>Palabra Canónica:</strong> La forma exacta en que debe escribirse (ej. nombres propios, siglas o marcas).</li>
        <li><strong>Alias Fonéticos:</strong> Cómo suele equivocarse el reconocedor al escuchar esa palabra, separados por comas.</li>
        <li><strong>Prioridad (1-10):</strong> Las palabras más prioritarias se envían como pista al modelo de voz para mejorar el acierto desde el primer momento.</li>
        <li><strong>Aprendizaje en 1 clic:</strong> En <em>Historial &amp; Aprendizaje</em>, pulsa <strong>+ Aprender palabra</strong> en cualquier dictado para corregir un error y recordarlo para siempre.</li>
      </ul>
    </div>

    <div class="card">
      <h2>6. Perfiles por Aplicación</h2>
      <p style="font-size: 13px; color: var(--text-secondary); margin: 0">
        Al iniciar el dictado, j5-dict detecta qué aplicación tiene el foco (por ejemplo <code>code</code>, <code>firefox</code>, <code>slack</code>) y, si coincide con un perfil, activa automáticamente sus categorías de vocabulario, elige entre modo <em>Directo</em> o <em>Pulido IA</em> y aplica sus instrucciones de estilo.
      </p>
    </div>
  `;
}
