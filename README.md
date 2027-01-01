# 9router-indicator

[🇪🇸 Español](#español) · [🇬🇧 English](#english)

<p align="center">
  <img src="assets/preview-flyout.svg" alt="9router-indicator flyout preview" width="360" />
</p>

<p align="center">
  <img src="assets/preview-tray-states.svg" alt="Tray icon states" width="520" />
</p>

---

## Español

**¿Qué es 9router?**
[9router](https://github.com/decolua/9router) es un router local de modelos de IA que centraliza múltiples proveedores y cuentas (Anthropic, OpenAI Codex, Gemini CLI, etc.) en un solo endpoint con un panel web (`/dashboard/usage` y `/dashboard/quota`).

**¿Cómo funciona `9router-indicator`?**
Es un indicador nativo de **Windows** que vive exclusivamente en la **bandeja del sistema** (sin botón en la barra de tareas). Consulta periódicamente tu instancia de 9router en segundo plano y te muestra:

- **Icono dinámico en la bandeja:** cambia de color según la cuota disponible (**verde** `>5%`, **rojo** `≤5%` agotada, **azul** login requerido, **gris** sin conexión).
- **Flyout compacto (`400×540`):** un clic abre la ventana flotante sobre la barra de tareas (se oculta al hacer clic fuera o con `Esc`).
  - **KPIs:** `Requests`, `Tokens`, `Est. Cost` y `Active Now`.
  - **Recent Requests:** últimos modelos usados, tokens `↑/↓` y tiempo relativo.
  - **Quotas:** barras de progreso por cuenta con `%` restante, plan y cuenta regresiva de reset.
- **Ajustes (`⚙`):** URL del endpoint, intervalo de consulta, período y autenticación por cookie (`auth_token`).

> Solo nativo de **Windows** (`eframe`/`egui` + `tray-icon`). Las capturas superiores usan datos simulados de ejemplo.

### Compilar y configurar

```powershell
cargo build --release
# Binario: target\release\9router-indicator.exe
```

Configuración: `%APPDATA%\9router-indicator\config.json`

---

## English

**What is 9router?**
[9router](https://github.com/decolua/9router) is a local AI model router that unifies multiple providers and accounts (Anthropic, OpenAI Codex, Gemini CLI, etc.) behind a single endpoint with a web dashboard (`/dashboard/usage` and `/dashboard/quota`).

**How does `9router-indicator` work?**
It is a native **Windows** **system-tray-only** indicator (no taskbar button). It polls your 9router instance in the background and gives you instant visibility:

- **Dynamic tray icon:** tinted by quota availability (**green** `>5%` free, **red** `≤5%` depleted, **blue** auth required, **gray** offline / no data).
- **Compact flyout (`400×540`):** single left-click toggles the borderless popup above the taskbar (auto-hides on outside click or `Esc`).
  - **KPIs:** `Requests`, `Tokens`, `Est. Cost`, and `Active Now`.
  - **Recent Requests:** latest models, `↑/↓` tokens, and relative timestamps.
  - **Quotas:** per-account progress bars with remaining `%`, plan badge, and reset countdown.
- **Settings (`⚙`):** endpoint URL, poll interval, usage period, and cookie-based login (`auth_token`).

> **Windows native only** (`eframe`/`egui` + `tray-icon`). Screenshots above use realistic mocked data.

### Build & config

```powershell
cargo build --release
# Binary: target\release\9router-indicator.exe
```

Config file: `%APPDATA%\9router-indicator\config.json`
