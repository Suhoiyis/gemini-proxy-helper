# macOS & Linux Real-Machine Acceptance Checklist (v2.0.0)

This checklist provides concrete, step-by-step real-machine verification procedures for **Google AI Proxy Helper v2.0.0** (`google-ai-proxy-helper` pure GUI + `google-ai-proxy-helper-cli` pure CLI) on **macOS** and **Linux**.

> **Core invariants to keep in mind across both platforms**
> - Zero network requests, zero telemetry, zero tray/daemon/autostart.
> - Never requires `sudo` / root at runtime.
> - Never writes to target application install directories, `.app` bundles, executables, `.asar` archives, or user shell dotfiles (`~/.zshrc`, `~/.bashrc`, `~/.profile`, etc.).
> - Process-scoped proxy injection only — closing the proxy client afterwards must not break `git`, `curl`, or other system tools.

---

## Part 1: macOS Real-Machine Acceptance Checklist (`arm64`)

### 1.0 Prerequisites & Environment Snapshot

Record before testing:
- [ ] macOS version (`sw_vers`) and architecture (`uname -m` -> expected `arm64`).
- [ ] Clash Verge Rev installed and running with HTTP `mixed-port` active (e.g., `127.0.0.1:7897`) and **TUN mode OFF**.
- [ ] Target applications installed:
  - Gemini desktop: `/Applications/Gemini.app/Contents/MacOS/Gemini` (or `~/Applications/...`)
  - Antigravity: `/Applications/Antigravity.app/Contents/MacOS/Antigravity` (or `~/Applications/...`)
- [ ] Data directory reference: `~/Library/Application Support/GoogleAIProxyHelper/`

### 1.1 Checksum, `.dmg` Install & Gatekeeper (`xattr -cr`)

- [ ] Verify SHA-256 checksums for downloaded release artifacts:
  ```bash
  shasum -a 256 -c Google-AI-Proxy-Helper_2.0.0_*.dmg.sha256
  shasum -a 256 -c google-ai-proxy-helper-cli-macos-arm64.sha256
  ```
- [ ] Mount the `.dmg` and drag `Google AI Proxy Helper.app` into `/Applications/`.
- [ ] Remove Gatekeeper quarantine attributes (required for unsigned/ad-hoc signed release builds):
  ```bash
  xattr -cr "/Applications/Google AI Proxy Helper.app"
  xattr -cr ./google-ai-proxy-helper-cli-macos-arm64
  chmod +x ./google-ai-proxy-helper-cli-macos-arm64
  ```
- [ ] Open `/Applications/Google AI Proxy Helper.app`:
  - Window opens cleanly with crisp Retina rendering, light/dark theme follows macOS appearance, and both **Gemini** and **Antigravity** tabs are visible.
  - No privilege prompt, no unexpected network activity, and no files written outside `~/Library/Application Support/GoogleAIProxyHelper/` (and Gemini `sys_preferences.json` only on explicit Apply/Rollback/Launch).

### 1.2 System Proxy (`scutil --proxy`), Port Detection & TUN State

- [ ] Inspect live macOS system proxy output:
  ```bash
  scutil --proxy
  ```
- [ ] With macOS System Proxy enabled pointing to Clash (`HTTPEnable : 1`, `HTTPProxy : 127.0.0.1`, `HTTPPort : 7897` — or `HTTPS*` fallback):
  - Helper reports **System Proxy** as `Ok` and **Port source** as system proxy.
- [ ] Temporarily disable macOS System Proxy while Clash Verge remains running:
  - Helper reports **System Proxy** as `Fail` (overall `NOT READY`, CLI exit code `1`).
  - Clicking **Auto-detect** falls back to Clash Verge `mixed-port` from `~/Library/Application Support/io.github.clash-verge-rev.clash-verge-rev/{config.yaml,clash-verge.yaml,clash-verge-manual.yaml}`.
- [ ] Re-enable macOS System Proxy, then toggle Clash Verge **TUN mode ON**:
  - Helper reads `verge.yaml` (`enable_tun_mode: true`) or runtime YAML (`tun.enable: true`).
  - Top banner switches to amber **TUN ON**; CLI `--status` prints `TUN ON` and exits with code `1`.
- [ ] Turn **TUN mode OFF** and verify status returns to `Ok` for `CheckTun`.

### 1.3 Inherited Global Proxy Env Warning (Read-Only, Zero Dotfile Modification)

