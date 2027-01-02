---
title: "Action library"
description: "Pick ready-to-use actions, set their parameters and check the full Windows and Mac catalogue."
order: 5.5
---

# Action library

**Linux** — App volume uses pactl. Each playback stream matching the target window’s process ID or the chosen app is adjusted independently within 0–100%. Uncertain matches are skipped. Separate audio processes may go undetected.

Presets describe what you want to do, such as close a tab or center a window. Mousetroke stores the preset ID and parameters and chooses the Windows or Mac implementation when it runs. Browser and editor shortcuts still depend on the receiving app supporting them.

## Pick an action

1. Create or select a gesture, then click **Choose action** (or **Change** on an existing action).
2. Search by name, description, alias or shortcut spelling, such as `ctrl+w` on Windows or `cmd+w` / `⌘w` on Mac. Search covers all categories. Without a search, use **Common**, **Browser**, **Edit**, **Text**, **Window**, **Desktop & System**, **Screenshots**, **Media**, **Open**, **Fun**, **Mousetroke** or **Advanced**.
3. Pick a result. Actions with parameters open a form: enter text, choose a date format or search service, or select a URL, file, folder or app. Click **Use this action** to confirm the form. Unavailable actions are disabled with the platform reason; the **Screenshots** category lists only available ones.
4. Test the gesture outside settings. An empty gesture name follows the selected action name. Menu items use the same picker.

The search box receives focus when the picker opens. Use Up/Down to move through available results and Enter to select. Esc closes the parameter form first, then the picker. In multiline text, Ctrl+Enter or Command+Enter confirms the form.

**Convert to advanced action** replaces a preset with its current platform's editable keys, window operation, URL, app, command or system key. The confirmation explains that this is one way: the result no longer follows the preset's platform or language defaults. Native layout, power, literal-text, date/time, plain-copy, pause and settings actions keep their preset form; their cards explain why conversion is unavailable. **Send a shortcut…** at the top of the picker records a key combination on the spot; the **Advanced** group at the end of the list offers commands, Lua and menus; the [advanced action reference](actions.md) also covers the existing editors.

## Text, windows and power

- **Insert text** outputs the literal text, including spaces, line breaks, Chinese, emoji and characters such as `^+#{ENTER}`. **Paste** is the default: it temporarily uses the clipboard and restores its previous **text** after a short wait. If the clipboard contains images, HTML, file lists or other non-text data, or cannot be inspected, it types directly without changing the clipboard. `paste_delay_ms` is only visible for `paste`: the UI accepts 50–5000 ms, with a default of 150 ms. **Type** injects Unicode without using the clipboard. Both send input to the app receiving keyboard input.
- **Insert date and time** uses the local system clock and the chosen output method. Formats include ISO date, Chinese date, US date, time and date with time. A custom pattern accepts `YYYY`, `MM`, `DD`, `HH`, `mm` and `ss` (case sensitive). Other characters are literal; single quotes protect literal text and `''` inserts a quote. For example, `YYYY-MM-DD HH:mm:ss` gives a timestamp. Unclosed quotes are rejected.
- **Copy selection as plain text** sends Ctrl+C / Command+C, waits up to 500 ms for a clipboard version change, then replaces the copied content with its text only. If copying does not complete or has no text, it reports a failure and keeps the clipboard contents. Select text and keep that app focused before using it.
- Layout actions use the same gesture target as other window actions: the window under the cursor when the gesture starts. Windows uses native window positioning; Mac uses Accessibility and the screen's usable area. Minimum window sizes and app restrictions can prevent an exact half-screen layout. Exit Mac native fullscreen first. **Move to next display** cycles through screens in a stable order, preserves relative placement and maximization, and does nothing with one screen.
- **Turn off display** lets input wake the displays again. **Sleep** requests normal system sleep and can be denied by the account or system policy. Failed native actions write one log line and show a brief on-screen message. **Pause / resume gestures** uses the same pause state as the tray and hotkey; use either of those to resume when gestures are paused. **Open settings** uses the regular settings window.

## Screenshot, recognize text and pin to screen

