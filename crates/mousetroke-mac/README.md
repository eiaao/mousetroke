# Mousetroke macOS M5a

Universal Apple silicon and Intel, macOS 11+. Install Xcode Command Line Tools and Rust. From the repository root:

```bash
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR="$PWD/target" MACOSX_DEPLOYMENT_TARGET=11.0
npm --prefix crates/mousetroke-settings/ui ci
npm --prefix crates/mousetroke-settings/ui run build
cargo check -p mousetroke-settings -p mousetroke-mac -p mousetroke --locked
cargo clippy -p mousetroke-mac --all-targets -- -D warnings
cargo test -p mousetroke-core -p mousetroke-engine -p mousetroke-lua -p mousetroke-mac --locked
bash scripts/mac/make-dev-cert.sh
bash scripts/mac/bundle.sh
open target/mac/Mousetroke.app
```

The certificate script creates a **Mousetroke Dev** signing identity in a dedicated keychain. Follow its trust instructions and keep the identity and app path stable across rebuilds. Set `MOUSETROKE_SIGN_ID` for another identity. Without a matching identity, bundling warns and uses ad-hoc signing; rebuilding can then require Accessibility permission again. This development bundle is not notarized.

**Gestures don’t need Screen Recording**: titles are obtained through Accessibility, never `kCGWindowName`. Screenshots (`capture.snip` and `capture.pin`), text recognition (`capture.ocr`) and AI requests (`capture.llm`) need it. First launch, or a launch with missing permissions, opens `mousetroke settings <config> --setup`. Setup asks for **Accessibility**; **Input Monitoring** appears only as a fallback if listening still fails. Only clicking **Grant…** requests a permission and opens its System Settings pane. The menu provides the same fallback. **Preferences → System permissions** also lists Accessibility, Input Monitoring and Screen & System Audio Recording live status with one-click grant buttons (reachable directly via `mousetroke settings <config> --permissions`). Whenever System Settings opens for Accessibility, Input Monitoring or Screen Recording, a shared floating helper window (`permission_helper.rs`) tracks System Settings without covering its list or switches, provides a draggable `.app` icon (so the app can be dropped straight into the list if macOS didn’t add it automatically), shows the running bundle’s display name, and closes automatically once access is granted or System Settings closes. Screen Recording requests spawn a short-lived same-bundle child process (`--request-screen-recording`) on the main thread and wait/reap on a worker thread so the input-tap run loop is not blocked. The settings process uses the same signed executable and bundle identity as the engine. Setup polls every second and displays Ready once the engine reports its event taps active; the engine checks every two seconds and retries the tap without restarting. If the tap is still inactive eight seconds after granting, setup offers to restart the engine while keeping settings open. No `permission-prompted` file is used. SSH tests require an active graphical login for the same user. Use the signed bundle for repeatable permission tests.

The menu icon dims while paused or awaiting permission. Toggle pause from the menu or with **⌃⌥⌘P**. Ordinary right clicks are replayed. Right-button drags recognize shared-engine gestures and send configured keys to the window where the gesture started; screen-edge gestures send them to the frontmost application. Window targeting and fullscreen pause use a roughly 250 ms snapshot. Target activation is supported. Settings run in a separate process; manual and daily update checks are supported; Update now verifies and installs the DMG in place, with manual browser download as a fallback.

## Overlay

Each `NSScreen` has a borderless, non-opaque, transparent `NSWindow` that ignores mouse events and cannot become key or main. The public `NSScreenSaverWindowLevel` (1000) is above the menu bar (24). `canJoinAllSpaces | fullScreenAuxiliary | stationary | ignoresCycle` accompanies full-screen applications without changing focus. Windows are ordered out while idle, then closed and released when the canvas is replaced or the app exits. System-protected surfaces and the login screen are outside the intended scope.

A layer-hosting content view owns one `CAShapeLayer` and a rounded translucent pill containing a `CATextLayer`. Trail color/width follow config, using Windows-compatible `#RRGGBBAA`, round caps/joins, 0.55 smoothing and quadratic midpoint curves. The tap appends at most 8192 segments per session; the existing 10 ms common-mode timer coalesces path submissions. No per-move CPU bitmap redraw occurs. All layer properties change under `CATransaction.setDisableActions(true)`.

Engine coordinates are Quartz global **points**, top-left origin. AppKit frames use the height of `NSScreen.screens[0]`, even when another screen is main: `cgY = primaryHeight - appkitY - height`. Layer coordinates are `(cgX - screenX, screenHeight - (cgY - screenY))`. Retina changes `contentsScale`, never point coordinates. `virtual_rect` is the union of screen frames. Labels use the containing screen's visible-frame horizontal center and 80% height from the top.

Trail and label fade together through an explicit 200 ms opacity animation; the timer then clears and orders out the window. A new session immediately removes old animation and path. No delayed completion can clear a newer session. A later toast also clears the fading trail. `NSApplicationDidChangeScreenParametersNotification` schedules `Engine::on_display_change()` on the main timer, including backing-scale changes; two-second screen snapshots remain a fallback.

## Send keys

`Host::execute` only queues. The next main-run-loop timer calls `mousetroke_core::keyseq::parse(&keys, false)`, converts VK through `vk_to_kvk`, and posts `CGEventCreateKeyboardEvent` events at the HID tap. Every event carries `INJECT_TAG`, so our session tap ignores its echo.

| Syntax | macOS modifier | kVK | CG flag |
| --- | --- | --- | --- |
| `^` Ctrl | Control ⌃ | `0x3b` | `MaskControl` |
| `+` Shift | Shift ⇧ | `0x38` | `MaskShift` |
| `%` Alt | Option ⌥ | `0x3a` | `MaskAlternate` |
| `#` Win | Command ⌘ | `0x37` | `MaskCommand` |

Chords release modifiers in reverse order, with matching flags. A whole chord is allocated before posting. Repeats are lazy, `{SLEEP ms}` uses a deadline, and each timer tick runs at most 32 executor steps. Parser `Text` items use `CGEventKeyboardSetUnicodeString`, one complete Unicode scalar (including surrogate pairs) per event pair. The existing `parse(..., false)` grammar produces US-layout presses for literal characters and rejects non-ASCII literals; the shared grammar is unchanged. Mouse items click at the current pointer position with an explicit click count, so repeated clicks register as double-clicks; 120 wheel units are 3 lines. Unmapped keys are skipped with one content-free log per sequence. Non-`down_up` modes are skipped. The captured window is activated first, yielding at least 30 ms before sending keys; screen-edge gestures skip this and send to the frontmost application. Key sequences are serialized with the other action requests.

## Targeting, fullscreen pause and actions

A worker calls `CGWindowListCopyWindowInfo(OnScreenOnly)` in front-to-back order. The main timer resolves each owner PID through `NSRunningApplication` and caches targets by `(pid, CGWindowID)` for about 250 ms. A mouse-down performs only a layer-0 bounds hit-test in Quartz global points; the first covering window wins. Without a **Desktop** scope in the configuration, anywhere else falls back to the frontmost application and its first layer-0 window. With one, `helpers::spot` skips only the pass-through windows it knows (own trail, full-screen Dock and WindowManager layers, Window Server backdrop and cursor): Finder's desktop window is the desktop, the menu bar still belongs to the frontmost application, and anything else is passed through untouched. So desktop gestures stay off while another app keeps a transparent window over the screen, or while Finder has no desktop window. Keys for the desktop act where the gesture started. A gesture queued on the desktop carries a ticket (`desktop::Ticket`: start point, count of user key and button presses, void flag; an action picked from a menu gets a fresh one), and any mismatch voids the whole sequence at every later step, including the worker thread. Right before the first keyboard key or text (mouse and scroll steps do not need this), Finder is activated and a worker thread checks the start point with a fresh window list plus a system-wide AX hit-test, which also catches the Dock: it must be blank desktop or an icon itself, with no mouse button or modifier held. If the desktop has keyboard focus and the icon, if any, is selected, the keys are sent at once. Otherwise it waits until the last left click is older than the double-click interval (or Finder would open the icon), re-checks that Finder is frontmost and the ticket valid, posts one tagged left click there, confirms focus and selection, and moves the pointer back. On a blank spot the press and release carry the Shift flag, which keeps the selection and avoids "click wallpaper to show desktop", and an unflagged move follows at once so the system does not keep Shift held. The click on an icon is plain. All this has 1 s from activating Finder and never clicks twice; otherwise the keys are dropped with a notice. It relies on behaviour measured on macOS 27.0, not on a documented contract. Own-app, Dock, SystemUIServer, Control Center and Notification Center bundle IDs pass through; visible shell surfaces above layer 0 are checked before underlying application windows. A slow `target_at` (>2 ms) is logged once.