- [ ] Record checksums/timestamps of `~/.zshrc`, `~/.zprofile`, `~/.bashrc`, `~/.profile`.
- [ ] Run CLI with an inherited proxy variable while target is idle:
  ```bash
  HTTP_PROXY=http://127.0.0.1:7897 ./google-ai-proxy-helper-cli-macos-arm64 --status --target antigravity
  echo "EXIT=$?"
  ```
  - **Proxy Env Isolation** (`CheckEnv`) reports `Warn` (non-blocking — advises user to inspect shell config) and does **not** block `READY` (exit `0` when other checks pass).
- [ ] Run `--apply` and `--rollback` and confirm shell dotfiles were **not** modified or created.

### 1.4 Gemini Desktop Verification (Argo Switch, Atomic Backup & `lsof -F`)

- [ ] Switch to **Gemini** target in GUI:
  - Confirm **Native Argo Switch** (`CheckArgo`) row is visible (8 check items total).
- [ ] Click **Apply / Repair** (or run `--apply --target gemini`):
  - Confirm `~/Library/Application Support/Google/Gemini/Config/sys_preferences.json` contains `"EnableProxyResolver": true` while preserving any pre-existing keys.
  - Confirm a timestamped backup exists at `~/Library/Application Support/GoogleAIProxyHelper/backups/sys_preferences.<timestamp>.json`.
- [ ] Click **Start / Restart Gemini** (or run `--launch --target gemini`):
  - Confirm Gemini starts directly via `/Applications/Gemini.app/Contents/MacOS/Gemini` (not `open -a`) and inherits `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` (plus lowercase `http_proxy`, `https_proxy`, `no_proxy`).
  - Confirm `~/Library/Application Support/GoogleAIProxyHelper/launch.gemini.json` is written with valid `pid`, `start_time_unix_ms`, `injected: true`, and `proxy_url`.
- [ ] Exercise Gemini chat traffic with TUN OFF, then inspect network state:
  - Run `./google-ai-proxy-helper-cli-macos-arm64 --status --target gemini`:
    - `CheckTarget`: shows Gemini + `GeminiConnector` process count.
    - `CheckSidecar`: `Ok` with **0 public direct TCP connections** (`ESTABLISHED` / `SYN_SENT`).
    - Cross-check with `lsof`:
      ```bash
      PIDS=$(pgrep -d, -i 'Gemini')
      lsof -nP -a -p "$PIDS" -iTCP -iUDP -F pPnT
      ```
      Verify IPv4-mapped IPv6 entries such as `[::ffff:127.0.0.1]:7897` (if present) are recognized as local proxy connections, not public direct leaks or non-loopback UDP.
    - Overall status: `READY` (or `READY (UDP WARNING)` if non-loopback UDP is present), exit code `0`.
- [ ] Click **Rollback / Off** (`--rollback --target gemini`):
  - Confirm a pre-write backup is created, `EnableProxyResolver` is removed from `sys_preferences.json` (or file deleted if empty), `launch.gemini.json` is removed, and `settings.json` + backups remain intact.

### 1.5 Antigravity Verification (Direct `.app/Contents/MacOS/Antigravity` Launch & `SIGTERM`/`SIGKILL`)

- [ ] Switch to **Antigravity** target in GUI:
  - Confirm `CheckArgo` row is **hidden** (7 check items total) and `sys_preferences.json` is untouched across Apply/Launch/Rollback.
  - Confirm inline Antigravity options appear: **Force HTTP/1.1** (checked by default) and **Disable QUIC** (unchecked by default).
- [ ] Click **Start / Restart Antigravity**:
  - Confirm a prominent **workspace / running Agent interruption warning** confirmation modal appears before killing any running Antigravity process.
- [ ] Confirm restart and verify direct binary execution + injected arguments/env:
  - Verify launch uses `/Applications/Antigravity.app/Contents/MacOS/Antigravity` directly (not `open -a`).
  - Inspect running process args & environment:
    ```bash
    AGY_PID=$(pgrep -n -x Antigravity)
    ps -p "$AGY_PID" -o pid,ppid,command
    ps eww -p "$AGY_PID" | tr ' ' '\n' | grep -Ei '^(HTTP_PROXY|HTTPS_PROXY|ALL_PROXY|NO_PROXY|http_proxy|https_proxy|all_proxy|no_proxy|GODEBUG)='
    ```
  - Confirm command line includes `--proxy-server=http://127.0.0.1:<port>` and `--proxy-bypass-list=localhost;127.0.0.1;::1` (plus `--disable-quic` when enabled).
  - Confirm environment includes upper + lower proxy variables and `GODEBUG=http2client=0` (merged cleanly if parent already had `GODEBUG`).
  - Confirm `launch.antigravity.json` is written separately from `launch.gemini.json`.