All four actions are available on Windows and macOS 14 or later. “Screenshot and annotate” freezes the whole screen; after you select an area or click a window you can annotate, pick colors, then copy or save as PNG. “Screenshot to text” reads the text in an area, and “Screenshot to AI model” sends the screenshot to the model you set up to explain, summarize, translate or extract a table. All of them can use the area you draw with a gesture: draw a circle or box, and its bounding box becomes the selection when you release. If the area is too small, you select one yourself instead. “Screenshot to text” also offers “Adjust first”, and each of the four can be set to always let you select. “Screenshot and pin to screen” by default pins the area drawn by the gesture in place, without opening the screenshot view; if the area is too small or the trigger draws no trail, you select one yourself and it is pinned when you release the mouse.

**Linux** · [Screenshot and annotate](actions.md) · `kde-spectacle` + `kdialog` — Images are copied as PNG. WASD adjusts the color sample point. Ctrl+T reads and copies text locally from the annotated image; text hidden by annotations is not recognized.

**Windows · macOS 14+ · Linux** · Controls in the screenshot screen:

| To do this | Do this |
|---|---|
| Select | Drag to select, or click to pick the window under the mouse; drag an edge or corner to adjust, and use the arrow keys to nudge (hold Ctrl to expand, hold Shift to shrink); Ctrl+A selects the current display, R restores the last selection; WASD moves the cursor by 1 pixel. Once you have drawn annotations you can no longer drag or nudge the selection, so adjust it before annotating; Ctrl+A or R still replaces the selection and discards the annotations |
| Annotate | Pick Rectangle, Ellipse, Arrow, Pen, Highlighter, Text, Mosaic or Blur on the toolbar; hold Shift to draw a square, a circle or an arrow at 45° steps; scroll to change thickness and pick a color in the panel |
| Edit annotations | With no tool selected, click a rectangle, ellipse or arrow to select it, then drag it, drag the handles to resize, change its color and thickness, or press Delete to remove it; with the Text tool, click existing text to keep editing it, or hold and drag to move it |
| Undo, redo | Ctrl+Z, Ctrl+Y |
| Copy | Enter, Ctrl+C or double-click the selection; the clipboard receives both a bitmap and PNG. When the screen was opened by the “Screenshot to text” action, these keys recognize text instead |
| Save | Ctrl+S saves as; Ctrl+Shift+S quick-saves to the folder set in the action, or “Pictures\Mousetroke” when it is empty |
| Recognize text | Ctrl+T or “Recognize text” on the toolbar |
| Pin to screen | (Windows · macOS 14+) F3 or the pin on the toolbar |
| Pick a color | The magnifier shows automatically while selecting; press Alt to show or hide it while annotating; C copies the color under the mouse, Shift switches between hexadecimal and RGB |
| Exit | Esc; right-click steps back one level at a time: drop what you are drawing, deselect, put the tool down, cancel the selection, and finally exit |

**Windows** · Engines for “Recognize text”:

- **Automatic**: uses WeChat when the OCR component of the local WeChat is available, and falls back to the engine built into Windows if WeChat recognition fails.
- **Built into Windows**: uses the system’s text recognition, which needs the matching language installed. If it is missing, add a language in Windows Settings under “Time & language > Language & region”.
- **WeChat**: calls the OCR component of the WeChat 4.x installed on this computer. First use “Extract text” on an image in WeChat once to download the component. Mousetroke does not ship any WeChat files; after a WeChat update it may stop working for a while, and then “Automatic” falls back to the engine built into Windows.
- **AI model**: sends the screenshot to the service you set up. Nothing is uploaded unless you choose it; “Automatic” never uses it. The image is compressed first, and if you selected the area yourself, the annotated picture is sent.

By default the result appears in a small panel next to the selection, where you can select text, copy, translate or search. With “After reading” set to “Copy right away”, it goes straight to the clipboard without a panel; text actions you created before this version still copy right away. When the engine is “AI model” and the model can translate, it is used first and the translation stays in the panel; otherwise the chosen translation service opens in the browser. When you add annotations, WeChat and Windows read the annotated image. Text hidden by annotations is not recognized. If no text is found or the engine is unavailable, the clipboard is left unchanged and only a notification appears. Neither the image nor the recognized text is written to the log.

