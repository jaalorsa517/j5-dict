# j5-dict

Dictado por voz potenciado por IA para tu computadora. Hablas, la IA escribe. Tú eliges qué IA usar.

[![Donate with PayPal](https://img.shields.io/badge/Donate-PayPal-blue.svg?style=for-the-badge&logo=paypal)](https://paypal.me/jaalorsa)

---

## ¿Qué es j5-dict?

**j5-dict** es una aplicación de escritorio ligera y gratuita que convierte tu voz en texto en cualquier programa donde estés escribiendo (navegador, correo, documentos, chat, editor de código, terminal, etc.).

Funciona con **cualquier proveedor de IA compatible con la API estándar de OpenAI**, ya sea en la nube (OpenAI, Groq, entre otros) o en tu propia computadora/red local (Ollama, LM Studio, Whisper-server, oMLX, etc.).

- **Sin cuentas obligatorias ni suscripciones propias:** solo conectas tu servicio de IA favorito.
- **Privacidad ante todo:** sin telemetría ni servidores intermedios. Tu audio va únicamente a la dirección que tú configures.
- **Credenciales seguras:** tu API key se guarda cifrada en el gestor de contraseñas de tu sistema operativo.

---

## Plataformas compatibles

| Sistema operativo | Soporte | Archivos disponibles |
|-------------------|---------|----------------------|
| **Windows** (x64) | ✅ | Instalador `.msi`, `-setup.exe` y portátil `-portable.zip` |
| **macOS** (Apple Silicon & Intel) | ✅ | Imagen de disco `.dmg` |
| **Linux** (x86_64) | ✅ | `.AppImage`, `.deb` y `.rpm` |

---

## Descarga e instalación

1. Ve a la página de **[Releases de j5-dict](https://github.com/jaalorsa517/j5-dict/releases)**.
2. En la versión más reciente, abre la sección **Assets** y descarga el archivo para tu sistema:
   - **Windows:**
     - **Instalador:** descarga `.msi` o `-setup.exe` y haz doble clic para instalar.
     - **Versión portátil (sin instalación):** descarga `j5-dict_*_x64-portable.zip`, descomprímelo en cualquier carpeta y ejecuta `j5-dict.exe`. No requiere permisos de administrador y guarda tu configuración, diccionario e historial en una carpeta `data/` junto al ejecutable (mientras mantengas el archivo `portable.flag`).
   - **macOS:** descarga el `.dmg` correspondiente a tu Mac (`aarch64` para chips Apple M1/M2/M3/M4, o `x64` para Intel), ábrelo y arrastra **j5-dict** a *Aplicaciones*.
   - **Linux:** descarga `.AppImage` (funciona en la mayoría de distribuciones), `.deb` (Ubuntu/Debian) o `.rpm` (Fedora/openSUSE).

> **Nota para Linux:** si la aplicación no abre al ejecutarla, verifica que tengas instaladas las librerías de `WebKitGTK` en tu sistema. En sesiones **Wayland** (KDE Plasma / GNOME), el texto se copia automáticamente al portapapeles listo para pegar con `Ctrl + V` (y si deseas pegado automático, puedes instalar `wl-clipboard` junto con `ydotool` o `dotool`).

---

## Primera configuración

Al abrir **j5-dict** por primera vez, ve a **Conexión & Ajustes**:

1. Escribe la **URL de tu servidor de IA** y pega tu **API key**:
   - **En la nube:** por ejemplo, `https://api.tu-proveedor.com/v1`
   - **En tu equipo o red local:** por ejemplo, `http://192.168.1.10:8000/v1`
2. Pulsa **Probar conexión** para comprobar que todo responde correctamente.
3. Pulsa **Guardar**.

¡Listo! Ya puedes dictar desde cualquier aplicación.

---

## Cómo usarlo en el día a día

1. **Coloca el cursor** donde quieras escribir (un correo, documento, chat, navegador, etc.).
2. **Activa el dictado** con tu atajo de teclado o desde el icono en la barra de tareas:
   - **Windows / Linux (X11):** `Alt + Shift + D`
   - **macOS:** `Option + Shift + D`
   - **Linux (Wayland):** puedes asignar tu atajo favorito en los ajustes del sistema apuntando a `j5-dict --toggle`
   *(Puedes personalizar el atajo cuando quieras desde **Conexión & Ajustes**).*
3. **Habla con naturalidad** y vuelve a pulsar el atajo para detener. El texto aparecerá automáticamente donde dejaste el cursor.

### Indicador visual en la barra de tareas

- **Icono normal:** listo para escuchar.
- **Punto rojo:** grabando tu voz.
- **Punto índigo:** transcribiendo y preparando tu texto.
- **Punto naranja (`!`):** ocurrió un error (haz clic en el icono para revisar el detalle).

### Dos modos de dictado

Puedes elegir tu modo favorito (o asignar uno distinto para cada aplicación):

- **Directo con Diccionario Personal:** rápido y fiel exactamente a lo que dices, respetando tus palabras personalizadas.
- **Pulido con IA:** limpia muletillas, mejora la puntuación y deja el texto más claro sin alterar tus términos importantes.

---

## Funciones útiles

- **Mis Palabras (Diccionario Personal):** agrega nombres propios, marcas, siglas o términos que la IA suele escribir mal. También puedes enseñarle nuevas palabras en 1 clic desde **Historial & Aprendizaje**.
- **Perfiles por App:** configura automáticamente el estilo de escritura y vocabulario según la aplicación que estés usando (por ejemplo, más formal en tu correo o más técnico en tu editor).
- **Manual integrado:** dentro de la app encontrarás la pestaña **Manual de Uso** con consejos prácticos en cualquier momento.

---

## Soporte

¿Encontraste un error, tienes alguna duda o quieres proponer una mejora?

- **Reportar un problema o sugerir una función:** abre un ticket en [GitHub Issues](https://github.com/jaalorsa517/j5-dict/issues).
- **Descargar nuevas versiones:** revisa la sección de [Releases](https://github.com/jaalorsa517/j5-dict/releases).

Si reportas un error, incluir tu sistema operativo, la versión de **j5-dict** (visible en *Acerca de j5-dict*) y los pasos para reproducirlo nos ayuda a resolverlo mucho más rápido.

---

## Apoya el proyecto

**j5-dict** es un proyecto independiente, gratuito y de código abierto. Si te ahorra tiempo en tu día a día y te gustaría apoyar su desarrollo y mantenimiento, puedes hacer una donación voluntaria:

[![Donate with PayPal](https://img.shields.io/badge/Donate-PayPal-blue.svg?style=for-the-badge&logo=paypal)](https://paypal.me/jaalorsa)

También ayudas muchísimo dejando una estrella ⭐ en el repositorio o compartiendo el proyecto con otras personas. ¡Gracias por tu apoyo!

---

## Licencia

Distribuido bajo licencia [MIT](LICENSE).