`Target.exe` is the **bundle id**, such as `com.google.Chrome`, falling back to the full executable path for unbundled programs. App scopes use that same identity through the unchanged core matcher (case-insensitive). `Target.class` is the **bundle id**, such as `com.google.Chrome`; it filters system UI and is not a second scope matcher. `wid` is the CGWindowID, `pid` the owner PID. The current shared engine resolves scopes from `exe`, not title/class. Window titles are cached at `Host::window_title`; actions referencing `%MS_WIN_NAME%` lazily refresh them on an AX worker, matching AX windows by position and size. No Screen Recording prompt is needed. A moved/closed or inaccessible target is skipped rather than operating on an unrelated focused window.

The frontmost app's first layer-0 window is compared with each full screen frame (2-point tolerance). A matching fullscreen Space or presentation window pauses button and edge gestures. This is on by default and can be changed globally (`pause_on_fullscreen`) or per app and group. Detection may lag the snapshot by roughly one interval.

| Action | macOS support / limits |
| --- | --- |
| KeySequence | Supported: Command/Option/Control/Shift, tagged events, timer-based sleep/repeat; only `down_up`, mapped keyboard keys, mouse buttons, wheel and supported shared grammar |
| WindowOp Minimize | AXMinimized = true on the captured window |
| WindowOp ToggleMaximize | AXZoomButton + AXPress; minimized windows or absent buttons log and skip |
| WindowOp Close | AXCloseButton + AXPress on the captured window; normal unsaved-document prompts still apply |
| WindowOp ToggleTopmost | Unsupported public cross-app API: translated short toast and log |
| LaunchApp | .app path, bundle id or absolute executable via asynchronous NSWorkspace; if LaunchServices rejects an unbundled executable, launch it on a worker; args use quoted/escaped word splitting without shell expansion |
| LaunchApp if_running | Activate reuses/activates an existing app; RunAgain requests a new instance (app may refuse); SendKeys is treated as Activate and logged; elevate is ignored and logged |
| OpenUrl | NSWorkspace, optional browser .app path/bundle id; selected text is URL-encoded, or opened directly if it is already a URL |
| Shell | Detached `/bin/zsh -c`; null stdin/stdout/stderr; asynchronous exit-status log without script content |
| SystemKey | Play/pause, next, previous, mute, volume up/down, built-in brightness up/down; unknown keys log and skip; no external DDC |
| Menu | Native NSMenu at the captured cursor position; recursive submenus; actions queued after selection; columns ignored |
| Lua | Shared Lua 5.4 runtime on a worker; macOS backend and limits below; self-test only logs and never starts a VM |

`%MS_EXE%`, `%MS_PID%`, `%MS_WID%`, `%MS_WIN_NAME%`, `%MS_TARGET_MODE%`, mouse coordinates and app basename retain shared-engine semantics. `%MS_SELECTED_TEXT%` first reads AXSelectedText from the system-wide focused element. If unsupported, it snapshots all pasteboard items/types, posts tagged ⌘C, polls changeCount for up to 300 ms, reads the string and restores the previous contents. Backup is split across timer turns (up to 64 items / 256 types / 8 MiB / 300 ms); incomplete or promised-file backups skip capture without modifying the pasteboard. `%MS_CLIPBOARD_TEXT%` reads NSPasteboard before the copy fallback. There are no sleeps on the main thread. Avoid changing the clipboard during that short fallback: the system does not identify which writer changed it. Secure fields, app AX gaps and late copy responses can yield empty text. Logs never include keys, text, clipboard contents, scripts or URL query strings.

## macOS defaults

`Config::builtin()` uses the shared `assets/default-config.json` preset library. Presets expand for the current platform; macOS keeps its pause shortcut, corner names and enabled rules. App scopes are filtered for each platform: Explorer/cmd on Windows, disabled-app suggestions on Mac. Existing saved configurations, including M1 configs, are preserved. Self-test uses new defaults in memory. For interactive testing, quit the app, back up and remove the configuration file, then restart to initialize the shared defaults.

| Gestures | macOS decision |
| --- | --- |
| Back / forward | ⌘[ / ⌘] |
| New / reopen / close tab, refresh | ⌘T / ⌘⇧T / ⌘W / ⌘R |
| Previous / next tab (both patterns) | ⌃⇧Tab / ⌃Tab |
| Top / bottom | ⌘↑ / ⌘↓ |
| Copy / paste / cut / paste + Enter | ⌘C / ⌘V / ⌘X / ⌘V then Return |
| Enter / backspace / forward delete / Esc | Return / Delete / Forward Delete / Esc |
| Screenshot / minimize / full screen / close window | ⌘⇧4 / AXMinimized / ⌃⌘F / AX close button |
| Previous / next desktop | ⌃← / ⌃→ |
| Corners / edge combinations | See the M3b table below; new defaults apply to fresh configurations |
| Zoom in / out / reset | ⌘= / ⌘− / ⌘0 |
| Maximize / minimize | Enabled: AX zoom button / AXMinimized on the captured window |
| Topmost | Disabled: no public cross-app API |
| Force kill / web search | Enabled: `/bin/kill -9 %MS_PID%` / selected-text search |
| Media / volume | Enabled: tagged NX system-defined events |
| Brightness | Supported for built-in displays; defaults remain disabled for the Mac mini external-display test setup; external DDC is out of scope |
| Task Manager / system settings | Enabled: `com.apple.ActivityMonitor` / `com.apple.systempreferences` |

System and application shortcuts can be reassigned. F11, Spaces and Mission Control depend on Keyboard Shortcuts settings. Maximize/restore is not replaced by full screen. macOS has no public API for keeping another application's window always on top. Labels and the Hot Corner warning use all ten translation catalogs.

## Screen corners, edges and system Hot Corners

The canvas uses the union of **full** `NSScreen.frame` rectangles, converted from AppKit bottom-left coordinates to Quartz global logical points with `screens[0]` as the origin reference. `visibleFrame` is used only for label anchors: neither the menu bar nor Dock is subtracted from edge hit testing. Retina scale changes rendering, not event coordinates. Negative screen origins and displays above/below the primary are included. As on Windows, edges belong to the virtual desktop bounding rectangle: internal display seams are not edges; an unoccupied corner of a staggered multi-display bounding rectangle cannot be reached with a physical pointer.

The shared engine requires a 30 ms dwell. macOS can stop emitting mouse moves when the pointer hits a boundary, so the main timer supplies one settle check after 40 ms. It uses the last delivered position, starts only an idle edge capture, or re-evaluates an existing button-free edge trace after its final segment has grown past the denoising threshold. It does not post another event, append trace points or affect held-button gestures. Pure corners fire once until the pointer leaves the edge region; wheel combinations can repeat while held at the edge; the first click/wheel must be within one point of the edge. The shared 100-segment maximum and swallowed-button-release handling remain in effect.

| Position / input | Fresh macOS default |
| --- | --- |
| Top-left | Mission Control, ⌃↑ |
| Top-right | Unbound (the old template is disabled) |
| Bottom-right | Show desktop, F11 |
| Bottom-left | Spotlight, ⌘Space |
| Top + wheel up / down | Volume up / down |
| Top + middle / right click | Mute / play-pause |
| Bottom + wheel | Brightness templates disabled: Dock overlap and external-display limitations |
| Right + ↑↓↑↓ rubbing | Activity Monitor (`com.apple.ActivityMonitor`), execute on match without a button release |

