# j5-dict

Dictado por voz potenciado por IA. Hablas, la IA escribe. Tú eliges qué IA usar.

---

## Qué es

j5-dict es una aplicación de escritorio que convierte tu voz en texto usando inteligencia artificial. Tú solo necesitas:

- **Un endpoint** de cualquier proveedor de IA (local o en la nube)
- **Una API key**

Eso es todo. Sin telemetría, sin servidores intermedios.

---

## Plataformas

| Sistema | Soporte |
|---------|---------|
| Windows | ✅ |
| Linux | ✅ |
| macOS | ✅ |

---

## Instalación

Descarga el binario para tu plataforma desde las [releases](releases) y ejecútalo.

> **Linux:** si la app no arranca, es probable que te falten algunas librerías del sistema. Consulta tu gestor de paquetes para instalar las dependencias de WebKitGTK.

---

## Primera configuración

Al abrir la app por primera vez:

1. Escribe la **URL de tu endpoint** de IA y pega tu **API key**.
   - Local: `http://192.168.1.10:8000/v1`
   - Nube: `https://api.tu-proveedor.com/v1`
2. Pulsa **Probar conexión** para verificar.
3. Pulsa **Guardar**.

Tu API key se almacena de forma segura en tu sistema operativo.

---

## Uso

| Atajo | Acción |
|-------|--------|
| `Alt + Espacio` | Dictado rápido — transcribe tu voz tal cual |
| `Alt + Shift + Espacio` | Dictado pulido — la IA corrige y mejora el texto |

El texto resultante se pega directamente donde estés escribiendo (editor, navegador, terminal, etc.).

---

## Vocabulario personalizado

Puedes añadir términos técnicos, nombres propios o jerga que la IA no reconoce bien. El glosario se guarda localmente y mejora la transcripción con el tiempo.

---

## Licencia

[MIT](LICENSE)