On Mac, Automatic and WeChat use built-in recognition. AI recognition and requests share provider settings and store the API key in macOS Keychain. Choosing AI sends the cropped screenshot to that service. Search and web translation send text to the selected website. Recognition requires Screen Recording access, because recognizing text starts with a picture of the screen. macOS asks the first time you use it. Once you allow it, just circle the text again; no restart is needed. Without access, nothing is captured or read. When you select the area yourself, press Return, double-click or click “Recognize text” to start; nudge with the arrow keys (hold ⌥ to expand, hold ⇧ to shrink), press ⌘A for the whole display and Esc to exit. On Mac, press ⌘C to copy a pinned image. Hold ⌘ while scrolling or use the slider in the context menu to adjust opacity. If F3 opens Mission Control, press Fn+F3.

A pinned image stays where the screenshot was and remains after the screenshot screen closes; you can pin several at once. Drag to move, drag an edge or corner or scroll to zoom, Ctrl+scroll to change opacity, double-click or press Esc to close, Ctrl+C to copy; the right-click menu also offers Save as…, Recognize text and Actual size. To show only part of the image, hold Shift while dragging an edge or corner, or choose Adjust visible area in the right-click menu and then drag; press Enter or Esc or click outside the image to finish. The original is kept: drag outward to bring it back, or choose Show full image in the right-click menu. Copy, Save as… and Recognize text use only the visible part.

### Screenshot to AI model

- **Setup**: the first time, choose a provider and model, enter the API key, and test to save. “Screenshot to AI model” and text recognition by AI model share this setup. The key is stored encrypted on this PC and is never included in exported or synced settings.
- **What to do**: choose explain, summarize, translate, extract a table or solve, or put it in your own words under “Instructions”.
- The Mac panel renders Markdown. Copy puts the original response on the clipboard.
- **Windows** · **Result**: the panel shows a thumbnail of the screenshot, then the answer. Click the thumbnail to enlarge it in the panel; click again or press Esc to shrink it. Markdown is shown formatted, and **Copy** gives you the model’s original text; only a table is copied in a form you can paste into Excel. Not happy with it? Click **Regenerate**, or type an extra request first. Browse earlier results with **‹ 2/3 ›** in the top right corner; they are gone once you close the panel. Drag the panel by any empty area, and it stays where you put it.
- **Image**: compressed automatically before sending, at most 2560 pixels on the long side. It is sent as soon as you finish selecting; there is no step for annotating or blurring, so keep sensitive content out of the selection.
- **Where it goes**: the screenshot and your request go directly to the provider or address you set up, not through a Mousetroke server. With a service on this PC, such as Ollama, the screenshot goes only to that service; if you pick a cloud model there, the service passes it on. Cost and data use follow the provider’s terms, so check them before sending anything sensitive.

## Catalogue

The tables below are generated from the registry and include all 118 entries. ✓ means implemented on that platform; availability still depends on the app, hardware and required permissions.

<!-- action-library:generated:start -->

### Browser

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Back<br>`browser.back` | Works in web browsers. | — | ✓ | ✓ |
| Forward<br>`browser.forward` | Works in web browsers. | — | ✓ | ✓ |
| Refresh<br>`browser.reload` | Works in web browsers. | — | ✓ | ✓ |
| Reload without cache<br>`browser.hard_reload` | Works in web browsers. | — | ✓ | ✓ |
| New tab<br>`browser.new_tab` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Close tab<br>`browser.close_tab` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Reopen closed tab<br>`browser.reopen_tab` | Works in web browsers. | — | ✓ | ✓ |
| Previous tab<br>`browser.prev_tab` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Next tab<br>`browser.next_tab` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| New window<br>`browser.new_window` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| New private window<br>`browser.private_window` | Chrome, Edge and Safari; Firefox uses a different shortcut. | — | ✓ | ✓ |
| Focus address bar<br>`browser.address_bar` | Works in web browsers. | — | ✓ | ✓ |
| Find on page<br>`browser.find` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Bookmark this page<br>`browser.bookmark` | Works in web browsers. | — | ✓ | ✓ |
| Zoom in<br>`view.zoom_in` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Zoom out<br>`view.zoom_out` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Reset zoom<br>`view.zoom_reset` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |

