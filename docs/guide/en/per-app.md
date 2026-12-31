---
title: "Per-app rules"
description: "Add apps, app groups, override global gestures, exclude apps, and configure global fullscreen pause with per-app exceptions."
order: 6
---

# Per-app rules

## Add an application

Click **Add app…** in the sidebar. Choose **Set app-specific gestures** or **Turn off gestures in it**, then:

- Select an entry under **Running**.
- Click **Pick a window**, then click the application's window; Esc or right-click cancels.
- Use **Browse…** to choose the application.
- Drop an application or its shortcut into the settings window. Mac accepts `.app` bundles and executable files; its scopes use bundle IDs when available.

Windows rules can match an executable name or full path, case-insensitively. Mac app identities usually look like `com.apple.Safari`. Use the picker rather than guessing the identity. The app scope appears in the sidebar and can have its own mouse gestures and screen edges.

## App-specific and global gestures

**All apps** contains global gestures. An app-specific gesture takes priority over the corresponding global gesture. With **Also use global gestures** turned on, global bindings remain available when the app's bindings do not match. Turn it off to use only that app's gestures.

For example, add a browser, create a right-button `↓→` gesture and assign a different action there. Other apps keep the global `↓→` action. To copy an existing setup, use [Duplicate](gestures.md#find-copy-and-turn-off) within its scope and edit the binding. To record a drawing once and give it a different action in each app, use the [gesture library](gesture-library.md).

The gesture editor shows where the binding is stored. Right-click the gesture in the list and choose **Copy to / Move to…**, select destination apps, then click **Copy** or **Move**. You can target several added apps at once or add an app from the dialog. Copies have independent settings; moving removes the binding from its original scope. If a destination already has the same drawing, choose whether to skip or replace it. The whole operation can be undone from the toast. A binding copied into an app with gestures turned off is retained but will not run until gestures are enabled there.

## Desktop

**Desktop** in the sidebar holds gestures drawn on an empty part of the desktop. It works like an app scope: give it its own gestures, choose **Also use global gestures**, or turn off **Use gestures**. On Windows, it uses the global gestures and screen edges by default, plus two desktop gestures: the **New tab** drawing creates a new folder, and holding the right button while clicking the left button renames the selected icon.

On the desktop, closing, minimizing, maximizing or pinning a window, quitting an app and force-quitting an app are skipped, so they cannot open the shutdown dialog or end File Explorer.

Settings carried over from an earlier version have no **Desktop**, and neither do settings where you removed it: choose **Desktop** at the top of the **Add app…** list, or use **Pick a window** and click the desktop. On Windows, adding it brings the two built-in gestures. With **Also use global gestures** turned off, the inherited global screen edges stop responding on the desktop; screen edges set in **Desktop** itself still work.

On Mac, **Desktop** can be added both ways and starts empty; until you add it, gestures drawn there apply to the frontmost app. Once added, they work on empty desktop space and on icons, and desktop widgets keep their own right-click menu; Finder windows still count as Finder. A **Desktop** synced from Windows works on Mac too, but its two built-in gestures send Windows keys; on Mac, change them to `#+n` (new folder) and `{ENTER}` (rename). Keystrokes from desktop gestures act where the gesture started. Starting on an icon that is not selected selects it first. Starting on a selected icon or an empty spot sends the keys right away if the desktop has focus, and keeps the selection, including several icons. If the desktop does not have focus, for example because you are using a Finder window, Mousetroke first clicks the desktop once where the gesture started and puts the pointer back: an empty spot keeps the selection, an icon becomes the only one selected. If a modifier key or mouse button is held, the starting point is covered, you press a key or mouse button in the meantime, or the desktop is not ready within 1 second, nothing is sent and you see “Click the desktop first, then draw the gesture again”. Key sequences with only mouse clicks or scrolling do not need desktop focus and run directly. The automatic click was tested on macOS 27; if it does not work on an earlier version, you see the same message.

On Linux, **Desktop** can only be added from the **Add app…** list; it starts empty and has no screen edges.

## App groups

Put a kind of app into one group and the gestures in the group apply to every app in it, so you do not have to set them up app by app. Click **Group** at the top of the sidebar to create one: start from the suggested **Browsers**, **Code editors**, **Office** and **Chat** (only apps detected on this computer are listed; you can add or remove apps), or create an empty group. Name and icon can both be changed; the icon can be a built-in one or the icon of one of the group's apps. A fresh install (first run, no config file yet) comes only with the groups that have at least one app detected on this computer; without any office app, for example, there is no **Office** group. They have no gestures in them, so behavior is the same as without groups, and each keeps the full list of suggested apps, so a similar app you install later joins automatically. In the new-group dialog, the built-in ones are listed under **Suggested groups**: suggestions with no app detected on this computer are hidden, and ones you have already created are listed last (you can still create another).

A group page lets you add and remove its apps, set **Use gestures**, **Also use global gestures** and **In fullscreen**, and add gestures and trigger corners just as for an app. An app can belong to only one group: switch it under **Group** on the app page, or add it on a group page to move it from its old group. Groups in the sidebar expand to list their apps underneath, and each group row shows how many gestures it has. Apps without their own settings are listed too; open one to add gestures just for it. When adding an app you can also pick a group to put it in; adding an app from a group page puts it in that group by default.

You can also use your own image as a group icon: click **Upload Image…** in the icon picker (PNG, JPG, WebP, SVG or ICO), then drag and zoom to crop a square. The image is shrunk to a small icon and stored in the config file, so it travels with exported configs. In the sidebar, click a selected group to expand or collapse it. Right-click a group or app for a menu to add a gesture, rename, change the icon, add apps, move to a group, enable or disable, toggle **Also use global gestures**, or delete. Press F2 on a selected group or app to rename it right in the sidebar. You can also drag: drop an app on a group to move it in, outside any group to take it out, or between two apps to place it there; drag groups to reorder them. Apps are sorted by name until you drag them; after that your order is kept and new apps go to the end. The order only affects the sidebar. Press Esc to cancel a drag. Right-click an empty part of the list to add an app or create a group.

The matching order is app → group → **All apps**: the app's own gestures come first, then the group's, then the global ones. If an app turns off **Also use global gestures**, neither group nor global gestures are used; if a group turns off **Also use global gestures**, its apps use only their own gestures and the group's. If a group turns off **Use gestures**, apps in it without their own settings do not respond to gestures, while apps with their own settings follow those. **In fullscreen** follows the app's setting; when the app chooses Follow global, the group is consulted next.

Deleting a group also deletes the gestures in it, while the apps' own settings are kept. If the group has gestures you are asked to confirm first, with the affected apps listed. A deletion can be undone.

The first time a configuration containing groups is saved, the previous one is backed up as `config.v2.bak.json`. Versions 0.3.10 and earlier cannot read a configuration with groups, so do not downgrade after using groups; if you must go back, delete the groups first and then downgrade, or switch back to this backup.

## Turn gestures off in an app

Select the app in the sidebar and turn off **Use gestures**. This disables its own gestures, global gestures and screen-edge triggers. Right, middle and side buttons pass through normally. The stored bindings remain; turning **Use gestures** back on restores them. The trash-can button **Remove this app** at the top right of the app page removes the app-specific scope.

To leave just one button to an app, you don’t have to turn all gestures off. Under **Disabled mouse buttons** on the app or group page, select the right, middle or side buttons. For example, if your CAD app rotates the view with the middle button, disable that button and right-button gestures keep working. A disabled button goes straight to the app: gestures that start with it (global, group and the app’s own) and “screen edge + that button” never run. Gestures that start with another button, such as right + middle, are unaffected. Buttons disabled in a group apply to all its apps and can’t be re-enabled on an app page; apps with **Also use global gestures** turned off are unaffected.

This is useful for remote desktop, virtual machines, 3D modeling, design tools and game editors that use right/middle-button dragging. The picker’s **Suggested to turn off** list shows known apps from these categories that are detected on this computer, and can turn them all off at once.

On Windows, you can also type a program file name such as `photoshop.exe` in the picker’s search box; separate several names with commas or spaces to turn them all off at once. Matching uses the file name, ignores case, and works wherever the program is installed.

You can also give a gesture the **Disable gestures in this app** action: draw it in an app to turn gestures off there. Gestures can’t turn it back on in that app; reopen settings and turn **Use gestures** back on.

## Fullscreen and first run

By default, fullscreen auto-pause is enabled: the engine avoids starting gestures and edge triggers while the foreground app is detected as fullscreen. It covers fullscreen games, video and presentations; it is separate from the manual paused state. On Windows, detection checks a borderless window covering its monitor and excludes desktop/shell windows. Mac checks the foreground app's window against screen bounds. A fullscreen-looking app may therefore behave differently on the two platforms.

Turn off “Pause gestures in fullscreen” in Preferences to change the global default. Each app offers “Follow global”, “Keep enabled” and “Pause gestures” under “In fullscreen”; an explicit app choice takes priority. To keep global gestures working in fullscreen Chrome, add Chrome, keep global gesture inheritance enabled and choose “Keep enabled”. No app-specific gestures are needed. Manual pause and app exclusions still apply.

For a windowed game or remote desktop, add an explicit exclusion. To pause everywhere, use the [tray/menu-bar command or pause hotkey](getting-started.md#pause).

The first-run guide shows detected apps that commonly need their own mouse dragging. Checked entries are disabled when you finish. Review them before continuing. Mac's built-in configuration also includes disabled scopes for the suggested exclusion apps installed on this computer (apps that aren't installed are left out); these have no app-specific bindings. You can change exclusions later from the sidebar.

Next: [gesture library](gesture-library.md), [actions](actions.md), [configuration backup](config.md), [troubleshooting](troubleshooting.md).