Top-right stays unbound because Notification Center has no stable public scripting entry, and Launchpad/Apps availability and shortcuts differ across macOS versions. No private API or fixed application path is assumed. Saved configurations are preserved; changing built-in defaults does not rewrite an existing user's rules.

At startup and after each **successful** config reload, the host refreshes and reads `com.apple.dock` preferences through `CFPreferencesCopyAppValue`: `wvous-tl-corner` → 9, `wvous-tr-corner` → 3, `wvous-bl-corner` → 12, `wvous-br-corner` → 6. Missing/non-numeric values and 0/1 mean no action. A value >1 conflicts only with an enabled binding beginning with that corner in an enabled scope (including corner combinations and app scopes). Each conflicting corner is logged once per check; one short translated toast names all conflicts. It does not alter system preferences or Mousetroke bindings. Modifier-based system Hot Corners are conservatively reported too. This check is skipped in self-test, and is not a continuous preferences watcher.

## Screenshots, pinned images, text recognition and AI requests (`capture.snip`, `capture.pin`, `capture.ocr`, `capture.llm`)

`src/ocr/`, macOS 14 or later. ScreenCaptureKit is **weakly linked** in `crates/mousetroke/build.rs` so the app still launches on macOS 11–12.2; `crates/mousetroke/tests/mac_linking.rs` fails if it becomes a normal link again.

- `mod.rs` runs each recognition on its own thread; the event tap never waits for it. One marker (`Task`) follows a recognition from the moment the gesture is queued (`accept`) until the user has been told something; before the first recognition there is none. A new recognition, switching spaces, a display change and quitting void the latest one, queued or running. Each window and callback holds its own marker and touches no other. The marker is checked right before each screen is captured, the image is handed to the child process, and text is read; work already under way may finish, but its result is dropped. Every window, toast, clipboard write and permission request goes through `step`, which does nothing once the marker is void.
- Clipboard writes, including ⌘C and ⌘X in the panel, wait in the action queue (`actions::with_clipboard`), so another gesture that is reading the selection through ⌘C cannot mistake recognized text for the selection. The context menu of the text box is the exception: it writes directly.
- `select/` uses the shared annotation history, toolbar and geometry in logical points. The magnifier samples frozen pixels in sRGB. `output.rs` copies the rendered crop as PNG and TIFF or saves it as PNG. Quick save defaults to `~/Pictures/Mousetroke`.
- `pin.rs` keeps one floating panel per screenshot. The shared `PinView` tracks zoom and the visible area in points. Copy and Save As use the visible crop at the original pixel density, including annotations. Local text recognition uses that crop without annotations.
- While the user is selecting an area (`select.rs`), `events.rs` keeps mouse and key presses away from the gesture engine; releases still reach it, to pair with presses it swallowed earlier.
- `capture.rs` lists windows fresh for every screenshot. It keeps pinned images by window ID while excluding this process’s other overlays, including the trail and hints. Call it only when access is granted because touching ScreenCaptureKit earlier can trigger the system prompt.
- `vision.rs` recognizes text in a short-lived child process (`--recognize-text`), because Vision keeps about 50 MB resident after its first use. The very first run on a Mac compiles the models, which takes about a minute; `--prepare-text-recognition` does that in the background at low priority when a binding uses local recognition. Automatic, built-in and imported WeChat settings all use Vision.
- Only AI recognition or an AI request sends the cropped image to the configured service. Both use the same provider, model and keys in macOS Keychain. The panel formats Markdown using the shared parser and copies the original answer. AI recognition also uses the model for translation if supported. Web translation and search send text to the selected website.
- Without Screen Recording access nothing is captured, read or written to the clipboard; `access.rs` guides the user instead. The first time macOS shows its own prompt. If access was refused, our window explains why it is needed and where to click; later attempts in the same run show a compact clickable reminder card with buttons to open **Preferences → System permissions** (`--permissions`) or open System Settings directly. macOS shows Screen Recording and Accessibility prompts from the same process, so a prompt window alone does not say which one it is. We only wait for prompts that appeared after the current recognition started, and stop waiting once access is granted; older ones never block. Our windows are placed beside prompts when they open, if there is room.
- A recognition is answered once: a result, an explanation, an error or “interrupted”. It counts as answered only after the panel or explanation is open, the toast is queued, or the system prompt has been seen. The engine draws only the newest queued toast, so another toast arriving at the same moment can replace it. A recognition the user cancelled, replaced with a new one, or left by moving the keyboard focus away from the selection ends silently.
- `permissions::ScreenRecording` tells “never asked” from “denied” in a fresh child process without prompting. `CGPreflightScreenCaptureAccess` is cached per process, so the engine must not rely on it.
- Images and recognized text stay in memory: never written to the log or to disk.

## Shared Lua runtime

`crates/mousetroke-lua` owns VM creation, safe standard-library setup (`Lua::new`), the 8 MiB memory limit, BOM handling, `ms_action(pos, wid, pid, exe, title, mode)` entry dispatch, integer compatibility conversions, formatting, the `ms` table and the migrated neutral tests. `LuaPlatform` receives plain Rust values. The Windows crate keeps the original Win32 implementation and WG/User32/luanet/import shims; the macOS crate implements supported operations using M3a helpers. `wgAction` remains an entry fallback, but macOS does not install Windows legacy tables.

Each gesture starts a fresh VM on a worker, after obtaining the captured target's title through AX on that worker. `wid` is CGWindowID; `exe` is the captured bundle id (or executable-path fallback); `pid`, title and mode describe that captured target. AppKit requests go through a bounded queue (64 requests, at most 8 drained per timer turn). Only the Lua worker waits for a read result; the main thread never waits for Lua. `ms.keys` retains parsed text mode and returns after the timer-driven sequence completes; pauses and mouse input remain responsive during sequence delays and `ms.sleep`.

| Lua API | macOS support |
| --- | --- |
| `ms.log`, `ms.sleep`, `ms.read_text` | Supported on the worker; explicit logs/errors may include script-provided text |
| `ms.get_mouse_pos`, `ms.set_mouse_pos` | Quartz global points; posted moves carry the recursion-suppression tag |
| `ms.get_screen(x, y)` | Full containing display bounds `{left, top, right, bottom}`, exclusive right/bottom; primary fallback outside all screens |
| `ms.keys(sequence, text_by_default?)` | Shared parser, mapped keyboard chords/text, mouse buttons/wheel, sleep/repeat; unmapped items skipped like M3a KeySequence |
| `ms.open`, `ms.run`, `ms.cmd` | M3a NSWorkspace URL/app launch and `/bin/zsh -c`; run args use the existing quoted word parser |
| `ms.is_paused`, `ms.set_paused`, `ms.show_toast` | Supported; state writes are dispatched to the main thread; toast uses the engine queue |
| `ms.get_clipboard_text`, `ms.set_clipboard_text` | String pasteboard on the main thread; set replaces current contents |
| `ms.focus_win(wid)` | Raises/unminimizes a captured or discovered CGWindowID through the existing worker AX lookup, then activates its app on the main thread |
| `ms.find_win_by_class`, `ms.find_win_by_title` | On-screen CG windows, Rust regex on bundle ID or AX title; up to 32 `{text, hwnd}` entries; AX on worker, app identity on main thread |
| `ms.set_win_state`, `ms.get_win_state` | AX minimized/fullscreen attributes and built-in zoom button on worker; main-thread work-area geometry identifies `max`; app-defined content-sized zoom may still report `normal` |
| `ms.set_win_top` | No operation + one log: no public API for cross-app topmost, as with the built-in action |
| `ms.get_brightness`, `ms.set_brightness` | Built-in display only, through DisplayServices loaded at runtime; the position is ignored and external DDC is unsupported. nil on failure |
| `ms.show_settings` | Opens the independent settings process using the current engine config |
| `ms.is_keys_pressed` | Combined-session CG key state and modifier flags; all listed keys/modifiers must be down together; missing Accessibility permission returns false + one log |
| `ms.keys_down`, `ms.keys_up` | Supported; posted directly from the script worker; `ms.set_mouse_pos` sends drag events while a button is held this way |
| `WG`, `User32`, `luanet`, `import` | Windows-only shims, absent on macOS |