### Edit

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Scroll to top<br>`view.top` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Scroll to bottom<br>`view.bottom` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Page up<br>`view.page_up` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Page down<br>`view.page_down` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Copy<br>`edit.copy` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Cut<br>`edit.cut` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Paste<br>`edit.paste` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Paste &amp; Enter<br>`edit.paste_enter` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Paste as plain text<br>`edit.paste_plain` | Apps with plain-text paste; shortcuts vary by app. | — | ✓ | ✓ |
| Select all<br>`edit.select_all` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Undo<br>`edit.undo` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Redo<br>`edit.redo` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Save<br>`edit.save` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Enter<br>`key.enter` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Backspace<br>`key.backspace` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Delete<br>`key.delete` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Cancel (Esc)<br>`key.escape` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |
| Fullscreen<br>`view.fullscreen` | Browsers, editors and other apps that support this shortcut. | — | ✓ | ✓ |

### Text

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Insert text<br>`text.type` | Text fields in apps; pastes and restores the clipboard by default. | Text (`text`): required<br>Input method (`method`): Paste and restore clipboard (`paste`) / Type characters (`type`); default Paste and restore clipboard<br>Wait after paste (ms) (`paste_delay_ms`): default `150`; only when Input method is Paste and restore clipboard | ✓ | ✓ |
| Insert date and time<br>`text.datetime` | Text fields in apps; uses local date and time. | Date and time format (`format`): 2026-10-24 (`date_iso`) / 2026年10月24日 (`date_local`) / 10/24/2026 (`date_us`) / 14:30 (`time`) / 2026-10-24 14:30 (`datetime`) / Custom (`custom`); default 2026-10-24<br>Custom format (`custom_format`): default `YYYY-MM-DD`; only when Date and time format is Custom<br>Input method (`method`): Paste and restore clipboard (`paste`) / Type characters (`type`); default Paste and restore clipboard<br>Wait after paste (ms) (`paste_delay_ms`): default `150`; only when Input method is Paste and restore clipboard | ✓ | ✓ |
| Web search<br>`text.search` | Uses the default browser; first select text in the current app. If the selection is a URL, it opens directly. | Search engine (`engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`) / Custom (`custom`); Baidu for Simplified Chinese UI; Google otherwise<br>Custom URL (`url`): default `https://www.google.com/search?q=%MS_SELECTED_TEXT%`; only when Search engine is Custom | ✓ | ✓ |
| Translate selected text<br>`text.translate` | Uses the default browser; first select text in the current app. | Translation service (`service`): Google Translate (`google`) / DeepL (`deepl`) / Bing Translator (`bing`); default Google Translate<br>Target language (`target_language`): Follow UI language (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); default Follow UI language | ✓ | ✓ |
| Open selected URL<br>`text.open_selected_url` | Uses the default browser; first select text in the current app. | — | ✓ | ✓ |
| Copy selection as plain text<br>`text.copy_plain` | Apps that can copy text; removes clipboard formatting. | — | ✓ | ✓ |

### Window

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Minimize<br>`window.minimize` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Maximize / restore<br>`window.toggle_maximize` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Maximize<br>`window.maximize` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Restore<br>`window.restore` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Close window<br>`window.close` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Quit app<br>`app.quit` | Applies to the gesture target window. | — | ✓ | ✓ |
| Kill process<br>`app.kill` | Force-quits the target app; unsaved work will be lost. | — | ✓ | ✓ |
| Always on top<br>`window.toggle_topmost` | Toggle always on top for the gesture target window. | — | ✓ | Keeping other apps on top is unavailable on macOS |
| Snap to left half<br>`window.snap_left` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Snap to right half<br>`window.snap_right` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Center window<br>`window.center` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Move to next display<br>`window.next_monitor` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Move to previous display<br>`window.prev_monitor` | Applies to the gesture target window. | — | ✓ | ✓<br>Requires Accessibility permission. |
| Hide current app<br>`app.hide` | Hide the current application. | — | This action is only supported on macOS. | ✓ |

