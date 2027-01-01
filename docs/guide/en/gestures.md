---
title: "Mouse gestures"
description: "Record mouse strokes and shapes, combine buttons, wheel and keyboard keys, and tune gesture recognition."
order: 3
---

# Mouse gestures

**Linux** — Hold Ctrl, Shift or Alt before pressing the right, middle or side button. Release the modifier after the gesture to send shortcuts. The left button works with other mouse buttons or the wheel, but not with keyboard keys.

## Record a directional stroke

Open **All apps → Mouse gestures → New gesture**. Name it, then choose **How it starts**: **Hold down the right button**, **Hold down the middle button**, **Hold down the side button 1** or **Hold down the side button 2**. Side buttons correspond to X1 and X2.

In the drawing area, hold the left or right button, draw and release. The recording canvas accepts either button independently of the trigger you selected. Straight segments become a directional stroke, such as `←` or `↓→`; redraw to replace it. Click **Choose action**, search or browse the [action library](action-library.md), then select a preset and fill any parameters. Record a custom shortcut with **Send a shortcut…** at the top of the picker, and use **Advanced** for commands, Lua or menus; see [Actions](actions.md). Try the gesture outside settings with its actual trigger button.

## Record a shape

Curves such as C, O or S are shape gestures. The recorder detects a line or shape automatically. If necessary, click **Use as a shape** or **Use as a line** after drawing, or choose **+ Add a step → Draw a shape**.

Draw the same shape 2–3 times, keeping the same starting point and direction. Release after each sample. At least one valid sample is needed to save; the recorder holds up to five samples and can remove individual samples. Watch its consistency and conflict messages. Shape gestures run when you release the trigger button.

## Add buttons, wheel or keys

Under **Then**, click **+ Add a step**. You can add **Draw a stroke**, **Draw a shape**, a mouse button under **Click a mouse button**, **Up** / **Down** under **Scroll the wheel**, or **Hold a keyboard key**. The last option records the keyboard key you press.

For example, start with the right button and add a left click, or add wheel-up to run a volume action repeatedly while holding the trigger. Steps are ordered: perform them in the displayed order while retaining the trigger button. Remove a step with its × button.

Under **Hold modifiers**, tick Ctrl, Shift or Alt (and ⌘ on Mac) to use them together with the trigger button. On Linux, hold the modifiers first. On Windows and macOS, you can also press them after the trigger button; a modifier plus a plain click of the trigger button works too (for example **Shift + right-click**). Left and right modifier keys count as the same key. In the gesture list, these gestures are described starting with the modifier and show it as a small badge on the icon. When no gesture uses the modifier you hold, gestures without it are recognized as usual.

### Hold left button + keys or mouse buttons

When **How it starts** is **Hold down the left button**, you can add keyboard keys, or the right, middle or side buttons from **Click a mouse button**: one step (such as `B`) or a sequence (such as `E` then `W`, or `1` twice). Hold the left button, press the keys, and release the button to run the action. Once you press a key that continues a gesture, a hint at the bottom of the screen shows the keys so far, or the gesture’s name once only one gesture remains and all its keys have been pressed. If you then press a key that cannot continue any gesture, this attempt is cancelled and releasing the left button does nothing. Normal left-clicking, dragging and text selection are unaffected: while the left button is held, only keys that continue a gesture are intercepted, and Ctrl, Shift, Alt and Win never are. If you do not press the first keyboard key within 3 seconds of pressing the left button, no keyboard keys are intercepted for that hold (mouse buttons are not affected by this limit). This suits keeping your left hand on the keyboard, for example, drag to select text, keep holding the left button, press `B`, then release it to search the selection with Bing. You can also use only the mouse: bind **Hold down the left button + click the right button** to copy, then drag to select text, keep holding the left button, click the right button and release; the selection is copied and no context menu appears.

If you press keys or click mouse buttons without moving after pressing the left button, the app receives a left click on release, so holding on a link or button clicks it. For actions unrelated to the selection, such as closing a tab or scrolling to the top, **Hold down the right button + click the left button** is a better fit: that left click is never passed to the app.

When you release the left button, Mousetroke passes the release to the app first and then runs the action, so actions such as select all or rename aren't undone by that click. Actions that use the selected text (such as searching or translating the selection, or a URL or command containing `%MS_SELECTED_TEXT%`) read the text before the release, and an action that only copies or cuts (Ctrl+C or Ctrl+X on Windows, ⌘C or ⌘X on Mac) also runs before the release. If the action is a Lua script, a menu, or a copy combined with other keys, holding still on text that is already selected may lose the selection; use one of the actions above instead.

