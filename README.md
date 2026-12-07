# ErasePulse v1.0.0

[![Release](https://img.shields.io/github/v/release/Patoma89/erasepulse?style=flat-square&color=FB7185)](https://github.com/Patoma89/erasepulse/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0EA5E9?style=flat-square)]()
[![Zero Telemetry](https://img.shields.io/badge/Telemetry-0%25%20Local--First-10B981?style=flat-square)]()

> **Web oficial & Descargas:** https://patoma89.github.io/erasepulse/  
> **Último Release:** https://github.com/Patoma89/erasepulse/releases/latest  
> **App Center Suite Pulse:** https://patoma89.github.io/

Hecho por **Patoma89** — Desinstalador limpio, forense y seguro para **Windows 10 / 11 (x64)** de la familia **Suite Pulse** (**Tauri v2 + Rust + React 19 + Tailwind CSS v4**).

### Descarga Rápida (`v1.0.0`)

| Opción | Archivo | Descripción |
| :--- | :--- | :--- |
| **Instalador Windows** | [`ErasePulse-v1.0.0-x64-setup.exe`](https://github.com/Patoma89/erasepulse/releases/download/v1.0.0/ErasePulse-v1.0.0-x64-setup.exe) | Instalador NSIS liviano (~2.7 MB) para Windows 10/11 x64. |
| **Portable (.zip)** | [`ErasePulse-v1.0.0-win64-portable.zip`](https://github.com/Patoma89/erasepulse/releases/download/v1.0.0/ErasePulse-v1.0.0-win64-portable.zip) | Binario portable listo para usar (`ErasePulse.exe` + `LEEME.txt`). |
| **Checksums** | [`SHA256SUMS.txt`](https://github.com/Patoma89/erasepulse/releases/download/v1.0.0/SHA256SUMS.txt) | Huellas SHA-256 verificables en PowerShell. |

* **100% local-first · 0% telemetría**
* **Potente pero simple:** desinstalación limpia en 2 pasos sin wizards eternos ni árboles crípticos.

---

## Características Principales

- **Inventario unificado en paralelo:** programas **Win32**, paquetes **MSI**, apps **Microsoft Store (AppX)** y **juegos** (Steam, Epic, GOG, Ubisoft, EA, Riot), con íconos nativos y cálculo progresivo de tamaño real en disco.
- **Pre-flight de procesos:** detecta si la app está abierta y permite cerrarla limpiamente antes de lanzar el desinstalador.
- **Modo Silencioso + Desinstalador oficial:** ejecuta el desinstalador del fabricante (con soporte automático de flags silenciosos cuando aplica).
- **Semáforo de Sobras (🟢 / 🟡 / 🔴):**
  - 🟢 **Seguro (Pre-marcado):** carpeta de instalación remanente, datos exactos en `AppData`/`ProgramData`, accesos directos rotos, claves exactas del Registro, entradas de inicio y tareas/servicios huérfanos.
  - 🟡 **Revisar (Desmarcado por defecto):** carpetas en `Documents` (posibles partidas guardadas/proyectos) o carpetas de fabricante sin otras apps hermanas.
  - 🔴 **Protegido:** rutas/claves bloqueadas o compartidas con otras apps.
- **Motor "Cero Romper Nada":**
  - **Sibling Publisher Guard:** nunca borra carpetas ni claves del fabricante si tenés otra app del mismo editor instalada.
  - **Hardcoded Safety Vault:** bloquea raíces críticas de Windows, `Program Files`, `AppData`, carpetas de usuario, nombres genéricos y tu propia Suite Pulse.
  - **Escudo de Runtimes y Drivers:** Visual C++, .NET, DirectX, WebView2 y drivers críticos ocultos por defecto bajo *"Componentes del sistema"*.
  - **100% Reversible:** por defecto envía archivos a la **Papelera de Reciclaje** y exporta automáticamente un **respaldo `.reg`** en `%APPDATA%\ErasePulse\backups\` antes de borrar claves del Registro (restaurable en 1 clic desde *Historial & Respaldos*).
  - **Bloqueos de archivos (Restart Manager + MoveFileExW):** detecta qué proceso retiene un archivo y permite agendar el borrado limpio al reiniciar Windows.
- **Cazador de Sobras Huérfanas:** audita basura que dejaron programas viejos desinstalados antes de tener ErasePulse (entradas fantasma, accesos rotos, carpetas huérfanas, servicios y tareas muertas).
- **Modo Lote, Drag & Drop y Menú Contextual:** seleccioná varias apps, arrastrá un `.exe`/`.lnk` a la ventana o activá *"Desinstalar con ErasePulse"* en Ajustes.
- **5 Skins Suite Pulse:** `Pulse Ember` (default), `Pulse Cyan`, `Neon Matrix`, `Discord Blurple` y `Stealth OLED`.

---

## Aviso de Windows SmartScreen

ErasePulse es una utilidad gratuita sin certificado comercial EV de Microsoft. Si SmartScreen muestra *"Windows protegió su PC"*:
1. Hacé clic en **Más información**.
2. Hacé clic en **Ejecutar de todas formas**.

---

## Compilar desde Código Fuente

Requisitos en Windows 10/11 x64: **Node.js LTS**, **Rust (MSVC)** y **Visual Studio 2022 Build Tools (C++)**.

```powershell
npm.cmd install
npx.cmd tauri dev
```

Para generar el instalador NSIS, el ZIP portable y `SHA256SUMS.txt` en `release\`:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-release.ps1
```

## Licencia

[MIT](LICENSE) — Hecho por **Patoma89**