- [ ] Exercise Antigravity AI / language server traffic with TUN OFF:
  - Confirm sidecars (`language_server_macos_arm` / `language_server_macos_x64` / `language_server`, `agy-desktop-helper`, `agy-desktop-rtc`) are detected in `CheckTarget`.
  - Confirm `CheckSidecar` reports `Ok` (**0 public direct TCP leaks** via `lsof -F`).
  - If `agy-desktop-rtc` opens non-loopback UDP while TUN is off, confirm `CheckUdp` shows advisory `Warn` (`READY (UDP WARNING)`) and CLI still exits `0`.
- [ ] Detached lifecycle check:
  - Close `Google AI Proxy Helper.app`; confirm Antigravity continues running uninterrupted.
- [ ] `SIGTERM` -> `SIGKILL` restart check:
  - Trigger **Start / Restart Antigravity** again while Antigravity is running; confirm old `Antigravity` and sidecar PIDs terminate cleanly via `SIGTERM` (falling back to `SIGKILL` after 3s if any process ignores `SIGTERM`), new PIDs start cleanly, and `launch.antigravity.json` updates to the new main PID.

### 1.6 CLI Contract & Exit Codes (macOS)

- [ ] Run and verify every exit code:
  ```bash
  CLI=./google-ai-proxy-helper-cli-macos-arm64
  "$CLI" --help; echo "HELP=$?"                                    # expect 0
  "$CLI" --status --port 99999; echo "BAD_PORT=$?"                 # expect 2
  "$CLI" --help --unknown; echo "UNKNOWN=$?"                       # expect 2
  "$CLI" --status --target antigravity --lang zh --out /tmp/agy-status.txt; echo "STATUS=$?"
  cat /tmp/agy-status.txt
  ```
- [ ] Verify `--no-http1` / `--disable-quic` on `--launch` override only that invocation and do **not** overwrite `antigravity_force_http1` / `antigravity_disable_quic` in `settings.json`.

---

## Part 2: Linux Real-Machine Acceptance Checklist (`x86_64`)

### 2.0 Prerequisites & Environment Snapshot

Record before testing:
- [ ] Distribution, kernel (`uname -a`), and desktop environment / WM (`echo "$XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE"`).
- [ ] Clash Verge Rev running with HTTP `mixed-port` active (e.g., `127.0.0.1:7897`) and **TUN mode OFF**.
- [ ] Antigravity installed (note whether `/usr/bin/antigravity` is a shell wrapper script or direct ELF binary via `file "$(which antigravity)"`).
- [ ] Data directory reference: `${XDG_DATA_HOME:-$HOME/.local/share}/google-ai-proxy-helper/`

### 2.1 Checksums, `.AppImage` / `.deb` Install & Zero-WebKitGTK CLI Check (`ldd`)

- [ ] Verify SHA-256 checksums:
  ```bash
  sha256sum -c Google-AI-Proxy-Helper_2.0.0_*.AppImage.sha256
  sha256sum -c Google-AI-Proxy-Helper_2.0.0_*.deb.sha256
  sha256sum -c google-ai-proxy-helper-cli-linux-x86_64.sha256
  ```
- [ ] Verify **zero `webkit2gtk` / `libgtk` linkage** on the pure CLI binary:
  ```bash
  chmod +x ./google-ai-proxy-helper-cli-linux-x86_64
  ldd ./google-ai-proxy-helper-cli-linux-x86_64
  ! ldd ./google-ai-proxy-helper-cli-linux-x86_64 | grep -Eqi '(webkit2gtk|libgtk|libX11|libwayland)'
  echo "ZERO_GUI_DEPS=$?"   # expect 0
  ```
- [ ] Verify CLI runs cleanly in a headless shell without `DISPLAY` or `WAYLAND_DISPLAY`:
  ```bash
  env -u DISPLAY -u WAYLAND_DISPLAY ./google-ai-proxy-helper-cli-linux-x86_64 --help
  echo "HEADLESS_HELP=$?"   # expect 0
  ```
