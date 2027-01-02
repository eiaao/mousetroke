---
title: "Configuration, backup and updates"
description: "Find Mousetroke config and logs, export and restore settings, reload changes, update the app or uninstall it."
order: 11
---

# Configuration, backup and updates

## File locations

| File | Windows | Mac |
|---|---|---|
| Configuration | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| Runtime log | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

Logs rotate to `mousetroke.log.old` after exceeding 1 MB. **About → File locations** displays the actual paths. **Open folder** opens the config directory; **Open log** opens the runtime log, and **Export diagnostics** saves the version, OS, a settings summary and the recent log as one file next to the log and copies it to the clipboard, to attach when reporting a problem. Under **Import & export**, **Show in File Explorer** on Windows or **Show in Finder** on Mac reveals the configuration.

## Portable edition (Windows)

If you want the program and its data together (on a USB drive or a synced folder, or without writing to `%APPDATA%`), download [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip) and extract it to a writable folder. Besides `mousetroke.exe`, the archive contains a template, `mousetroke.ini.sample`. On first start, the program copies it to `mousetroke.ini`:

```ini
[mousetroke]
edition=portable
data=data
```

When `mousetroke.ini` sits next to `mousetroke.exe` and contains `edition=portable`, the config, statistics, runtime log, update state and the settings window cache are all stored in the `data` folder next to the exe. `data=` can be changed to a path relative to the exe's folder, or an absolute path (for example `D:\Sync\mousetroke`). **About** shows **Portable** after the version number, and **File locations** shows the actual paths.

- Auto-update replaces only `mousetroke.exe`; `mousetroke.ini` and your data are left alone. Extracting a newer archive over the folder replaces only the template, not your edited `mousetroke.ini`. Make changes in `mousetroke.ini`, not in the template.
- The folder must be writable. In a protected location such as `C:\Program Files`, data cannot be saved and auto-update fails.
- Turning on **Enable gestures automatically at startup** still writes a startup entry to the registry, and the first system notification registers the app name that notifications need. Both are per user and need no administrator rights.
- To switch from the regular edition, first **Quit** Mousetroke from the tray and close settings, then copy the files from `%APPDATA%\mousetroke` into the `data` folder; or start the portable edition and use **Import & export**. Delete both `mousetroke.ini` and `mousetroke.ini.sample` to go back to the regular edition (if you delete only `mousetroke.ini`, it is recreated from the template on the next start). After changing or deleting `mousetroke.ini`, quit Mousetroke, close settings and start it again for the change to take effect.
- For a folder synced between several computers (for example with Syncthing), also add `local=%LOCALAPPDATA%\mousetroke` to `mousetroke.ini`. Statistics, runtime log, update state and the settings window cache then stay local on each computer; only `mousetroke.exe`, `mousetroke.ini` and `config.json` are shared. On a new computer, just start `mousetroke.exe` from the synced folder. `%VARIABLES%` are expanded; if a variable is not set, `local=` is ignored. Still edit settings on only one computer at a time.
- Do not let Mousetroke on two computers use the same data at once (for example the same `data` folder on a synced drive); settings saved later overwrite earlier ones.

## Fullscreen pause configuration

`settings.pause_on_fullscreen` is a boolean, defaulting to `true`. An app scope’s `fullscreen_policy` accepts `"inherit"` (default, follow global), `"allow"` (keep enabled in fullscreen) or `"pause"` (pause in fullscreen). Both settings apply to mouse gestures and screen-edge triggers. Missing fields preserve the previous fullscreen pause behavior.

`disabled_buttons` in an app or group scope lists the mouse buttons that go straight to the app: `"right"`, `"middle"`, `"x1"` and `"x2"`. It is empty by default. Version 0.4.14 and earlier ignore it and drop it when they save the configuration.

`settings.scribble_bomb` is a boolean, defaulting to `true`: when a gesture passes 50 segments and is canceled, a bomb is thrown at the cursor (at most once every 30 seconds, never while a full-screen app is in front).

`settings.stall_cancel_ms` is a time in milliseconds, defaulting to `10000`: once the trail appears, holding still for this long cancels the gesture. In Settings it is **Pause mid-gesture before it cancels** under Preferences. Set it to `0` to turn this off; that is only possible in the config file.

`settings.mac_reverse_wheel` is a boolean, defaulting to `false`, and only takes effect on macOS: it reverses vertical scrolling for regular mouse wheels, and wheel gestures along with it; trackpads and Magic Mouse stay the same. In Settings it is **Reverse mouse wheel direction** under Preferences.

