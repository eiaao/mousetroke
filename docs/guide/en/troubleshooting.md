---
title: "Troubleshooting"
description: "Fix mouse gestures that do not trigger, macOS permissions, missing shortcuts, IME text input and Lua errors."
order: 12
---

# Troubleshooting

## Gestures do not trigger

First test a simple built-in gesture in a normal, non-fullscreen browser window.

- Check the tray/menu-bar menu. On Windows select **Resume gestures** if offered; on Mac click **Pause gestures** again if it is checked. Check **Preferences → Pause / resume hotkey** if a shortcut paused the engine.
- Check “Preferences → Pause gestures in fullscreen” and the app’s “In fullscreen” setting. Fullscreen pauses mouse gestures and screen-edge triggers by default; choose “Keep enabled” for the app, or leave fullscreen and try again.
- On Windows, some UWP windows belong to `ApplicationFrameHost.exe`, so exceptions for the actual app do not match. The global setting applies unless a rule matches the host.
- Select the app in settings and check that **Use gestures** is on. Also check the individual binding's **On** / **Off** switch, **Also use global gestures**, the trigger button and any extra steps.
- Move promptly after pressing the button and draw a longer stroke. Tune **Hold-still time before treating it as a click** and **Stroke sensitivity** under Preferences.
- If feedback is missing, check the three switches **Trail**, **Direction arrows** and **Gesture name** under **Preferences** → **Feedback while drawing**. A hidden trail does not itself mean recognition is off.

On Windows, input uses `SendInput`. A normally launched instance may be unable to send keys/clicks into an elevated app because of Windows UIPI. Test against a non-elevated app first; if you need to control an administrator window, run Mousetroke at the corresponding elevation. This does not enable sending to the secure desktop. When Mousetroke is not elevated, the first time an administrator window comes to the front it shows a system notification; click “Restart as administrator” to switch. While elevated, actions that open apps, run commands or open URLs still start with normal privileges unless “Run as administrator” is checked on that action.

On Mac, check **Accessibility** for the installed copy. If setup still asks for **Input Monitoring**, grant it too. Permission changes can take a few seconds to be detected. Use **Restart Mousetroke** when offered if input still does not start. Gestures don’t need Screen Recording permission; “Screenshot to text” and “Screenshot to AI model” need it, and macOS asks the first time you use it. When System Settings opens for a permission, a small helper window appears beside it so you can drag the app icon straight into the list if it isn’t already there. Moving or replacing a copy through the browser can require first-open approval again. You can also check Accessibility, Input Monitoring, and Screen & System Audio Recording status and grant them anytime in **Preferences → System permissions**.

## SmartScreen or Gatekeeper blocks first open

Windows: get the official executable from the release page, verify the checksum, then use **More info → Run anyway**. Mac: install in Applications, then use **System Settings → Privacy & Security → Open Anyway**; older macOS also supports **right-click → Open**. See [installation](getting-started.md) for the complete sequence.

## An application does not receive keys

Try the shortcut on the physical keyboard. Keys go to the window under the cursor when the gesture starts, so draw the gesture over the target window. Keys from screen-edge gestures go to the foreground app. Use [correct syntax](key-sequences.md): `^` is Control, while `#` is Command on Mac. Separate dependent steps with a short `{SLEEP 100}` if the app needs time to open a menu or dialog.

Mac key sequences skip media/volume key tokens, Insert, Print Screen, Break and F21–F24. Use **Media & system** for media/volume actions. Unsupported options are marked in the editor; inspect the log too.

Ctrl+Alt+Del is a Windows Secure Attention Sequence and cannot be sent as ordinary synthetic input. Use Ctrl+Shift+Esc for Task Manager, the **Lock screen** action for locking, or `shutdown /l` to sign out. Details are in [send-keys syntax](key-sequences.md#why-ctrlaltdel-cannot-be-sent).

## IME or text output is wrong

Ordinary send-keys characters represent US keyboard positions, not arbitrary Unicode text. Capital letters alone do not add Shift. Lua `ms.keys(text, true)` emits Unicode text but still interprets syntax characters such as `^` and `{`.

For punctuation-heavy text, non-Latin text or apps with unusual IME handling, use the [clipboard paste-and-restore recipe](lua-examples.md#paste-and-restore-clipboard-text). Restoring with these APIs preserves text only, not images or other clipboard formats. Some apps need a longer delay before clipboard restoration.

## Lua errors

Make sure the code defines `function ms_action(...) ... end`. The runtime writes load and execution errors to the [runtime log](config.md#file-locations). Open it through **About → Open log**. Use `ms.log` for values and `ms.show_toast` for a brief on-screen checkpoint. An unsupported Mac function may only log a warning and return `nil`; do not treat a missing value as success.

Mac window discovery/state calls require Accessibility permission; key-state queries return false without it. Check that permission first if results are missing. Cross-app topmost remains unsupported; the Lua brightness functions support the built-in screen only. On both platforms, `ms.get_brightness` / `ms.set_brightness` return nil on failure.

The Lua allocation limit is 8 MiB. There is no script execution timeout; avoid infinite loops and see [Lua basics](lua-basics.md#runtime-and-limits) for blocking behavior.

## Remote desktop and games

Remote desktop, virtual machines and 3D/game applications may need the same mouse buttons for dragging or may handle synthetic input differently. Add a [per-app exclusion](per-app.md) or pause while using them. Windowed games may need an explicit exclusion because fullscreen detection does not apply. Test shortcuts in an ordinary local app to separate a key-sequence problem from application input handling.

## Report a bug

In **About → Feedback**, click **Report on GitHub**. The app generates diagnostics (version, OS, displays, a settings summary and the recent log), saves them to the log folder, copies them to the clipboard and opens a prefilled [GitHub Issues](https://github.com/eiaao/mousetroke/issues) form; paste them into the “Log excerpt” field. Without a GitHub account, click **Send email** and attach the diagnostics file. Also describe the affected application, gesture and action, expected result and steps to reproduce, and attach a minimal exported configuration if useful. Diagnostics replace the user name in paths, but still contain program names and the recent log; review them for private text, window titles, paths and command arguments before sharing.