Window discovery/state calls require Accessibility; missing permission returns nil for queries and skips writes, with one permission log. CGWindowID-to-AX matching reuses PID/bounds, so identical overlapping bounds remain ambiguous. `min`, `max`, `normal`/`norm`/`restore` and `fullscreen` are accepted on Mac; other state names are ignored. `max` recognizes frames within 2 logical points of a work area. Content-sized zoom has no universal public AX state flag: repeated `max` may toggle it and restore cannot reliably undo it; use the built-in toggle for those apps. Numeric brightness failures now return nil in `ms.*` on both platforms; only Windows legacy brightness wrappers retain -1.

Compatibility deliberately retains the existing Windows execution policy: **there is no wall-clock timeout or cancellation hook**. Load/entry errors stop that VM invocation, memory errors respect the 8 MiB limit, and sleep blocks only its worker. An infinite loop can consume a worker until process exit; changing this policy on both platforms is separate work. `Lua::new` is not an untrusted-code security boundary. In self-test, Lua actions log their dry-run kind before any AX, clipboard or VM work.

## Self-test and real-Mac verification

Quit the running instance. With the same graphical user logged in, run the signed executable directly over SSH:

```bash
MOUSETROKE_SELFTEST=1 target/mac/Mousetroke.app/Contents/MacOS/mousetroke
result=$?
tail -n 80 "$HOME/Library/Logs/mousetroke/mousetroke.log"
test "$result" -eq 0
```

Self-test preserves existing saved config. Once its warm-up move reaches the tap, it posts **untagged** right-button ↓ then → drags (200 points per leg, 30 steps per leg, at least 10 ms apart), then a plain right click. Avoid physical mouse input. After that, it posts one untagged move into the virtual top-left corner, waits for the idle settle check, verifies one corner match, then moves away. It requires one expected close-tab match plus one top-left match, exactly one tagged replay down/up pair, positive real-overlay `start_session`/`line_to` counters, two expected KeySequence dispatches in dry-run mode, and non-empty bundle IDs resolved from the mouse-down target. A system Hot Corner can still react to the physical cursor move; clear it before an isolated self-test. The executor logs what it would post and **never posts ⌘W or other action keys**. The cursor is restored. Exit **0** means all checks passed; **1** means failure or a 120-second timeout. Overlay counters verify calls, not WindowServer pixels.

Then start normally with the macOS defaults and check:

1. In a browser with history, draw ←/→; verify back/forward, trail, translated label and unchanged focus. Try ↓→ on a disposable tab; it must close that tab.
2. Start another gesture within 200 ms of release, repeatedly. No old trail should remain or erase the new trail. Try an unrecognized gesture and verify its toast disappears.
3. Repeat on Retina/1x screens, screens left/above/below primary, across screen boundaries and in a full-screen browser (gestures must pass through while fullscreen pause is active). Verify visible-frame label anchors, crisp text and configured colors/width.
4. While idle and drawing, connect/disconnect a display, change resolution/scaling or rearrange screens. The old canvas must close, capture must cancel, and the next gesture must use the new layout.
5. Test copy/paste, tab navigation, Option/Control/Command chords and `#c{SLEEP 500}#v` in a disposable document. Confirm no recursion or stuck modifiers; clicks and pause should respond during delays.

Config: `~/Library/Application Support/mousetroke/config.json`. Log: `~/Library/Logs/mousetroke/mousetroke.log`, rotated at 1 MiB to `.log.old`. `MOUSETROKE_SHAPE_SAMPLES=1` enables normalized shape samples. A nonblocking exclusive `flock` prevents duplicate instances.

AppKit, engine, tap, overlay, timers, menus and the key executor all run on the main thread. Lua VMs run on workers. WindowServer queries, AX IPC and process launch/wait run on workers with plain data sent back to the main timer. Replay and action injection occur after the tap returns. Logs use a bounded background queue; callback boundaries catch Rust panics. Windows config and CLI behavior are unchanged. Pure coordinate/color tests also run on Windows.

## M3a reviewer checklist (real Mac)

Use a signed build with Accessibility granted, an active graphical session, and fresh macOS defaults copied as described above. Run the self-test first (exit 0; resolved bundle id non-empty; no action side effects). Use disposable documents/windows and a disposable process for destructive actions. For action cases without a built-in binding, temporarily assign the JSON action to a known gesture in the config and let hot reload apply it.

- Target/scopes: overlap two apps, keep A frontmost but draw on B's exposed window; B's bundle-id scope (for example `com.google.Chrome`) must win; repeat after moving the .app, a disabled scope, and two windows of the same app.
- Desktop scope: draw on empty desktop, on an icon and in a Finder window, with and without **Desktop** in the settings; right-click a desktop widget; repeat with Stage Manager, "click wallpaper to reveal desktop" and a second display.
- Fallback/ignore: right-click the desktop, Dock, menu bar, Control Center, Notification Center and Mousetroke menu; normal system menus must work without an accidental gesture.
- Fullscreen pause: enter a browser fullscreen Space, then a presentation covering an entire display; gestures pass through, resume after leaving; a merely maximized window with the menu bar visible must not pause; repeat on a secondary screen.
- KeySequence: back/forward and `#c{SLEEP 500}#v`; observe correct keys, responsive pause/clicks during the delay, no recursive gestures or stuck modifiers; a gesture over a background window must activate that window first, while a screen-edge gesture must send to the frontmost app.
- Minimize: draw on an exposed background window; only that window enters the Dock, the other app stays open.
- ToggleMaximize: draw twice on a resizable window; zoom then restore; a window without a zoom button logs and skips; minimize it before dispatch to verify the minimized skip.
- Close: draw on a disposable background window; only the captured window closes (or asks to save).
- ToggleTopmost: enable a temporary binding; observe a short translated unsupported toast and log, no window stacking change; repeat after changing UI language.
- LaunchApp Activate: launch `com.apple.ActivityMonitor`, then its .app path; the second gesture activates the existing app; quoted args such as `--args 'two words'` must remain separate arguments when tested with a suitable app.
- LaunchApp RunAgain/SendKeys/elevate: test a disposable app supporting multiple instances; RunAgain requests a second instance, SendKeys activates without typing args, elevate logs unsupported without prompting for root.
- LaunchApp executable: launch an absolute test executable such as `/usr/bin/true`; a completion status appears and mouse input remains responsive.
- OpenUrl: select `a b&中文` and invoke search; the query is encoded exactly once; select `https://example.com/?x=1` and observe direct navigation; repeat with `browser:com.apple.Safari` and a browser .app path.
- Shell/variables: use `/bin/sleep 2; /usr/bin/printf '%s\n' '%MS_EXE%' '%MS_PID%' '%MS_WID%' '%MS_WIN_NAME%' '%MS_TARGET_MODE%' '%MS_CLIPBOARD_TEXT%' > /tmp/mousetroke-m3a-vars`; input stays responsive, file values describe the captured target, status is logged later, no values appear in the log.
- Force kill: open a disposable app and draw the kill gesture on its window; `/bin/kill -9` ends only the captured PID.
- Selected text AX: select text in TextEdit and search; the selected text is used while an existing rich clipboard remains unchanged.
- Selected text fallback: in an app that omits AXSelectedText, select text and search; ⌘C works, the previous text/rich/image pasteboard items are restored; with no selection or a copy timeout the action completes using empty text and input stays responsive.
- SystemKey play/next/previous: with a media app open, trigger each action; playback toggles and tracks move as expected, with no echo gesture.
- SystemKey mute/up/down: observe system volume changes; on fixed-volume external audio outputs macOS may ignore them.
- SystemKey brightness up/down: on a MacBook built-in panel brightness changes; on the Mac mini external display only the scope-limit log is expected; unknown key logs and skips.
- Menu: invoke a multi-item menu with a nested menu; choose an action and observe it after menu dismissal, Escape cancels; repeat with monitors left/above/below primary and mixed Retina scale to verify cursor placement.
- Lua: assign `function ms_action(pos, wid, pid, exe, title, mode) ms.log("target %d %s", pid, title); ms.keys("#c{SLEEP 500}"); ms.sleep(500); ms.show_toast("Lua OK"); end`; use a disposable document, check captured context, responsive input/pause during delays, and no recursive gestures. Test text-mode keys and clipboard set/get; call an unsupported API twice and verify nil plus only one unsupported log.
- System Settings: invoke the default gesture; the existing settings app activates or opens using its bundle id.
- Permissions/privacy: keep Screen Recording denied, revoke/regrant Accessibility and Input Monitoring separately; prompts/recovery work, AX title has no Screen Recording dependency, no sensitive action content appears in the log.