### Desktop & System

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Switch app<br>`desktop.switch_app` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Task View / Mission Control<br>`desktop.task_view` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Show desktop<br>`desktop.show` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Previous desktop<br>`desktop.prev` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Next desktop<br>`desktop.next` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Start menu / Spotlight<br>`desktop.launcher` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Open file manager<br>`desktop.files` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Clipboard history<br>`desktop.clipboard_history` | Open system clipboard history. | — | ✓ | This action is not available yet. |
| Emoji and symbols<br>`desktop.emoji` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Notification center<br>`desktop.notifications` | Open Notification Center. | — | ✓ | This action is only supported on Windows. |
| Lock screen<br>`system.lock` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Task Manager / Activity Monitor<br>`system.task_manager` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Force Quit dialog<br>`system.force_quit_dialog` | Open the Force Quit Applications dialog. | — | This action is only supported on macOS. | ✓ |
| System settings<br>`system.settings` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Calculator<br>`system.calculator` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Turn off display<br>`system.display_off` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |
| Sleep<br>`system.sleep` | System action; some behavior depends on system shortcut settings. | — | ✓ | ✓ |

### Screenshots

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Screenshot and annotate<br>`capture.snip` | Select an area or window, draw on it, blur parts or pick colors, then copy or save it. | Area to capture (`selection`): Select an area (`snip_manual`) / Gesture area (`snip_gesture`); default Select an area<br>After capturing (`result`): Annotate (`snip_edit`) / Copy right away (`snip_copy`); default Annotate<br>Quick save folder (`folder`): optional; only when After capturing is Annotate | ✓ | ✓<br>Screen Recording lets Mousetroke capture the selected area. Built-in recognition runs locally. Only AI actions send the cropped image to your configured service. No restart is needed. |
| Screenshot and pin to screen<br>`capture.pin` | Keeps the captured image on top of other windows so you can refer to it. | Area to capture (`selection`): Gesture area (`pin_gesture`) / Select an area (`snip_manual`); default Gesture area | ✓ | ✓<br>Screen Recording lets Mousetroke capture the selected area. Built-in recognition runs locally. Only AI actions send the cropped image to your configured service. No restart is needed. |
| Screenshot to text<br>`capture.ocr` | Reads the text in images and videos so you can copy, translate or search it. | Area to read (`selection`): Gesture area (`ocr_gesture`) / Adjust first (`snip_gesture`) / Select an area (`snip_manual`); default Gesture area<br>After reading (`result`): Show a panel (`ocr_panel`) / Copy right away (`ocr_copy`); default Show a panel<br>OCR engine (`engine`): Automatic (`ocr_auto`) / WeChat (`ocr_wechat`) / Built into Windows (`ocr_system`) / AI model (`ocr_llm`); default Automatic<br>Translation service (`service`): Google Translate (`google`) / DeepL (`deepl`) / Bing Translator (`bing`); default Google Translate; only when After reading is Show a panel<br>Target language (`target_language`): Follow UI language (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); default Follow UI language; only when After reading is Show a panel<br>Search engine (`search_engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`); Baidu for Simplified Chinese UI; Google otherwise; only when After reading is Show a panel | ✓ | ✓<br>Requires Screen Recording access, because recognizing text starts with a picture of the screen. macOS asks the first time you use it. Once you allow it, just circle the text again; no restart is needed. Without access, nothing is captured or read. |
| Screenshot to AI model<br>`capture.llm` | Have an AI model explain, summarize, translate or extract a table. | What to do (`task`): Explain (`llm_explain`) / Summarize (`llm_summarize`) / Translate (`llm_translate`) / Extract table (`llm_table`) / Solve (`llm_solve`); default Explain<br>Instructions (`prompt`): optional<br>Area to capture (`selection`): Gesture area (`snip_gesture`) / Select an area (`snip_manual`); default Gesture area<br>When done (`result`): Show a panel (`ocr_panel`) / Copy right away (`ocr_copy`); default Show a panel | ✓ | ✓<br>Requires Screen Recording access, because recognizing text starts with a picture of the screen. macOS asks the first time you use it. Once you allow it, just circle the text again; no restart is needed. Without access, nothing is captured or read. |
| System screenshot<br>`capture.region` | Select an area with the system’s screenshot tool. | — | ✓ | ✓ |
| System full-screen screenshot<br>`capture.screen` | Saves the whole screen as an image, with nothing to select. | — | ✓ | ✓ |
| Open the system screenshot tool<br>`capture.tool` | For delayed screenshots and screen recording. | — | ✓<br>Screen recording needs Windows 11. | ✓ |