`settings.trail.glow` is a boolean, defaulting to `true`, and has no effect on Mac: `false` removes the glow around the trail and draws just a plain line at the configured width. In Settings it is **Appearance → Trail → Glow**.

`settings.trail.gray_unmatched` is a boolean, defaulting to `false`: with `true`, the trail is gray while it doesn’t match a gesture and returns to its configured color once it does. In Settings it is **Appearance → Trail → Gray until recognized**.

`settings.trail.gradient` makes the trail change color along its path: `"rainbow"` or `"duo"` (two colors); if missing or any other value, the trail is a single color. Two colors goes from `color_normal` to `settings.trail.color_end` (`#RRGGBB`, default `#FF4D8D`) and back, repeating; opacity comes from `color_normal`. In Settings it is **Appearance → Trail → Color**. Versions 0.4.14 and earlier ignore both fields and drop them when saving the configuration.

`settings.label.background` is the background color of the arrows, the gesture name and other messages, as `#RRGGBBAA` (default `#14181CC8`). The last two digits are the opacity: `00` means no background, and below 50% the text gets an outline. In Settings it is **Appearance → Gesture name → Background**. Versions 0.4.18 and earlier ignore this field and drop it when saving the configuration.

`settings.label.outline` is a boolean, default `true`: set it to `false` to never outline the text, however faint the background is. In Settings it is **Appearance → Gesture name → Background → Text outline**. Versions 0.4.18 and earlier ignore this field and drop it when saving the configuration.

## Export, import and restore

Under **Import & export → Mousetroke config file**, click **Export…** and save a JSON backup.

**Import…** is for configs other people share. It opens a preview that lists the file's gestures by app; the ones you check are merged into your current config, and by default nothing you already have is replaced. Gestures that run commands or scripts, or open programs, are imported turned off with “(review)” after the name, so you can check them before turning them on. Gestures with the same drawing as one already turned on in the same place aren't imported by default; checking one replaces the existing gesture. Preferences aren't imported unless you check that option, and even then this computer keeps its sync account and language.

**Restore from backup…** replaces the whole current config, including preferences, with a backup you exported. This computer's sync account is kept. You can undo an import or restore with Ctrl+Z on Windows or ⌘+Z on Mac while settings is open.

Before editing JSON manually, export a backup. For a direct restore, quit the engine and close settings, replace `config.json` with the backup, then reopen Mousetroke. Keeping settings closed avoids its autosave overwriting the restored file.

## Import from StrokesPlus.net

Available on Windows only.

Under **Import & export → Import from StrokesPlus.net**, click **Choose file and preview…** and pick the StrokesPlus.net settings file `StrokesPlus.net.json` to open the import page. Actions are grouped by app; each row shows the drawing, the converted action and how often it was used in StrokesPlus.net. Click a row to see the original steps or script. Actions are sorted into three tabs:

- **Ready**: converts completely. Actions that are enabled and have been used in StrokesPlus.net are selected by default.
- **Review**: converts, but may not behave exactly the same, for example a click now happens at the current pointer position. Actions whose drawing matches an existing gesture or another imported one are listed here too. These are imported turned off with “(review)” after the name; check them, then turn them on.
- **Skipped**: not imported, grouped by reason. This includes changed or self-written JavaScript scripts (only unchanged scripts that ship with StrokesPlus.net convert), actions that mix window or app operations with other steps, standalone hotkeys, text expansions, macros, event actions, screen-region triggers and app rules that match window classes or titles.

**Ready** and **Review** each have **Select all** and **Select none**, which only affect that tab; **Restore suggestions** brings back the selection you started with. **Hide never used** is on by default; turn it off to see and select actions that were never used.

With **Add to gesture library** checked, gesture shapes are added to the gesture library so other apps can reuse them; open it to choose which drawings to add. App rules become apps; a rule listing several program names with `|` becomes a group; the desktop rule that ships with StrokesPlus.net becomes **Desktop**; ignored applications become apps with gestures turned off.

**Merge into current settings** adds to what you have. **Replace current gestures** first clears your gestures, gesture library, groups and app rules, and keeps your preferences. You can undo the import with Ctrl+Z while settings is open.

## Sync with WebDAV