Remaining risks requiring hardware validation: WindowServer/LaunchServices/AX behavior on macOS 27 and macOS 11, approximately 250 ms stale targeting/fullscreen snapshots, applications with incomplete AX support or identical overlapping window bounds, the unavoidable race with unrelated or late clipboard writes, and media/brightness hardware policy. Synchronous individual AppKit pasteboard calls still depend on the pasteboard server/provider responding promptly; timer slicing bounds our own work, not a misbehaving external provider.

## M3b reviewer checks (real Mac)

- Build/check/clippy on the Mac with the system `cc` (vendored Lua compiles from source); run core/engine/lua/mac tests and the signed self-test; require exit 0 and two dry-run dispatches with no action key posting.
- On the 2560×1440 display, push into each enabled corner once, remain there, move away and return. Mission Control, F11 and Spotlight depend on the user's system shortcut assignments. Top-right should do nothing.
- At the literal menu-bar top row, test repeated wheel volume and middle/right clicks. Just below the edge, native clicks/scrolling must pass. The Dock must keep working; brightness defaults remain disabled.
- Rub ↑↓↑↓ along the right edge without any mouse button: Activity Monitor opens once. More rubbing must not fire until leaving/re-entering. For the scribble limit, use a temporary non-executing long edge-trace binding and exceed 100 segments, with/without an additional held button; release must not leak.
- Set each system Hot Corner in turn, reload the configuration, and verify one named warning only for enabled Mousetroke corner bindings; disable the binding/scope and reload to verify no warning. Confirm neither setting is changed. Repeat after changing UI language.
- Repeat edge/corner input on left/above/below display layouts, mixed scaling, and after hot-plug/rearrangement; test fullscreen pause. Internal seams and physically unreachable bounding corners follow the Windows virtual-desktop behavior.
- Run the Lua cases above, plus URL/app/shell actions, captured-app focus, unsupported calls and load/runtime errors. Restart after deliberately testing a runaway script; there is no script cancellation UI.


## Settings (M4)

Build the embedded UI **before** invoking `scripts/mac/bundle.sh`:

```bash
cd crates/mousetroke-settings/ui
npm ci
npm run typecheck
npm test
npm run build
cd ../../..
CARGO_TARGET_DIR=target CARGO_BUILD_JOBS=4 scripts/mac/bundle.sh
```

The default `custom-protocol` feature embeds `ui/dist` into the executable. The bundle remains a single `Contents/MacOS/mousetroke` executable. `mousetroke settings [config] [--about]` runs Tauri on that process's main thread. The menu bar has **Settings… (⌘,)** and **About Mousetroke**; both spawn a separate settings process with the engine's config path. Closing settings exits that process; engine config hot reload continues unchanged. `ms.show_settings()` uses the same launch path. `mousetroke [run] [--config path]` also supports an explicit engine config.

Engine and settings hold separate nonblocking `flock` files in Application Support. The locked files are never replaced or unlinked during normal use. A second settings launch atomically publishes a focus/about request, and the existing process restores, shows and activates its native window. Requests also work while the first window is still starting. No title search, Screen Recording permission or PID-based signaling is involved. A single settings instance edits the config selected by its first launch; later launches focus it without changing that config.

The settings backend lives in `platform/windows.rs` and `platform/macos.rs`, with platform-specific icon and picker modules. macOS uses `NSLocale.preferredLanguages`, the same config/log locations as the engine, regular `NSWorkspace.runningApplications`, and `NSWorkspace.iconForFile` → TIFF → `NSBitmapImageRep` PNG with a bounded cache. Every app selector, drop and `.app` resolution returns the **bundle id**, falling back to an absolute executable path for non-bundle programs. App scopes, `%MS_EXE%` and Lua `exe` follow that identity. Existing path-based app scopes must be reselected to use the bundle id; saved configs are not silently rewritten.

The picker places a transparent click-catching window on every display, uses a crosshair and translated hint, and handles left-click, Escape, right-click and a 60-second timeout. It converts AppKit points to Quartz coordinates, including negative display origins, and selects the first normal layer-zero window under the point, excluding Mousetroke and system UI. It reads bounds and owner PID only, never window titles, so **Screen Recording is not required**. Fullscreen Spaces, cursor appearance and display rearrangement still need real-Mac validation.

Login launch uses **SMAppService.mainAppService on macOS 13+**, discovered only after a runtime version check; no 13+ class symbol is imported on Big Sur. Enabled state comes from the service status, including user approval/disabled states. Approval-needed registration shows a translated instruction and stays unchecked. Run the signed `.app`, rather than a standalone development binary, for this path. On **11–12**, a per-user `~/Library/LaunchAgents/io.github.eiaao.mousetroke.plist` contains the absolute executable path as one ProgramArguments entry, with RunAtLoad. `launchctl enable/bootstrap/disable` applies changes without stopping a running engine when login launch is disabled, and status checks the plist, loaded service and launchd disabled override. No administrator privileges are needed. Moving the app requires re-enabling login launch.

macOS retains the native title bar/traffic lights and light/dark appearance. The backend platform value drives Command/Option/Control/Shift names, physical-key recording and ⌘F/⌘D/⌘Z/⌘⇧Z UI shortcuts; stored keys remain shared Windows-VK logical values. Finder, menu bar, login launch and application examples have ten-language variants. Unsupported imported action options get an explicit warning and repair button. Key sequences support mouse buttons and wheel input. Keys without a macOS mapping, such as `{F24}`, trigger a localized validation error. Topmost cannot be selected, elevation is hidden, and Windows Lua shims are called out. Mac About supports shared update checks and release notes, one-click verified installation and a secondary manual download; Preferences controls daily checking. About also exposes the homepage, source/Star and feedback links.

Fresh macOS defaults disable gestures in Parallels Desktop, VMware Fusion, Windows App, Screen Sharing, VirtualBox VM, Blender, Cinema 4D, Maya, Unity and Unreal Editor. Remote/VM apps need their mouse buttons passed through to another OS; 3D/game editors need right/middle drag for viewport navigation. These bundle-id entries also populate the existing recommended-disable picker and onboarding list; installation detection uses LaunchServices. Existing configurations remain intact.

CI builds/tests the UI on macOS and Windows, builds the embedded settings library and binary, and runs the Rust command tests plus `settings_config_round_trip` without a window server or permissions. The smoke test exercises missing config defaults, validated atomic save, reload, export/import and invalid-config reporting.

Real-Mac hand test (signed bundle; macOS 27 on Apple silicon, repeat login fallback on 11/12):

1. Open Settings from the menu and CLI with a config path containing spaces; reopen normally and with `--about`, including while minimized. There must be one settings window and the engine must keep responding after closing it.
2. Edit a gesture, pause hotkey, language and trail setting; verify save/reload, live engine behavior, undo/redo and light/dark appearance. Record Command/Option/Control/Shift, arrows and function keys.
3. Select running apps, browse/drop a `.app` from /Applications, and select an executable. Verify bundle ids/full executable paths in the saved scope and matching behavior in the engine. Check icons and the ten default-disabled apps.
4. With Screen Recording denied, pick an overlapping background app; cancel with Escape/right-click. Repeat on the 2560×1440 screen, fullscreen Spaces and secondary screens at negative origins; no click should reach the target app.
5. Enable/disable login launch, verify the actual System Settings state, log out/in, and repeat with user approval denied. Confirm engine status/start and Finder/log/project links.
6. Open About, check current/latest version and release notes, and install the newer DMG in-app; import unsupported action options and check their warning and explicit repair. Run onboarding in each of the ten languages and check native traffic lights and focus.