- [ ] Verify GUI launch via `.AppImage` (`chmod +x ... && ./...AppImage`) and/or `.deb` (`sudo apt install ./Google-AI-Proxy-Helper_2.0.0_*.deb` -> `google-ai-proxy-helper`):
  - Window renders cleanly, follows system light/dark theme, no external network calls.

### 2.2 Linux Target Availability (Antigravity Only)

- [ ] GUI top bar shows **Antigravity** only (the `Gemini` tab is hidden) and `CheckArgo` is absent (7 check items).
- [ ] CLI defaults to `antigravity` and rejects `--target gemini` with exit code `2`:
  ```bash
  ./google-ai-proxy-helper-cli-linux-x86_64 --status --target gemini
  echo "GEMINI_REJECT=$?"   # expect 2
  ```

### 2.3 Desktop System Proxy Detection (GNOME / KDE / `UnsupportedDesktop` WM)

Verify all backends applicable to the test machine (and at least one WM / unsupported-desktop scenario):

- [ ] **GNOME (`gsettings` `mode == 'manual'` guard)**:
  1. Set stale host/port while mode is `'none'`:
     ```bash
     gsettings set org.gnome.system.proxy.http host '127.0.0.1'
     gsettings set org.gnome.system.proxy.http port 7897
     gsettings set org.gnome.system.proxy mode 'none'
     ```
     Run `--status` and confirm **System Proxy** is reported as `Disabled` / `Fail` (must **not** read stale host/port when `mode != 'manual'`).
  2. Switch to `'manual'`:
     ```bash
     gsettings set org.gnome.system.proxy mode 'manual'
     ```
     Run `--status` and confirm **System Proxy** reports `Ok` (`127.0.0.1:7897`).
- [ ] **KDE Plasma (`~/.config/kioslaverc`)**:
  - With `ProxyType=1` and `httpProxy=http://127.0.0.1 7897` (or `127.0.0.1:7897`), confirm **System Proxy** reports `Ok`.
  - With `ProxyType=0`, confirm **System Proxy** reports `Disabled`.
- [ ] **Unsupported Desktop / Tiling WM (Hyprland / Sway / i3 / XFCE / minimal shell)**:
  - In a session without GNOME `gsettings` or KDE `kioslaverc` (or with `XDG_CURRENT_DESKTOP=Hyprland` and no GNOME/KDE proxy backend):
  - Confirm **System Proxy** displays `Info` (`UnsupportedDesktop`, noting Antigravity uses process-level flags & env directly) and does **not** block `READY` (CLI exits `0` when all other checks pass).

### 2.4 `/proc` Process Matching (`cmdline` / `exe` over 15-Byte `comm` Truncation)

- [ ] While Antigravity is running, inspect `/proc/<pid>/comm` vs `/proc/<pid>/cmdline` and `/proc/<pid>/exe` for sidecars:
  ```bash
  for p in $(pgrep -f 'language_server|agy-desktop-helper|agy-desktop-rtc'); do
    echo "PID=$p comm=$(cat /proc/$p/comm 2>/dev/null) exe=$(readlink /proc/$p/exe 2>/dev/null)"
  done
  ```
  - Note that kernel `comm` truncates `language_server_linux_x64` to 15 bytes (`language_server`) and `agy-desktop-helper` to 15 bytes (`agy-desktop-hel`).
- [ ] Run `./google-ai-proxy-helper-cli-linux-x86_64 --status`:
  - Confirm `CheckTarget` counts both main `Antigravity` and truncated-`comm` sidecars (`language_server_linux_x64`, `agy-desktop-helper`, `agy-desktop-rtc`).
  - Confirm unreadable root-owned `/proc/<pid>` entries do not abort enumeration or trigger errors.

### 2.5 Shell Wrapper Launch & PID Reconciliation

- [ ] Launch Antigravity through a shell wrapper script (either the system `/usr/bin/antigravity` wrapper or a test wrapper script without `exec` passed via `--app-path`):
  ```bash
  ./google-ai-proxy-helper-cli-linux-x86_64 --launch --port 7897
  ```
- [ ] Inspect `${XDG_DATA_HOME:-$HOME/.local/share}/google-ai-proxy-helper/launch.antigravity.json`:
  - Confirm `pid` matches the **live Antigravity main ELF process** (verified via `ps -p <pid> -o pid,comm,cmd`), **NOT** the short-lived wrapper shell PID.
  - Confirm `injected: true`, `proxy_url: "http://127.0.0.1:7897"`, `force_http1: true`, and `start_time_unix_ms` is populated.