### Media

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Play / pause<br>`media.play_pause` | System media keys; requires player support. | — | ✓ | ✓ |
| Previous track<br>`media.previous` | System media keys; requires player support. | — | ✓ | ✓ |
| Next track<br>`media.next` | System media keys; requires player support. | — | ✓ | ✓ |
| Volume up<br>`media.volume_up` | System media keys; requires player support. | Step per action (%) (`step`): default `2` | ✓ | ✓ |
| Volume down<br>`media.volume_down` | System media keys; requires player support. | Step per action (%) (`step`): default `2` | ✓ | ✓ |
| Mute<br>`media.mute` | System media keys; requires player support. | — | ✓ | ✓ |
| Set volume<br>`media.set_volume` | Sets the system output volume to a fixed level. | Volume (%) (`level`): default `50` | ✓ | ✓ |
| Brighter<br>`display.brightness_up` | System brightness control; depends on display and driver support. | Step per action (%) (`step`): default `10` | ✓ | ✓ |
| Darker<br>`display.brightness_down` | System brightness control; depends on display and driver support. | Step per action (%) (`step`): default `10` | ✓ | ✓ |
| Contrast up<br>`display.contrast_up` | Raises contrast on the display under the mouse; only works on external displays that support DDC/CI, not on laptop built-in screens. | Step per action (%) (`step`): default `10` | ✓ | This action is only supported on Windows. |
| Contrast down<br>`display.contrast_down` | Lowers contrast on the display under the mouse; only works on external displays that support DDC/CI, not on laptop built-in screens. | Step per action (%) (`step`): default `10` | ✓ | This action is only supported on Windows. |
| App volume up<br>`media.app_volume_up` | Raises the volume of a single app (its entry in the volume mixer) without changing the system volume. Can act on the app the gesture is on, or on a specific app playing in the background. | Which app (`target`): App the gesture acts on (`current_app`) / Chosen app (`chosen_app`); default App the gesture acts on<br>App (`app`): required; only when Which app is Chosen app<br>Step per action (%) (`step`): default `10` | ✓ | This action is not available yet. |
| App volume down<br>`media.app_volume_down` | Lowers the volume of a single app (its entry in the volume mixer) without changing the system volume. Can act on the app the gesture is on, or on a specific app playing in the background. | Which app (`target`): App the gesture acts on (`current_app`) / Chosen app (`chosen_app`); default App the gesture acts on<br>App (`app`): required; only when Which app is Chosen app<br>Step per action (%) (`step`): default `10` | ✓ | This action is not available yet. |
| Set app volume<br>`media.app_set_volume` | Sets a single app’s own volume to a fixed value without changing the system volume. | Which app (`target`): App the gesture acts on (`current_app`) / Chosen app (`chosen_app`); default App the gesture acts on<br>App (`app`): required; only when Which app is Chosen app<br>Volume (%) (`level`): default `50` | ✓ | This action is not available yet. |
| Toggle app mute<br>`media.app_mute` | Mutes a single app; run it again to unmute. Other apps are not affected. | Which app (`target`): App the gesture acts on (`current_app`) / Chosen app (`chosen_app`); default App the gesture acts on<br>App (`app`): required; only when Which app is Chosen app | ✓ | This action is only supported on Windows. |
| Microphone volume up<br>`media.mic_volume_up` | Raises the volume of the default recording device. | Step per action (%) (`step`): default `10` | ✓ | ✓ |
| Microphone volume down<br>`media.mic_volume_down` | Lowers the volume of the default recording device. | Step per action (%) (`step`): default `10` | ✓ | ✓ |
| Set microphone volume<br>`media.mic_set_volume` | Sets the volume of the default recording device to a fixed value. | Volume (%) (`level`): default `50` | ✓ | ✓ |
| Toggle microphone mute<br>`media.mic_mute` | Mutes the microphone; run it again to unmute. | Restore to when unmuting (%) (`restore`): default `50` | ✓<br>Windows uses the system microphone mute switch and doesn’t change the volume, so the restore value below isn’t used. | ✓<br>If the input device has its own mute switch, it is toggled and the volume is left unchanged. For devices without one, muting sets the input volume to 0 and remembers the previous volume, and unmuting restores it; if no volume was remembered (for example, Mousetroke was restarted), it restores to the value set below. |