## Universal beta release

The reviewer Mac needs Xcode Command Line Tools, Rust, Python 3 and both Rust targets.
There is no Node dependency in these scripts: copy the already built
`crates/mousetroke-settings/ui/dist` from Windows before building. CI builds it with Node 22.

```bash
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR="$PWD/target" MACOSX_DEPLOYMENT_TARGET=11.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 -m pip install dmgbuild==1.6.5
cargo test -p mousetroke-core -p mousetroke-engine -p mousetroke-mac -p mousetroke-settings --locked
# 快速主机架构开发包；开发证书缺失时有明确警告并回退 ad-hoc。
bash scripts/mac/make-dev-cert.sh
bash scripts/mac/bundle.sh
# CI 冒烟明确选择 ad-hoc，不能用于公开发布。
MOUSETROKE_SIGN_ID=- MOUSETROKE_REQUIRE_SIGNING=0 bash scripts/mac/bundle.sh --universal
MOUSETROKE_SIGN_ID=- MOUSETROKE_REQUIRE_SIGNING=0 bash scripts/mac/dmg.sh
```

Create the release certificate **once**, in a private directory outside every repository
and worktree. The script refuses existing output, repository paths and paths resolving
through symlinks into the repository. Enter a nonempty password twice without echo.
The ten-year certificate is RSA 2048 with the codeSigning EKU and common name
**Mousetroke Self-Signed**. The private key is removed from the system temporary directory
on exit. Only the password-protected p12 remains, with owner-only permissions.

```bash
mkdir -p "$HOME/.config/mousetroke-release"
chmod 700 "$HOME/.config/mousetroke-release"
bash scripts/mac/make-release-cert.sh "$HOME/.config/mousetroke-release/signing.p12"
# 脚本只打印此命令；执行后从剪贴板粘贴到 GitHub Secret，不把内容输出到日志。
base64 < "$HOME/.config/mousetroke-release/signing.p12" | tr -d '\n' | pbcopy
```

Set repository Actions secrets `MAC_SIGN_P12_BASE64` to that clipboard value and
`MAC_SIGN_P12_PASSWORD` to the entered password. Back up the p12 and password securely;
**do not regenerate the certificate for each release**. Do not put either in git or logs.
The release job fails if either secret is absent or import/signing fails. It creates an
unlocked temporary keychain, imports the identity, allows codesign access, signs with
`--options runtime`, then restores the keychain list and deletes temporary signing material
with an `always()` step. No notarization is performed in M5a.

For a real signed local build over SSH, import that same p12 into a temporary unlocked
keychain. Run these commands in a subshell so cleanup also happens on failure. Enter the
P12 password interactively; do not substitute its literal value into a command.

```bash
(
set -euo pipefail
umask 077
temporary=$(mktemp -d)
keychain="$temporary/release.keychain-db"
trap 'security delete-keychain "$keychain" >/dev/null 2>&1 || true; rm -rf "$temporary"; unset p12_password keychain_password' EXIT
read -r -s -p 'P12 password: ' p12_password; printf '\n'
keychain_password=$(openssl rand -hex 32)
security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 21600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
security import "$HOME/.config/mousetroke-release/signing.p12" -k "$keychain" -P "$p12_password" -T /usr/bin/codesign >/dev/null 2>&1
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$keychain_password" "$keychain" >/dev/null 2>&1
export MOUSETROKE_SIGN_KEYCHAIN="$keychain"
export MOUSETROKE_SIGN_ID='Mousetroke Self-Signed' MOUSETROKE_REQUIRE_SIGNING=1
bash scripts/mac/bundle.sh --universal
bash scripts/mac/dmg.sh
lipo -archs target/mac/Mousetroke.app/Contents/MacOS/mousetroke
codesign --verify --strict --verbose=2 target/mac/Mousetroke.app
codesign --verify --strict --verbose=2 target/mac/Mousetroke.dmg
codesign -d -r- target/mac/Mousetroke.app
hdiutil verify target/mac/Mousetroke.dmg
)
```

`sign.sh` reads the certificate itself to pick the signing mode. A Developer ID Application
certificate gets codesign's standard designated requirement and a secure timestamp; any other
certificate gets the pinned requirement below. Releases still use the self-signed identity.

Expect `arm64 x86_64` (order may differ). The designated requirement must retain
`identifier "io.github.eiaao.mousetroke" and certificate root = H"<same SHA-1>"`
across independently rebuilt versions. This explicitly avoids a requirement based on the
binary's changing code hash. SHA-1 here identifies the certificate, not the asset checksum.
Keep the app in the same Applications path. Certificate changes, moving the app or macOS
policy changes may still require granting permissions again; verify on both macOS 27 and 11.

