# `j5-dict` — Dictado con IA en Red Local (Rust + Vanilla TS)

Aplicación de dictado por voz de baja latencia construida 100% desde cero con **Rust + Tauri v2 + Vanilla TypeScript** bajo **Arquitectura Hexagonal clásica de 4 capas**, conectada directamente en red local (LAN) a tu servidor **`oMLX` (`:8000/v1`)** sin telemetría, sin auto-updaters y sin tráfico fuera de tu red.

---

## Arquitectura Hexagonal (`src-tauri/src/`)

- **`domain/`**: Reglas puras sin dependencias externas (`#![forbid(unsafe_code)]`): entidades, constructor determinista de glosario STT (`< 180 tokens`) + System Prompt estático para **~97% KV Prefix Cache** en `oMLX`, y corrector fonético bilingüe de n-gramas (`phonetic.rs`).
- **`application/`**: Contratos de puertos (`ports.rs`), máquina de estados y casos de uso (`DictationUseCase`, `VocabularyUseCase`, `SettingsUseCase`).
- **`infrastructure/`**:
  - `omlx_client.rs`: Cliente HTTP directo a `oMLX` (`/v1/audio/transcriptions` + `/v1/chat/completions`).
  - `audio_cpal.rs` + `vad_earshot.rs`: Captura de micrófono a 16 kHz mono y recorte de silencios 100% en Rust puro (`earshot`).
  - `sqlite_repo.rs`: Base de datos local del cliente (`j5-dict.db`) con semillas de jerga técnica y perfiles por proceso.
  - `keyring_store.rs`: Almacenamiento cifrado de `OMLX_API_KEY` en **Windows Credential Manager (DPAPI)** / **GNOME Keyring o KWallet (Secret Service en Linux)** / **macOS Keychain**.
  - `platform/windows.rs`: Hook `WH_KEYBOARD_LL` (`RightAlt` Push-to-Talk), detección de `.exe` activo y elevación Administrador (`UIPI`), inyección directa Unicode `SendInput` (`<= 40` chars) + portapapeles transaccional oculto del historial `Win+V`, y Pill Overlay `WS_EX_NOACTIVATE`.
  - `platform/linux.rs`: Soporte nativo para **Linux Manjaro** (X11 y Wayland en KDE Plasma / GNOME / XFCE / Hyprland), detección de proceso activo (`/proc/<pid>/exe`, `xprop`, `kdotool`, `hyprctl`), pegado inteligente (`Ctrl+Shift+V` automático en terminales como `konsole`/`kitty`/`alacritty` y `Ctrl+V` en apps GUI) usando `wl-clipboard`/`arboard` + `xdotool`/`dotool`/`ydotool`/`wtype`.
- **`presentation/` + `ui/`**: Comandos Tauri, bandeja del sistema, control IPC por Unix Socket (`--toggle-fast`, `--toggle-ai`) y frontend en **100% Vanilla TypeScript + CSS** (cero React).

---

## Compilación de Ejecutables desde esta Mac (Cero Rust en los Clientes)

Ni tu PC Windows ni tu Linux Manjaro necesitan tener Rust instalado. Todo se compila desde esta Mac:

### 1. Generar ejecutable para Windows x64 (`releases/windows-x64/j5-dict.exe`)
```bash
npm run build:win
```

### 2. Generar binario para Linux Manjaro x86_64 (`releases/linux-x64/j5-dict`)
*(Requiere Colima / Docker encendido en esta Mac)*
```bash
npm run build:linux
```

---

## Uso e Instalación en Linux Manjaro (`x86_64`)

### 1. Librerías del sistema en Manjaro
Verifica que tengas instaladas las librerías runtime de WebKitGTK 4.1, bandeja y herramientas de portapapeles/pegado:

```bash
# Librerías base de Tauri v2 + bandeja del sistema en Manjaro
sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator alsa-lib

# Si usas sesión X11 (XFCE, i3, Plasma X11):
sudo pacman -S --needed xdotool xorg-xprop

# Si usas sesión Wayland (KDE Plasma 6 Wayland o GNOME Wayland):
sudo pacman -S --needed wl-clipboard xorg-xprop
# Opcional recomendado en Wayland para auto-pegar sin pulsar Ctrl+V manual:
# instala `ydotool` (sudo pacman -S ydotool && systemctl --user enable --now ydotool) o `dotool` (AUR)
```

### 2. Ejecutar `j5-dict` en Manjaro
Copia `releases/linux-x64/j5-dict` a tu Manjaro (por ejemplo en `~/.local/bin/j5-dict`):

```bash
chmod +x ~/.local/bin/j5-dict
~/.local/bin/j5-dict
```

### 3. Atajos Globales en Manjaro (X11 vs Wayland)
- **En X11:** Los atajos configurados dentro de `j5-dict` (`Alt+Space` y `Alt+Shift+Space`) funcionan directamente de forma global.
- **En Wayland (KDE Plasma / GNOME):** Por diseño de seguridad de Wayland, el compositor gestiona los atajos globales. Si notas que Wayland bloquea `Alt+Space` en segundo plano, abre *Preferencias del Sistema → Atajos de Teclado* en Manjaro y asigna tus combinaciones a estos comandos instantáneos (se comunican por socket Unix en `< 1 ms` con el daemon abierto):
  - Dictado Rápido: `~/.local/bin/j5-dict --toggle-fast`
  - Dictado Pulido IA: `~/.local/bin/j5-dict --toggle-ai`
  - Abrir Ajustes: `~/.local/bin/j5-dict --settings`

---

## Primera Configuración (Windows o Linux Manjaro)

1. En **Conexión LAN & Atajos**:
   - **URL Base:** `http://Mac-mini-de-Jaime.local:8000/v1` (o la IP LAN de tu Mac mini, ej. `http://192.168.1.x:8000/v1` si mDNS/`avahi` no está activo en Manjaro).
   - **API Key:** pega tu `OMLX_API_KEY` (quedará cifrada en *KWallet / GNOME Keyring* en Manjaro o *Credential Manager* en Windows).
2. Pulsa **Probar conexión con oMLX** y **Guardar Configuración**.