Settings can keep a copy of the configuration on a WebDAV server such as Jianguoyun (坚果云). Under **Import & export → Config sync (WebDAV)**, enable it and fill in the server URL (`https://dav.jianguoyun.com/dav/` by default), your account, an app password and the remote file path (`我的坚果云/mousetroke-config.json` by default; on Jianguoyun the file must be inside a sync folder, written as “folder/file”). Test the connection, then upload the current configuration or download and replace it from the same section. Jianguoyun app passwords are created under Account info → Security; use that password, not your sign-in password. Sync is manual and never runs in the background; uploading overwrites the remote file, and downloading replaces this computer's configuration (Ctrl+Z or ⌘+Z undoes it while settings is open). The credentials are stored in `config.json` in plain text and are left out of the diagnostics report. The uploaded copy leaves out the account, app password and sync settings, so each computer fills in its own; everything else, preferences included, travels with the file.

The server URL can also start with `http://`. Addresses on your local network work right away; for an address on the internet, Mousetroke explains the risks the first time and connects only after you confirm. http is not encrypted, so the account, app password and configuration are sent in plain text; use https when you can.

## Reload and reset

The engine watches the configuration's file timestamp. Windows checks about once per second; Mac checks in the maintenance branch scheduled every two seconds. A change received during a gesture is applied after capture ends. Invalid JSON leaves the previous active configuration in use and records an error in the log.

While the config file is readable, the settings UI has no reset-to-defaults button. To start with built-in defaults, quit Mousetroke and close settings, back up and remove or rename `config.json`, then reopen. A missing file is initialized from shared defaults, with presets resolved for the current platform. A malformed file is kept intact: startup uses defaults in memory and settings won’t save over it. Click **Use defaults and keep the original file** at the top of the settings window to go back to defaults; the damaged file is renamed and kept in the same folder. You can also repair the file yourself.

Existing version-1 configurations remain readable and are not rewritten on startup. Saving a configuration containing presets writes version 2. Before the first version-2 save over a version-1 file, Mousetroke keeps the original bytes in `config.v1.bak.json` beside it; an existing backup is retained. Saving a configuration containing [app groups](per-app.md#app-groups) writes version 3; before the first version-3 save over a version-2 file, Mousetroke likewise creates `config.v2.bak.json`. Versions 0.3.10 and earlier cannot read version 3, so do not downgrade. Saving a configuration containing a side-button **Long press** gesture writes version 4, again with a backup first; versions 0.4.5 and earlier cannot read it. Unknown action types and unknown preset IDs are preserved when saving and skipped during execution.

## Updates

**Preferences → Check for updates automatically** is enabled by default and checks GitHub once a day. Turn it off there to stop automatic checks. Use **About → Check for updates** for a manual check and **What’s new** for release notes. A new-version menu item also opens About. If GitHub can't be reached, checking switches to the mirror `dl.mousetroke.com` automatically. On Windows and Mac, in-app downloads switch too, with the same SHA-256 verification.

On Windows, **Update now** downloads the executable, verifies its SHA-256, replaces the running copy and restarts. **Open download page** is available for manual installation.

On Mac, **Update now** downloads the DMG, checks SHA-256, bundle identity, version and the signing requirement, replaces the app and restarts. The old bundle goes to Trash after shutdown; failed replacement or restart handoff restores it. **Download manually** is available if the installation folder is not writable or the update fails. In-app updates avoid another browser-quarantine prompt and preserve the installation identity used for permissions. A fresh browser download may need **Open Anyway** again.

On Linux, nothing is downloaded or installed automatically. When a new version is out, you get a notification and an item in the tray menu. **Download package** downloads the deb in your browser; double-click it to install, then open Mousetroke again from the application menu. SHA-256 is not checked for you here; compare it with `SHA256SUMS.txt` on the release page if needed.

## Uninstall

Windows: turn off **Enable gestures automatically at startup** in Preferences, **Quit** from the tray, close settings, then delete the executable and `%APPDATA%\mousetroke` if you no longer need settings or logs. For the portable edition, after turning off start at login, just delete the whole folder; if `data=` points to another location, delete that folder separately too.

Mac: **Quit** from the menu bar, close settings and delete `Mousetroke.app`. To remove data too, delete `~/Library/Application Support/mousetroke` and `~/Library/Logs/mousetroke`. Remove Mousetroke from login items in System Settings. Keep an exported backup if you may reinstall.

See [troubleshooting](troubleshooting.md) for configuration errors and missing logs.