Measured on macOS 27 with isolated test bundles: updates within one certificate keep the
Accessibility grant, in either signing mode. Moving from the self-signed certificate to
Developer ID invalidates it while System Settings still shows the switch on, and toggling that
switch does not help; the old record has to go. So when the user clicks **Grant…** without
access, the app starts a child process that checks access afresh, verifies the app's own
signature with the updater's rules, and runs `/usr/bin/tccutil reset Accessibility
io.github.eiaao.mousetroke`; then the app requests access as usual. **Only verified Developer ID
builds clear the record.** Self-signed, development and ad-hoc builds share the bundle ID with
the release, so clearing from them could delete a grant the installed release still uses.

The child has two seconds in total; on timeout it and the tools it started are killed. A
process clears successfully at most once; after a failure the next click tries again. Failures
are only logged and never block the request. Attribution matters too: an app started with
`open`, Finder or the updater holds its own grant (`__CFBundleIdentifier` is this bundle), while
running `Contents/MacOS/mousetroke` normally from a terminal uses the terminal's grant, so
clicking **Grant…** there does not clear the app's record.

This was exercised on macOS 27.0 only. If access is still missing, or on systems where clearing
does not work, remove Mousetroke from the Accessibility list and click **Grant…** again. Input
Monitoring is not reset: it recovered together with Accessibility, and no stale record of its
own was observed.

The change of certificate needs an updater that knows both identities. Mac versions with in-app
updates up to now (0.2.1 to 0.4.16) reject a Developer ID build with a signature error and keep
the installed app; those users install the new version manually once. Never ship the 0.4.16
updater signed with Developer ID: it cannot recognize its own signature and can no longer update
in the app.

`dmg.sh` uses **dmgbuild 1.6.5** (Python 3.9+) to create `target/mac/Mousetroke.dmg` in
UDZO format, volume name **Mousetroke**. Its 640×400 Finder window has 128-point app and
Applications icons, a drag arrow, a hidden `.background.tiff` and no toolbar or sidebar.
Only `background` specifies the artwork: dmgbuild 1.6.5 automatically discovers the adjacent
`background@2x.png` and combines both PNGs with `tiffutil -cathidpicheck` for Retina.
The source PNG directory is not copied into the image. Regenerate the committed PNGs with
`python scripts/gen_dmg_background.py` (development only: `python -m pip install Pillow`,
optionally `--font <font.ttf>`). The image repeats the Gatekeeper first-open instruction.
The image’s app copy is verified before finalizing, and the DMG is signed with the same
identity. `release.yml` runs `windows-test` and `macos-test` alongside the `windows` and
`macos` build jobs, then `publish`. The build jobs
upload `windows-release` (exe + notes) and `macos-release` (DMG) artifacts. Only `publish`
has contents-write permission; it waits for all four, generates and verifies one
`SHA256SUMS.txt` listing `mousetroke.exe` and `Mousetroke.dmg`, then creates one release.

`bundle.sh` removes the previous app before building and removes incomplete bundles on
failure. `dmg.sh` deletes the previous DMG before checking its input, requires both arm64
and x86_64 slices and verifies all code signatures before creating a fresh image. With
`MOUSETROKE_REQUIRE_SIGNING=1` (set for the entire macOS release build job), both slices must
have a certificate signing identity; ad-hoc signatures are rejected. Failed image creation,
signing or verification removes the incomplete DMG. The CI smoke test explicitly uses
`MOUSETROKE_REQUIRE_SIGNING=0` to allow a universal ad-hoc bundle.

## First open, updates and uninstall

Open the DMG, drag Mousetroke to **Applications**, then launch it there. The beta is
self-signed and **not notarized**: if blocked, go to **System Settings → Privacy & Security →
Open Anyway** (older macOS: **right-click → Open**). Browser-downloaded copies may need this again; subsequent in-app updates avoid the repeated prompt. Follow the setup window to grant **Accessibility**
(**Input Monitoring** only if setup asks for it); no Screen Recording, which only “Screenshot to text” needs, on first use. Setup can be skipped and reopened from About, or with `--setup`.
Launching from `/Volumes/` or `/AppTranslocation/` first shows a native Move to Applications
or Quit alert. Installation uses `ditto`, falling back to `~/Applications` if `/Applications`
is not writable. If another copy with the same bundle ID or destination path is running,
**Quit and Replace / Cancel** asks for confirmation. Confirming sends a normal AppKit quit
request to both the engine and settings processes and waits up to 10 seconds; cancelling
leaves them running. Refusal or timeout preserves the old bundle and shows the existing
manual-quit error. No process is force-killed. The replaced copy goes to Trash.
Only the staged new copy has quarantine removed. The installed app is opened with `open -n`
before any engine lock is taken, and a directly mounted DMG is ejected after a short delay.
Errors explain the manual drag-and-open path. Every installation step is logged.

The engine publishes `input-state` once at startup and only when its PID or event tap state
changes. There is no heartbeat write or snapshot expiry. Settings accepts a snapshot only
while the engine lock is held and its recorded owner PID matches the snapshot, so an old
file is ignored after exit or before a new engine publishes its state.

About reuses the Windows version comparison, plain-text release notes, progress and error
states. **Update now** re-resolves the API in native code, downloads `Mousetroke.dmg` and
`SHA256SUMS.txt` using `/usr/bin/curl`, and checks SHA-256 through CommonCrypto in libSystem.
Curl disables curlrc, URL globbing and automatic redirects, requires HTTPS and HTTP 200,
and caps API/checksum bodies at 1 MiB and DMGs at 64 MiB (including chunked responses).
API redirects are rejected; each of at most five asset redirects must match the shared
GitHub host allowlist before connecting. Connect timeout is 10 seconds; total timeout is
30 seconds for the API and 120 seconds for the checksum file. The DMG itself may take up to
30 minutes and only fails after 30 seconds below 1 KB/s. Debug builds alone accept the
loopback `MOUSETROKE_UPDATE_BASE` fixture.

The image is attached read-only with no Finder windows. The mounted and staged app must
match our bundle ID, the release version, and `CFBundleExecutable`; deep strict signature
verification across all architectures must pass, and the app must hold one of two identities:
the self-signed one (identifier plus `certificate root` hash) or this project's Developer ID
Application (Apple anchor, Developer ID intermediate and Application leaf extensions, team
`RY3KT7LYMP`, identifier). Every architecture must declare exactly that designated requirement
and `codesign -R` must confirm it, because strict verification alone does not check the
declaration. Allowed moves are same root → same root, self-signed → Developer ID, and
Developer ID → Developer ID; nothing moves back. Mounted and staged copies must resolve to the
same identity. The rules live in `Identity` (`src/update_helpers.rs`); the ignored test
`real_certificates_follow_the_transition_rules` exercises them with certificates from the keychain.
The running bundle is resolved from `current_exe`; `/Volumes` and App Translocation are
refused. `ditto` copies into `.Mousetroke-update.app` beside the current bundle; quarantine
is removed from that copy, then renames switch current → `.Mousetroke-old.app` and staging
→ current. Failed renames or helper startup/quit requests restore the original bundle.
Once the update lock is held, a leftover `.Mousetroke-update.app` can only come from an update
whose process exited midway: an empty directory is removed, anything else goes to Trash. A
pre-existing `.Mousetroke-old.app` is preserved and reported as busy, never overwritten.

Installation reports its phase through the `update-progress` event (connecting, downloading,
verifying, installing, restarting; type `Progress` in `mousetroke-core/src/update.rs`), and
Settings shows it in a dialog over the window. Download progress is sent at most every 200 ms;
the total comes from the asset's `size` in the release data and is display-only. Falling back
to the mirror starts again from connecting. Connecting and downloading can be cancelled, which
kills curl and waits for cleanup. Closing the settings window cancels the same way, or waits
for an installation that is already past the download. ⌘Q exits immediately: the next update
only clears the leftover `.Mousetroke-update.app`, while temporary files in `$TMPDIR` or a
mounted update image may remain and need manual cleanup. Unsaved settings are written before the update starts, and an
unfinished gesture blocks it.

The new binary starts a detached `update-relaunch` helper and acknowledges readiness
before the settings process requests the engine's normal quit path and exits. The helper
waits up to 30 seconds for both old PIDs, moves the backup to Trash using NSFileManager,
then calls `open -n` on the same installed path with the existing config. Wait failure
rolls back without starting a competing engine. Trash failure restores and opens the old
app; an `open` command failure restores it from the exact returned Trash path and retries
the old app. Only the new version is opened with `--updated`, which makes its engine reopen
Settings on About with an “Updated to” notice; a restored old version may not know the flag
and would exit. Once LaunchServices accepts `open`, later app crashes are outside this
transaction. If a rollback itself fails, both copies are preserved and the log records
the error for manual recovery. Errors after settings exits are recorded in the log.

Temporary downloads are removed and attached volumes are detached on every exit path,
including partial attach failures. If both normal and forced detach fail, the temporary
mount is logged and retained for manual ejection rather than deleting mounted contents.
App copies are only moved to Trash, never recursively deleted. An unchanged signing
identity and installed path preserve TCC grants; in-app downloads avoid browser quarantine and
the second Gatekeeper prompt. **Download manually** remains available for an unwritable
folder or any failure; browser downloads may still require Open Anyway.
The daily worker follows `settings.update_check` and its live reload. It saves the attempt
before networking in `update-state.json` beside the config, checks at most every 24 hours,
and suppresses repeat menu notices for the same version. Rollback of the clock postpones
checking. A version menu item opens settings About. Disabled checks do not read state or
make requests; an already active request may finish, but its notice is suppressed.
Windows retains WinHTTP, BCrypt SHA-256, file replacement/rollback and restart behavior;
mixed Windows/Mac asset and checksum fixtures exercise the actual Windows selectors.

To uninstall, quit from the menu bar; delete the app,
`~/Library/Application Support/mousetroke` and `~/Library/Logs/mousetroke`; remove its login
item in System Settings.

## In-app update acceptance on the Mac mini

Run under the graphical login on macOS 27 / Apple silicon. Quit every existing Mousetroke
engine and settings window first. Use a disposable checkout of this commit and a fresh
review install directory. These commands use the existing dev certificate for **both**
versions; do not recreate the certificate between builds. Python 3.9 is supported.

From a checkout containing this commit:

```bash
set -e
review_dir=$(mktemp -d /tmp/mousetroke-update-review.XXXXXX)
git worktree add --detach "$review_dir/src" HEAD
cd "$review_dir/src"
printf 'Review directory: %s\n' "$review_dir"
export CARGO_TARGET_DIR="$review_dir/target" CARGO_BUILD_JOBS=4
rustup target add aarch64-apple-darwin x86_64-apple-darwin
/usr/bin/python3 -m venv "$review_dir/venv"
. "$review_dir/venv/bin/activate"
python3 -m pip install 'dmgbuild==1.6.5'
(cd crates/mousetroke-settings/ui && npm ci && npm run build)
bash scripts/mac/make-dev-cert.sh
unset MOUSETROKE_SIGN_ID MOUSETROKE_SIGN_KEYCHAIN
export MOUSETROKE_REQUIRE_SIGNING=1