You can also add a single wheel step (Up or Down under **Scroll the wheel**), for uses such as holding the left button to adjust the volume: press the left button, keep the mouse still and scroll, and the action runs once per notch, as many times as you scroll. If you moved after pressing (for example, scrolling while drag-selecting text), or a notch already went to the app during this hold, the wheel goes to the app as usual. The wheel must be the only step and can't be combined with keys. The left press and release still reach the app, so releasing still clicks where you pressed; holding over an empty area or the desktop is safest.


For directional gestures, **Run as soon as recognized** runs without waiting for release. Wheel gestures always run on every notch and don’t need it. Shapes always wait for release. **Don’t show the gesture name while drawing** hides the name for that binding.

## Recognition and appearance

Under **Preferences → Recognition**:

| Setting | Effect |
|---|---|
| Hold-still time before treating it as a click | Default 500 ms; slider 150–1500 ms. Hold without movement for this long to pass through a normal click/drag. |
| Pause mid-gesture before it cancels | Default 10 s; slider 1–10 s. Once the trail appears, holding still for this long cancels the gesture, just like pressing Esc while drawing: no action runs and no context menu appears on release. Moving the mouse, scrolling or pressing another button or key restarts the timer; slight hand jitter doesn’t count as movement. Side button long presses, and holds that have already run a wheel action, are not canceled. |
| Stroke sensitivity | Default 30 px; slider 10–80 px. Smaller values recognize shorter strokes but make accidental gestures easier. |

Under **Appearance**, **Interface theme** (System, Light or Dark) affects only the settings window and applies immediately. **Feedback while drawing** is a live preview with three tabs at the top, **Trail**, **Direction arrows** and **Gesture name**; the toolbar at the bottom holds the switch and options for the current tab. The three switches are independent. For example, turn off only the arrows to see just the trail while drawing, with the name shown once a gesture matches; **Gesture name** also controls the **Unrecognized** hint when nothing matches. Click − or + to change a number, or type it. The trail has width, color, opacity, **Glow** (not on Mac, on by default; turn it off for a plain line at the width you set), **Fade out when done** and **Gray until recognized** (off by default; turn it on to show the trail in gray while it doesn’t match a gesture). With **Gesture name** on, the trail disappears right away on release instead of fading. Arrows and gesture name share size (16–96 px, default 24 px; can be increased on high-resolution screens), color and opacity. Display time (0.3–3 s, default 0.6 s: how long the gesture name and the “unrecognized” hint stay after a gesture) is set in the **Gesture name** tab. The trail and the prompt text each have one color and opacity; unless you turn on **Gray until recognized**, they do not change color when a gesture is recognized. **Background** is the color behind the text; set its opacity to 0% for no background. Below 50%, the text gets an outline so it stays readable. Turn off **Text outline** next to it if you don’t want that; at 50% or more the switch is grayed out and has no effect. Size, text color and background also apply to other messages, such as the one shown after copying. The trail can also change color along its path: pick **Rainbow** or **Two colors** in its color list, and the colors repeat with the distance drawn; pick a plain color to go back. Last is **Throw a bomb at scribbles (easter egg)**, on by default: when a gesture gets too long and is canceled, a bomb lands at the cursor, at most once every 30 seconds and never in full-screen apps. There is no shape-recognition threshold slider here.

## Find, copy and turn off

Press **Ctrl+F** on Windows or **⌘+F** on Mac to search the current list by name, pattern or action. Use **Mouse gestures** / **Screen edges** and the button/position filters; **Off** shows disabled entries.

Use **Sort** at the top right of the list to show gestures in manual order, recently added first, by name, by drawing, or most used first. Only manual order changes the order in the configuration: drag a gesture to move it, or select it and press Alt+↑/↓ (⌥+↑/↓ on Mac); you can undo the change. Clear the search first; the order can’t be changed while searching. The other options only change what you see, and sorting by drawing keeps gestures that start the same way together. Usage counts come from this computer’s statistics. The choice is remembered on this computer for all apps.

A single click only selects a gesture in the list. Double-click it, press Enter, or click the ✎ button at the right of the row to open the editor. While the editor is open, clicking another gesture switches to it. The right side of each row shows what the action actually does, such as the website domain, search engine or folder name; hover to see the full value. Search matches this text too.

Right-click a gesture in the list and choose **Duplicate**, or select it and press Ctrl+D / ⌘+D. **Copy to / Move to…** in the right-click menu puts a gesture into other apps; see [per-app overrides](per-app.md). Give the copy a different pattern: identical drawings in one scope conflict, so do not rely on their list order to choose an action. Use the editor's **On** / **Off** switch or Space on a selected list row to disable it without deleting it. Disabled bindings no longer reserve their trigger by themselves. **Rename** in the right-click menu, or F2 on a selected gesture, renames it right in the list.

Next: [gesture library](gesture-library.md), [screen edges](screen-edges.md), [per-app overrides](per-app.md), [send-keys syntax](key-sequences.md).
