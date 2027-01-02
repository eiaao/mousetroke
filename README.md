# Mousetroke

[![CI](https://github.com/eiaao/mousetroke/actions/workflows/ci.yml/badge.svg)](https://github.com/eiaao/mousetroke/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/eiaao/mousetroke?include_prereleases)](https://github.com/eiaao/mousetroke/releases/latest) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE) ![Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0098d9) [![Mousetroke on OSSDrop](https://ossdrop.com/badge/mousetroke)](https://ossdrop.com/tool/mousetroke)

**Free, open-source mouse gestures for Windows and macOS (beta), with a Linux trial (Kubuntu 26.04 only).** Hold the right button and draw — `←` goes
back, `↓→` closes the tab, `↙` minimizes the window. Push the cursor into a screen corner for
the Start menu (Spotlight on Mac), or scroll along the top edge to change the volume. A plain right-click still
opens the context menu. It uses about 19 MB of memory and almost no CPU when idle.

**[Website](https://mousetroke.com/) · [Download](https://github.com/eiaao/mousetroke/releases/latest) · [简体中文](README.zh-CN.md)**

Documentation / 文档: [User guide](docs/guide/en/index.md) · [使用指南](docs/guide/zh-CN/index.md) · [繁體中文指南](docs/guide/zh-TW/index.md)

![Mousetroke demo: draw ← to go back and ↓→ to close a tab, scroll along the top edge for volume, then an app group and the appearance settings (Chinese UI)](docs/images/mousetroke-demo.gif)

![Mousetroke settings: the Browsers app group with its own gestures](docs/images/settings-en.png)

- Lightweight: about 19 MB of memory, and usually just a few MB in Task Manager; the gesture engine is written in Rust
  with no browser engine, and the settings window only runs while it is open
- About 50 built-in gestures (fewer on Mac and Linux), all editable; record your own by drawing it once
- App groups: browsers, code editors, office and chat apps can each share one set of gestures,
  matched in the order app → group → all apps
- Per-app rules, or turn gestures off entirely in remote-desktop / 3D / design apps
- Screen corners and edges (Windows, Mac): Start menu or Spotlight, show desktop, volume, brightness (DDC/CI for
  external monitors on Windows)
- Eight action types: send keys, window actions, open an app, open a URL, run a command,
  media & system keys, popup menu, Lua script
- Popup menus support custom icons, separators and submenus. On Windows and Linux you can also
  change the menu style and size. Mac uses the system menu.
  When you open Settings, Mousetroke requests missing or outdated website icons in the background.
  Only the domain from each menu URL is used to request `/favicon.ico`. The site can see your IP
  address and the time of the request. Opening a menu uses cached icons only.
- Screenshots (Windows, macOS 14 or later, Linux): select a region or window, annotate, pick colors, copy or save. Pinning is available on Windows and macOS.
- Screenshot to text (Windows, macOS 14+, Linux): circle text to copy, translate or search it, using the
  built-in OCR (Tesseract on Linux), an AI model or, on Windows, the OCR in your installed WeChat
- Circle to ask AI (Windows, macOS 14+, Linux): circle anything on screen and have an AI model explain, summarize,
  translate, extract a table or solve it. Use your own provider and API key, or a local model such as
  Ollama; screenshots go straight to the service you set up, never through our servers
- A gesture library to reuse one gesture in several apps; copy or move gestures between apps
- Config sync over WebDAV: keep a copy of the configuration on Jianguoyun or another WebDAV server and
  download it on another computer; the uploaded copy leaves out the account and app password
- Show or hide the trail, the direction arrows and the gesture name separately, with a live preview
- [Experimental features](docs/guide/en/labs.md) are off by default: keystroke overlays and a desktop pet with
  interchangeable gear (Windows, Mac), and a floating button for touchscreens (Windows)
- Pauses automatically for fullscreen games, video and presentations, with global and per-app controls; `Win+Esc` pauses any time
  (`Control+Option+Command+P` on Mac, tray menu on Linux)
- A single exe (≈24 MB) or a portable zip; 11 interface languages

## Install

1. Download `mousetroke.exe` from the [latest release](https://github.com/eiaao/mousetroke/releases/latest) and check its
   SHA-256 against `SHA256SUMS.txt` on the same page. If GitHub is slow or blocked where you are, use the
   mirror: [mousetroke.exe](https://dl.mousetroke.com/latest/mousetroke.exe) ·
   [portable zip](https://dl.mousetroke.com/latest/mousetroke-portable.zip) ·
   [SHA256SUMS.txt](https://dl.mousetroke.com/latest/SHA256SUMS.txt). In-app updates switch to the mirror
   automatically when GitHub can't be reached.
2. Double-click it. An icon appears in the notification area: left-click for settings,
   right-click to pause or quit. A short guide runs the first time.

Requirements: Windows 10 1809+ or Windows 11, 64-bit. The settings window uses Microsoft Edge
WebView2 (built into Windows 11). The exe is not code-signed yet, so SmartScreen may warn on
first run — choose **More info → Run anyway**.

Portable: download `mousetroke-portable.zip` instead and unzip it to a writable folder. Settings,
stats and logs are kept in a `data` folder next to `mousetroke.exe` instead of `%APPDATA%`, and
updates keep working. See [Portable edition](docs/guide/en/config.md#portable-edition-windows).

Uninstall: turn off *Start with Windows* in preferences, quit from the tray menu, then delete
`mousetroke.exe` and `%APPDATA%\mousetroke` (portable: the whole folder).

## Build from source

Needs Rust (stable, MSVC toolchain), Node.js 22.22+ and Python 3, on Windows.

```bat
scripts\build.cmd            :: UI + release exe → dist\mousetroke.exe
cargo test --workspace       :: engine, importer, i18n and settings tests
```

| Path | What it is |
|---|---|
| `crates/mousetroke-core` | Platform-independent logic: config schema, recognizer, matcher, key-sequence syntax, built-in defaults, legacy-format importer |
| `crates/mousetroke-engine` | Gesture state machine shared by all platforms |
| `crates/mousetroke-lua` | Lua runtime shared by Windows, Mac and Linux |
| `crates/mousetroke-fx` | Drawing for the fun effects |
| `crates/mousetroke-labs` | Experimental features: keystroke overlay, desktop pet, floating button |
| `crates/mousetroke-win` | Windows layer: low-level hooks, trail overlay, input injection, tray |
| `crates/mousetroke-mac` | macOS layer: event taps, trail overlay, input injection, menu bar |
| `crates/mousetroke-linux` | Linux layer (KDE Plasma, Wayland): mouse input guard, KWin bridge, trail overlay, tray |
| `crates/mousetroke-settings` | Settings window (Tauri 2 + React); runs as a separate process only while open |
| `crates/mousetroke` | The main program’s entry point and CLI |
| `i18n/` | Shared UI strings for every language (see `i18n/README.md`) |

The [website](https://mousetroke.com/) is maintained and deployed from a separate repository.
Its changelog reads `CHANGELOG.md` from this repository's `main` branch on raw.githubusercontent.com.

## macOS beta

[Download Mac beta](https://github.com/eiaao/mousetroke/releases/latest/download/Mousetroke.dmg):
macOS 11+, Apple silicon and Intel in one universal app. Compare its SHA-256 with the
same release's `SHA256SUMS.txt` (which also lists the Windows exe). Mirror:
[Mousetroke.dmg](https://dl.mousetroke.com/latest/Mousetroke.dmg).

1. Open the DMG, drag **Mousetroke** into **Applications**, then open it. If opened from the
   DMG, choose **Move to Applications** to install and reopen it there (or in `~/Applications`
   if the shared folder is not writable). Quit an older copy before replacing it.
2. The beta is self-signed and **not notarized**. If macOS blocks it, use **System Settings →
   Privacy & Security → Open Anyway**; on older macOS, **right-click → Open**. A newly
   browser-downloaded copy may need this step again. In-app updates avoid the repeated prompt.
3. Follow setup and click **Grant…** to allow **Accessibility**. This lets Mousetroke see
   mouse gestures, control windows and send keyboard shortcuts. Setup shows **Ready** once
   the engine’s event taps are active, then a short guide.
   Try holding the right button and drawing `←` in a window. You can skip and grant later
   from the menu bar. Gestures don’t need **Screen Recording**. “Screenshot and annotate”, “Screenshot to text” and
   “Screenshot to AI model” need it, and macOS asks the first time you use it. When System Settings opens for a
   permission, a small helper window appears beside it so you can drag the app icon straight
   into the list if macOS didn’t add it automatically. You can also view Accessibility, Input
   Monitoring and Screen & System Audio Recording status and launch the grant flow anytime in
   **Preferences → System permissions**.

The engine checks permissions with a fresh, silent probe every two seconds, including while
gestures work, so revoking access is detected too. If Accessibility is enabled but listening
or event taps still fail after a few seconds, setup and the menu bar offer **Input Monitoring**
as a fallback for older macOS versions. Enable it only when asked. Setup can restart the engine
once automatically and offers **Restart Mousetroke** if needed, keeping settings open.

About supports manual update checks, release notes and **Update now**: the app downloads the
DMG, verifies SHA-256, bundle identity, version and signing identity (the current certificate,
or this project's Developer ID), then replaces the running bundle and restarts. The old app goes
to Trash after the engine and settings exit. Failed replacement or restart handoff restores the old bundle.
In-app downloads have no browser quarantine, so updates avoid a second Gatekeeper prompt.
Updates signed with the same certificate and installed at the same path keep your permissions.
**Download manually** remains available if the folder is not writable or updating fails;
browser downloads may require Open Anyway again. Preferences controls daily checking,
and a new-version menu item opens About. See the [Mac update acceptance recipe](crates/mousetroke-mac/README.md#in-app-update-acceptance-on-the-mac-mini).

**Planned certificate change.** Releases are still self-signed; a later one will switch to an
Apple Developer ID certificate. macOS ties permissions to the certificate, so after that one
update you need to grant Accessibility once more, even though System Settings still shows it as
on. Click **Grant…** in Mousetroke and turn the switch on. The new version tries to clear the
outdated entry for you; if access is still missing, select Mousetroke in **System Settings →
Privacy & Security → Accessibility**, remove it with **–**, then click **Grant…** again. Updates
after that keep the permission. Mac versions with in-app updates up to now (0.2.1 to 0.4.16) do
not recognize the new certificate: updating straight to that release reports that the signing
certificate could not be verified and leaves the installed app unchanged. Use **Download
manually** and install it once; later in-app updates work normally.

Uninstall: quit from the menu bar, delete `Mousetroke.app`,
`~/Library/Application Support/mousetroke` and `~/Library/Logs/mousetroke`, then remove
Mousetroke from login items in System Settings.

See the [macOS guide](crates/mousetroke-mac/README.md) for build/sign/DMG commands,
release secrets, supported actions and the real-Mac acceptance checklist.

## Linux trial

Kubuntu 26.04 only (Plasma 6.6 or later, Wayland, 64-bit). This is a trial with fewer features than
the Windows version.

**Installing means accepting a mouse permission**: any program run by users logged in at this computer,
not just Mousetroke, can then read the mouse and simulate mouse and keyboard input. Reading the
keyboard is not included, and uninstalling revokes the permission. Don't install if you can't accept this.

Download `mousetroke_amd64.deb` from the [latest release](https://github.com/eiaao/mousetroke/releases/latest)
([mirror](https://dl.mousetroke.com/latest/mousetroke_amd64.deb)) and run this in the download folder:

```bash
sudo apt install ./mousetroke_amd64.deb
```

You can also double-click the file and click **Install** in Discover. Mousetroke checks for new versions daily (you can turn this off) and tells you when there is one, but never downloads or installs it by itself. To update, run the same command with the new file. To uninstall, run `sudo apt remove mousetroke`; your
settings are kept. If you installed with the script before, uninstall that copy first: see the
[Linux guide](crates/mousetroke-linux/README.md) (in Chinese), which also lists features and known limits.

## Security

Shell and Lua actions run with your user rights — only import configurations you trust.
See [SECURITY.md](SECURITY.md) for what the program does and how to report a vulnerability.

## Contributing

Issues, translations and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