# 先构建支持回环更新源的旧版调试应用，固定到可写安装位置。
cargo test -p mousetroke-mac common_crypto_known_vectors --locked
cargo build -p mousetroke --locked
mkdir -p "$HOME/Applications"
mkdir "$HOME/Applications/Mousetroke Update Review"
installed="$HOME/Applications/Mousetroke Update Review/Mousetroke.app"
mkdir -p "$installed/Contents/MacOS" "$installed/Contents/Resources"
cp "$CARGO_TARGET_DIR/debug/mousetroke" "$installed/Contents/MacOS/mousetroke"
cp crates/mousetroke-settings/icons/icon.icns "$installed/Contents/Resources/AppIcon.icns"
bash scripts/mac/bundle.sh --print-plist > "$installed/Contents/Info.plist"
. scripts/mac/messages.sh
. scripts/mac/sign.sh
sign_mac "$installed"
codesign -d -r- "$installed" > "$review_dir/requirement-before.txt" 2>/dev/null

# 只修改隔离 checkout 的版本，生成真正的高版本通用 DMG；不提交或发布。
cp Cargo.toml "$review_dir/Cargo.toml.before"
cp Cargo.lock "$review_dir/Cargo.lock.before"
/usr/bin/python3 - <<'PY'
from pathlib import Path
import re
path = Path('Cargo.toml')
text = path.read_text()
text, count = re.subn(r'(\[workspace\.package\]\s*\nversion = )"[^"]+"', r'\g<1>"999.0.0"', text, count=1)
assert count == 1
path.write_text(text)
PY
cargo update --workspace --offline
bash scripts/mac/bundle.sh --universal
bash scripts/mac/dmg.sh
cp Cargo.toml "$review_dir/Cargo.toml.higher"
cp "$review_dir/Cargo.toml.before" Cargo.toml
cp "$review_dir/Cargo.lock.before" Cargo.lock
/usr/bin/python3 scripts/update-test-server.py --dmg target/mac/Mousetroke.dmg --version 999.0.0
```

Leave the server running. In a second Terminal, substitute the printed review checkout
path and launch the installed **debug** binary directly so its settings child inherits
the local update source (the release build ignores that environment variable):

```bash
review_dir=/tmp/mousetroke-update-review.XXXXXX
installed="$HOME/Applications/Mousetroke Update Review/Mousetroke.app"
MOUSETROKE_UPDATE_BASE=http://127.0.0.1:8770 "$installed/Contents/MacOS/mousetroke"
```

1. Grant Accessibility (and Input Monitoring if asked) to this signed debug app and confirm Ready
   and a working ← gesture. If testing the first Gatekeeper prompt too, first give the
   debug bundle a browser quarantine attribute (`xattr -w com.apple.quarantine
   "0083;$(printf '%x' "$(date +%s)");Safari;" "$installed"`), open it in Finder, and use
   Open Anyway once. Quit it and use the debug launch command above afterward.
2. Open About → Check for updates → **Update now**. Check the progress dialog, the
   disappearance of settings, one new engine PID and relaunch within 30 seconds. No
   second Gatekeeper/Open Anyway or permission prompt should appear. Settings must reopen
   on About with “Updated to 999.0.0”: the running version must be **999.0.0**, setup
   must remain Ready, and ← must still work.
3. Verify the installed plist and requirement, and inspect attributes and the update log:

   ```bash
   /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$installed/Contents/Info.plist"
   codesign --verify --deep --strict "$installed"
   codesign -d -r- "$installed" > "$review_dir/requirement-after.txt" 2>/dev/null
   cmp "$review_dir/requirement-before.txt" "$review_dir/requirement-after.txt"
   xattr -r "$installed"
   tail -n 100 "$HOME/Library/Logs/mousetroke/mousetroke.log"
   open "$HOME/.Trash"
   ```

   Expect `999.0.0`, matching requirements and no `com.apple.quarantine` anywhere in the
   installed bundle. In Trash, use ⌘⇧. to show hidden files and find `.Mousetroke-old.app`
   (the log records its exact collision-safe Trash path); its plist is the original version.
   Neither `.Mousetroke-update.app` nor `.Mousetroke-old.app` should remain in the install
   directory. `hdiutil info` should show no updater mount left behind.
4. Before the successful case, also try restarting the fixture with `--bad-checksum`:
   clicking Update must leave the original running app, permissions and version intact,
   report a checksum error, and offer **Download manually**. Repeat with fixture version
   `999.0.1` but the `999.0.0` DMG (version rejection), and an independently signed or
   ad-hoc higher-version bundle (signature rejection). For the unwritable case, remove
   write permission from the dedicated review parent directory, click Update, and restore
   its permissions afterward; expect the localized error and manual fallback. An existing
   backup path must produce Busy and remain intact. Use `--rate 2000` (KB/s) to watch the
   progress, `--no-size` for an unknown total and `--drop-after 5000000` for a broken
   connection; cancel, close the window and press ⌘Q while downloading, then update again. Run these attempts from
   the original debug bundle; the successfully installed release ignores the fixture.

The helper's late timeout/Trash/open failures are logged because settings has already
exited; verify that rollback leaves the original app recoverable and never deletes an
app recursively. Re-run from a fresh review directory when testing a second successful
update, and quit the review app before removing the disposable checkout via git worktree.

## M5a acceptance checklist

- Build twice with the same release p12; compare `codesign -d -r-` requirements, verify
  both slices and hardened runtime, and run each host architecture (`arch -x86_64` requires
  Rosetta on Apple silicon). Run natively on the Intel macOS 11 machine too.
- Mount the DMG read-only, verify volume name, app and Applications symlink; launch there
  and from a quarantined/translocated downloaded copy and confirm one installation notice
  plus log. Copy to Applications and confirm no notice. Show hidden files: only
  `.background.tiff` should contain artwork, with both 640×400 and 1280×800 representations
  (`tiffutil -info`); there should be no `.background` source directory. Check the arrow at 1x/2x.
- Keep an older copy's engine and settings window open, then install from a new DMG.
  Cancel must leave both processes and the installed bundle unchanged. Confirm must quit
  both processes and open the replaced copy. Suspend one old process with `kill -STOP`
  before confirming: after about 10 seconds, installation must fail without replacing or
  force-killing it; resume it with `kill -CONT` afterwards.
- With setup showing Ready, leave the engine idle for more than 6 seconds: `input-state`
  modification time must not change and setup must stay Ready. Toggle the tap permissions
  and check the snapshot changes. Quit the engine and leave the snapshot in place:
  setup must show it stopped. Restart it and confirm the snapshot PID matches the lock PID.
- Download through a browser to test real quarantine/Gatekeeper; follow Open Anyway,
  grant Accessibility (and Input Monitoring if asked), verify gestures/settings and then replace with the second signed
  build at the same path. Confirm grants and gestures survive and login launch still works.
- About: test current/newer/error responses, Chinese/English release-note selection and
  fallback, retry, verified in-app update, and manual DMG download. Test the ten UI languages.
- With a newer real release, enable daily checks and confirm one menu notice opening About;
  restart and confirm no second request that day. Disable/re-enable and live-reload the
  preference; inspect the state/log. Invalid/future state and offline networking must not
  block event processing.
- Run `bash -n scripts/mac/*.sh` with a loop and shellcheck if available; CI also runs
  universal + ad-hoc DMG smoke tests. Locally remove either release secret in a test workflow
  and confirm the mac job fails and publish never starts (do not create a public test tag).
- Measure the final signed DMG size and update the website repository before deploying
  the [website](https://mousetroke.com/), which is maintained separately.
  Keep version/changelog updates for the actual release.