- [ ] Inspect injected environment on the live Antigravity process and sidecar:
  ```bash
  tr '\0' '\n' < /proc/<pid>/environ | grep -Ei '^(HTTP_PROXY|HTTPS_PROXY|ALL_PROXY|NO_PROXY|http_proxy|https_proxy|all_proxy|no_proxy|GODEBUG)='
  ```
  - Confirm upper + lower proxy variables and `GODEBUG=http2client=0` are present.
- [ ] Immediately run `--status`:
  - Confirm `CheckEnv` reports `Ok` (matched against `launch.antigravity.json`) rather than false `Fail`.
- [ ] Close the helper GUI (`google-ai-proxy-helper`); confirm Antigravity remains running (`setsid` detached).

### 2.6 Zero Public Direct TCP Leaks with TUN Off (`/proc/net/{tcp,tcp6,udp,udp6}`)

- [ ] Confirm Clash Verge **TUN mode is OFF** (`CheckTun` = `Ok`, reading `~/.local/share/io.github.clash-verge-rev.clash-verge-rev/verge.yaml` or `~/.config/...`).
- [ ] Perform active operations inside Antigravity (chat request, agent tool run, code completion / language server request).
- [ ] Run `./google-ai-proxy-helper-cli-linux-x86_64 --status`:
  - `CheckPort`: `Ok`
  - `CheckSidecar`: `Ok` (**0 public direct TCP leaks** in `ESTABLISHED` or `SYN_SENT` across IPv4 and IPv6 `/proc/net/{tcp,tcp6}`).
  - Confirm dual-stack IPv4-mapped IPv6 proxy sockets (`::ffff:127.0.0.1:7897` encoded in `/proc/net/tcp6`) are normalized to `127.0.0.1:7897` and **never** misreported as public direct leaks or non-loopback UDP.
  - Overall status: `READY` (or `READY (UDP WARNING)` if non-loopback UDP sockets exist), CLI exit code `0`.
- [ ] Independently cross-check live sockets with `ss`:
  ```bash
  ss -tnp | grep -Ei 'antigravity|language_server|agy-desktop'
  ss -unp | grep -Ei 'antigravity|language_server|agy-desktop'
  ```
  - Confirm all active remote TCP endpoints are `127.0.0.1:<port>` (or `[::ffff:127.0.0.1]:<port>` / loopback) with **0 direct public IP TCP connections**.

### 2.7 Restart (`SIGTERM`/`SIGKILL`), Inherited Env, Rollback & CLI Contract (Linux)

- [ ] In GUI, click **Restart Antigravity**:
  - Confirm the prominent **workspace / running Agent interruption warning** modal appears.
  - Confirm restart cleanly terminates old Antigravity + sidecar PIDs (`SIGTERM` -> wait 3s -> `SIGKILL`) and starts a fresh injected instance.
- [ ] Test inherited global env (`http_proxy=http://127.0.0.1:7897`):
  - Confirm `CheckEnv` shows non-blocking `Warn` when idle or matched to `launch.antigravity.json`, and shell dotfiles (`~/.bashrc`, `~/.zshrc`, `~/.profile`) remain untouched.
- [ ] Run `--rollback`:
  - Confirm `launch.antigravity.json` is deleted while `settings.json` and `helper.log` remain intact.
- [ ] Verify CLI exit codes and flags:
  ```bash
  CLI=./google-ai-proxy-helper-cli-linux-x86_64
  "$CLI" --help; echo "HELP=$?"                       # expect 0
  "$CLI" --status --port 99999; echo "BAD_PORT=$?"    # expect 2
  "$CLI" --help --unknown; echo "UNKNOWN=$?"          # expect 2
  "$CLI" --status --target gemini; echo "GEMINI=$?"   # expect 2
  "$CLI" --status --lang en --out /tmp/linux-status.txt; echo "OUT=$?"
  cat /tmp/linux-status.txt
  ```

---

## Part 3: Acceptance Sign-Off Record

| Platform | OS / Desktop Version | Artifact / Commit | Tester | Date | Result | Notes |
|---|---|---|---|---|---|---|
| macOS (`arm64`) | | | | | Pending | |
| Linux (`x86_64` — GNOME/KDE) | | | | | Pending | |
| Linux (`x86_64` — WM / `UnsupportedDesktop`) | | | | | Pending | |