### Open

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Open website<br>`open.website` | Opens the specified URL in the default browser. | URL (`url`): default `https://mousetroke.com/` | ✓ | ✓ |
| Open folder<br>`open.folder` | Opens the specified path with the system default app. | Path (`path`): required | ✓ | ✓ |
| Open file<br>`open.file` | Opens the specified path with the system default app. | Path (`path`): required | ✓ | ✓ |
| Open or switch to app<br>`open.app` | Opens the app, or activates its existing window. | App (`app`): required<br>Run as administrator (`elevate`): default `false`; Windows only; when on, always starts a new elevated instance instead of switching to an open window | ✓ | ✓ |

### Fun

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Fireworks<br>`fun.fireworks` | Sets off fireworks on the screen under the cursor, about 4 seconds. | — | ✓ | ✓ |
| Confetti<br>`fun.confetti` | Bursts of confetti from both bottom corners, about 4 seconds. | — | ✓ | ✓ |
| Throw a bomb<br>`fun.bomb` | Throws in a bomb that blows the screen apart, about 5 seconds. | — | ✓ | ✓<br>On Mac the screen isn’t captured, so the desktop itself doesn’t break apart or warp. |
| Money rain<br>`fun.money_rain` | Red envelopes and gold coins rain down, about 4 seconds. | — | ✓ | ✓ |
| Hearts<br>`fun.hearts` | A stream of hearts floats up from the cursor, about 4 seconds. | — | ✓ | ✓ |
| Black hole<br>`fun.black_hole` | A black hole at the cursor swallows the screen, then spits it back out, about 3 seconds. | — | ✓ | ✓<br>On Mac the screen isn’t captured, so the desktop itself doesn’t break apart or warp. |
| Snow<br>`fun.snow` | Snow drifts down the screen, about 10 seconds. | — | ✓ | ✓ |
| Cracked screen<br>`fun.crack` | The screen cracks at the cursor, then heals itself, about 3 seconds. | — | ✓ | ✓ |
| Meteor shower<br>`fun.meteors` | The screen dims and a few meteors streak across, about 5 seconds. | — | ✓ | ✓ |

### Mousetroke

| Action / ID | What it does / where it works | Parameters | Windows | Mac |
|---|---|---|---|---|
| Pause / resume gestures<br>`mousetroke.toggle_pause` | Pauses or resumes gesture recognition in Mousetroke. | — | ✓ | ✓ |
| Open settings<br>`mousetroke.settings` | Opens Mousetroke settings. | — | ✓ | ✓ |
| Show gesture list<br>`mousetroke.cheatsheet` | Lists the gestures for the current app at the cursor; pick one to run it. | — | ✓ | ✓ |
| Disable gestures in this app<br>`mousetroke.disable_here` | Stops all gestures in the app under the pointer. To undo it, find the app in settings and turn gestures back on. | — | ✓ | ✓ |
| Show/hide floating button<br>`mousetroke.floater_toggle` | Shows or hides the Labs floating button. Hiding is temporary; it comes back after a restart. | — | ✓ | This action is only supported on Windows. |
| Show floating button<br>`mousetroke.floater_show` | Shows the Labs floating button. | — | ✓ | This action is only supported on Windows. |
| Hide floating button<br>`mousetroke.floater_hide` | Temporarily hides the Labs floating button; it comes back after a restart. | — | ✓ | This action is only supported on Windows. |

<!-- action-library:generated:end -->

To refresh all ten catalogues after changing the registry or translations, set `UPDATE_ACTION_DOCS=1` and run `cargo test -p mousetroke-core --test action_docs`. Run the same command without that variable to check that the committed tables are current.
