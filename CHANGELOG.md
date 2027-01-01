# Changelog

Each version lists its highlights in English, then in Chinese. The release page, the in-app update notes and the website changelog are all generated from this file.

## 0.4.18 — 2027-01-01

### English

- Popup menus look better and are easier to read. Items get icons automatically, or pick your own; you can add dividers, and items with no action are grayed out. On Windows and Linux you can also choose a style (**System** or **Light blue**) and a size in Preferences. Thanks to @eKnaiXgnaW. (#328)
- Popup menus are easier to edit: pick an action as soon as you add an item, drag items to reorder them, insert dividers in place and undo a deletion. A preview shows how the menu will look.
- To show website icons in popup menus, opening Preferences now requests them from the sites in your menus. Only the domain is used, not the full address. Those sites can see your IP address and the time of the request.
- The volume bar on a secondary monitor now looks closer to the Windows one and follows your light or dark mode and accent color (Windows). Thanks to @wj55. (#315)
- New on Mac (macOS 14 or later): **Screenshot to text**, **Screenshot to AI model**, **Screenshot and annotate** and **Screenshot and pin to screen**. They need Screen Recording permission. Text recognition runs on your Mac; a screenshot is sent out only when you choose an AI model.
- Preferences on Mac now shows the status of all system permissions in one place and helps you grant them.
- You can now set up separate gestures for the desktop on Mac.
- Key sequences and Lua scripts on Mac can now click the mouse and scroll.
- New on Linux: popup menus, **Show gesture list**, Lua scripts, volume control for a single app, and screen brightness.
- New on Linux: **Screenshot to text**, **Screenshot to AI model** and **Screenshot and annotate**. Text recognition on your computer uses Tesseract; if it’s missing, you’ll see the command to install it.
- Linux now supports screen corners (off by default) and holding Ctrl, Shift or Alt with the right, middle or side button.
- Linux now supports settings sync over WebDAV, tells you when a new version is out, and suggests Linux apps to turn gestures off in.
- Fixed **Disable gestures in this app** doing nothing when chosen from a popup menu (Windows and Mac).
- Fixed a canceled gesture at the screen edge still counting as an edge gesture after you moved away and released the button.
- Fixed holding still to cancel a gesture taking up to a second too long on Linux.

### 中文

- 弹出菜单更好看，也更容易看清。菜单项会自动配上图标，也可以自己换；可以加分隔线，没有设置动作的项会变灰。Windows 和 Linux 还能在偏好设置里选样式（“系统”或“淡蓝”）和大小。感谢 @eKnaiXgnaW。（#328）
- 编辑弹出菜单更方便：添加菜单项时直接选动作，可以拖动排序、就地插入分隔线，误删可以撤销，还能预览菜单的样子。
- 为了在弹出菜单里显示网站图标，打开设置时会向菜单里的网站请求图标。只用到域名，不含完整网址；这些网站能看到你的 IP 和请求时间。
- 在副屏调音量时，音量条更接近 Windows 自带的样子，并跟随系统的深浅色和主题色（Windows）。感谢 @wj55。（#315）
- Mac 新增“截图并识别文字”“截图并交给大模型”“截图并标注”“截图并钉在屏幕上”，需要 macOS 14 或更高版本和录屏权限。文字识别在本机完成，只有选择大模型时才会把截图发出去。
- Mac 的偏好设置会集中显示各项系统权限的状态，并引导你授权。
- Mac 可以为桌面单独设置手势。
- Mac 的按键序列和 Lua 脚本可以模拟鼠标点击和滚轮。
- Linux 新增弹出菜单、“显示手势列表”、Lua 脚本、单个程序的音量调节和屏幕亮度调节。
- Linux 新增“截图并识别文字”“截图并交给大模型”“截图并标注”。本机识别使用 Tesseract，没有安装时会提示安装命令。
- Linux 支持触发角（默认关闭），也支持按住 Ctrl、Shift 或 Alt 再用右键、中键或侧键做手势。
- Linux 支持用 WebDAV 同步配置，有新版本时会提醒，建议禁用的程序也换成了 Linux 上的程序。
- 修复从弹出菜单选择“在当前程序中禁用手势”没有反应的问题（Windows 和 Mac）。
- 修复在屏幕边缘取消手势后，移开再松开按键，仍被当成边缘手势的问题。
- 修复 Linux 上停住取消手势最多会晚 1 秒的问题。

## 0.4.17 — 2026-12-30

### English

- New **Screenshot to AI model** action (Windows): circle something on screen and have an AI model explain, summarize, translate, extract a table or solve it. Use your own provider and API key, or a model running on your computer.
- **Screenshot to text** (Windows) now opens a small panel where you can copy, translate or search the text. Gestures you already set up still copy it right away.
- Screenshot actions now have their own **Screenshots** category when you choose an action.
- Changing the volume with a gesture on a secondary monitor now shows a volume bar and percentage next to the gesture name (Windows). Thanks to @wj55. (#315)
- In-app updates on Windows now show download progress and can be canceled while downloading. Preferences reopens afterwards to confirm the new version. You’ll see this from the next update on.
- Clearer permission setup on Mac: an illustration, steps for your macOS version, and help if the permission doesn’t take effect.
- Fixed the desktop pet and **Keystrokes** slowing down web pages in Chrome and Edge (Windows). Pages may still slow down after you type if Keystrokes is set to show every letter.
- Fixed a window appearing to stay on top after you turn off **Always on top** (Windows). A message now shows whether it is on or off. Thanks to @gudianxingkongmeng. (#297)
- An extra closing parenthesis in a key sequence now shows an error instead of silently dropping everything after it. A saved sequence with this mistake no longer runs until you fix it. Thanks to @mecl666. (#310)
- Fixed the gesture name staying on screen after an edge gesture while the pointer rests on the edge.

### 中文

- 新动作“截图并交给大模型”（Windows）：圈出屏幕上的内容，让大模型解释、总结、翻译、提取表格或解题。用你自己的服务商和密钥，也可以用本机模型。
- “截图并识别文字”（Windows）会弹出小面板，可以复制、翻译或搜索。以前设好的手势仍然直接复制。
- 选择动作时，截图动作单独归到“截图”一类。
- 在副屏用手势调音量时，手势名旁边会显示音量条和百分比（Windows）。感谢 @wj55。（#315）
- Windows 应用内更新会显示下载进度，下载时可以取消；完成后自动打开设置窗口，提示已更新。从下一次更新开始能看到。
- Mac 首次授权的引导更清楚：有示意图，按系统版本显示步骤，没有生效时会提示怎么处理。
- 修复开着桌宠或“按键显示”时，Chrome、Edge 里的网页变慢的问题（Windows）。“按键显示”设为“逐个字母”时，打字后网页仍可能变慢。
- 修复取消“窗口置顶”后，窗口看起来仍在最前面的问题（Windows）。现在会提示“已置顶”或“已取消置顶”。感谢 @gudianxingkongmeng。（#297）
- 按键序列多写了右括号时会提示错误，不再悄悄丢掉后面的动作。以前存下的这种写法，改正之前不会执行。感谢 @mecl666。（#310）
- 修复边缘手势执行后，鼠标停在屏幕边上时手势名一直不消失的问题。

## 0.4.16 — 2026-12-28

### English

- Holding still for 10 seconds mid-gesture now cancels it, just like pressing Esc. Change the time (1–10 seconds) with **Pause mid-gesture before it cancels** in Preferences. Thanks to @evoke322 and @AliSwitch. (#246, #284)
- Pinned screenshots (Windows): drag an edge to resize. To hide part of the image, right-click and choose **Adjust visible area**, or hold Shift while dragging an edge; **Show full image** brings it back. Thanks to @AliSwitch. (#284)
- In-app updates on Mac now show progress and can be canceled while downloading. Preferences reopens after the restart to confirm the new version. You’ll see this from the next update on.
- Fixed in-app updates on Mac failing on slow connections, or no longer working after one was interrupted. If updating to this version fails, download it from the website.
- Fixed memory use growing over time on Mac while the desktop pet or **Keystrokes** is on.
- Fixed closing Preferences on Linux sometimes causing a crash notification. It may still appear once if Preferences is open while you update to this version.

### 中文

- 手势画到一半停住 10 秒会自动取消，和按 Esc 一样。可以在偏好设置的“画到一半停住多久取消”里改成 1–10 秒。感谢 @evoke322 和 @AliSwitch。（#246、#284）
- 钉在屏幕上的截图（Windows）：拖边缘可以缩放。想隐藏一部分画面，可以右键选“调整显示范围”，或按住 Shift 拖边缘；“显示完整图片”可以恢复。感谢 @AliSwitch。（#284）
- Mac 应用内更新会显示进度，下载时可以取消；重启后自动打开设置窗口，提示已更新。从下一次更新开始能看到。
- 修复 Mac 应用内更新在网速慢时失败，以及中断一次后无法再更新的问题。如果更新到这个版本时失败，请从官网下载安装。
- 修复 Mac 开着桌宠或“按键显示”时，内存占用一直增长的问题。
- 修复 Linux 关闭设置窗口时可能弹出崩溃通知的问题。如果更新到这个版本时设置窗口开着，仍可能弹出一次。

## 0.4.15 — 2026-12-28

### English

- New **Rainbow** and **Two colors** trail colors under **Appearance → Trail**: the color changes along the line as you draw. The default is still a single color. Thanks to @meedfox. (#276)
- New **Disabled mouse buttons** on app and group pages: selected buttons go straight to the app and never start a gesture. For example, keep the middle button free for rotating the view in CAD. Thanks to @T-Zphxlf. (#290)
- In the **Show a menu** action, each menu item now shows an expand arrow and its current action, and newly added items open automatically. Thanks to @risk00. (#294)
- Fixed **Lock screen** doing nothing, and links and web searches possibly not opening while Mousetroke is running as administrator (Windows). Thanks to @HughRyu. (#291)
- Fixed Preferences sometimes opening behind other windows when opened with a gesture, and some minimized apps not being restored when you switch to them with a gesture (Windows). Thanks to @tangjyan. (#298)

### 中文

- “外观 → 轨迹”的颜色新增“彩虹”和“双色”，颜色会沿着画出的线条变化。默认仍是纯色。感谢 @meedfox。（#276）
- 程序页和分组页新增“禁用的鼠标键”：选中的键直接交给程序，不触发手势。例如可以把中键留给 CAD 旋转视图。感谢 @T-Zphxlf。（#290）
- “弹出菜单”动作的每个菜单项会显示展开箭头和当前动作，新添加的项自动展开。感谢 @risk00。（#294）
- 修复“锁屏”没有反应，以及以管理员身份运行时可能打不开链接和网页搜索的问题（Windows）。感谢 @HughRyu。（#291）
- 修复用手势打开设置时窗口有时被其他窗口挡住，以及用手势切换到某些已最小化的程序时没有还原的问题（Windows）。感谢 @tangjyan。（#298）

## 0.4.14 — 2026-12-27

### English

- New Linux trial version for Kubuntu 26.04 (Plasma 6.6 or later, Wayland, 64-bit), available as a deb package. It has fewer features than the Windows version. Once installed, any program run by users logged in at the computer can read the mouse and simulate mouse and keyboard input; removing the package revokes this. Thanks to @sigaccountXX. (#195)
- New **Screenshot and pin to screen** action (Windows): draw a gesture around an area and release, and the area is pinned in place. To select the area yourself, change **Initial selection**. Thanks to @2010wukong. (#284)
- If a mouse button has no available gestures in the current app, it now goes straight to the app: no trail is drawn, and right-dragging or scrolling while holding the right button works as usual. Thanks to @Ukiyo-E. (#283)
- Fixed Mousetroke sometimes moving ahead of apps such as Quicker while running, which stopped their right-button long press from working (Windows). Thanks to @tangjyan. (#273)

### 中文

- 新增 Linux 试用版，支持 Kubuntu 26.04（Plasma 6.6 或更高、Wayland、64 位），提供 deb 安装包，功能比 Windows 版少。安装后，在这台电脑上登录的用户运行的任何程序都能读取鼠标、模拟鼠标和键盘输入；卸载后撤销。感谢 @sigaccountXX。（#195）
- 新增动作“截图并钉在屏幕上”（Windows）：画完手势松开，圈出的范围就直接钉在原处。也可以把“初始选区”改为自己框选。感谢 @2010wukong。（#284）
- 当前程序里某个鼠标键没有可用的手势时，这个键直接交给程序：不画轨迹，右键拖拽、按住右键滚动都照常使用。感谢 @Ukiyo-E。（#283）
- 修复运行中有时会抢在 Quicker 等软件之前收到鼠标键，导致它们的长按右键失效的问题（Windows）。感谢 @tangjyan。（#273）

## 0.4.13 — 2026-12-26

### English

- New **Gray until recognized** under **Appearance → Trail**, off by default. The trail is gray while it doesn’t match a gesture and returns to its own color once it does. Thanks to @bysunlits. (#274)
- Redesigned **Appearance** in Preferences: **Trail**, **Direction arrows** and **Gesture name** are now tabs inside the live preview, with their switches and options right below. You can also type exact values for trail width, text size and how long the name stays.

### 中文

- “外观 → 轨迹”新增“未识别时变灰”，默认关闭。还没对上手势时轨迹是灰色，对上后恢复原来的颜色。感谢 @bysunlits。（#274）
- 重新设计偏好设置里的“外观”：“轨迹”“方向箭头”“手势名”改为动态预览里的标签，开关和选项就在下方；轨迹粗细、文字大小和停留时长可以直接输入数字。

## 0.4.12 — 2026-12-25

### English

- New **Reverse mouse wheel direction** in Preferences (Mac), off by default. It reverses vertical scrolling for regular wheel mice only; trackpads and Magic Mouse stay the same. Wheel gestures are reversed too. Thanks to @p007-o7. (#266)
- New **Glow** switch under **Trail style** (Windows), on by default. Turn it off for a plain line without the glow around the trail. Thanks to @pheotry. (#269)
- Fixed apps such as Obsidian and VS Code closing right after a gesture opens them while Mousetroke is running as administrator (Windows). Thanks to @kiyurei. (#268)

### 中文

- 偏好设置新增“反转鼠标滚轮方向”（Mac），默认关闭。只反转普通滚轮鼠标的竖直方向，触控板和 Magic Mouse 不变；滚轮手势的方向也会一起反转。感谢 @p007-o7。（#266）
- “轨迹样式”新增“光晕”开关（Windows），默认开启。关闭后只画纯色线，轨迹外围不再有光晕。感谢 @pheotry。（#269）
- 修复 Mousetroke 以管理员身份运行时，用手势打开 Obsidian、VS Code 等程序后闪退的问题（Windows）。感谢 @kiyurei。（#268）

## 0.4.11 — 2026-12-24

### English

- **Web search**: if the selected text is a URL, it now opens directly instead of being searched. Common addresses without a prefix, such as `github.com/eiaao`, work too, also in **Open selected URL**. Thanks to @kiyurei. (#260)
- Search gestures imported from gestures.json in earlier versions still search for URLs. Import them again, or switch them to the built-in **Web search** action.
- Fixed **Ignore keys** (Windows) having no effect when another app, such as PowerToys Grab And Move, intercepts Win or Alt. Thanks to @pheotry. (#249)
- **Import from gestures.json**: fixed shortcuts recorded with left or right modifier keys, such as LCtrl + F, not working. You don't need to import again. Thanks to @htyxyt. (#250)

### 中文

- “搜索选中文字”：选中的是网址时直接打开，不再搜索。`github.com/eiaao` 这类不带前缀的常见地址也能识别，“打开选中的网址”同样适用。感谢 @kiyurei。（#260）
- 以前从 gestures.json 导入的搜索手势遇到网址仍会搜索，请重新导入，或换成内置的“搜索选中文字”动作。
- 修复 PowerToys（Grab And Move）等软件拦下 Win 或 Alt 时，“忽略键”不起作用的问题（Windows）。感谢 @pheotry。（#249）
- “从 gestures.json 导入”：修复用左右修饰键录制的快捷键（如 LCtrl + F）触发不了的问题，不用重新导入。感谢 @htyxyt。（#250）

## 0.4.10 — 2026-12-23

### English

- New **Ignore keys** in Preferences: choose Ctrl, Shift, Alt or Win (or the corresponding Mac keys). While you hold one, mouse buttons don't start gestures and go to other apps, for example to resize windows with Win + right button. Thanks to @pheotry. (#249)
- If an enabled gesture needs an ignore key held first, that ignore key has no effect, and Settings lists the conflicting gestures.
- **Import from gestures.json**: fixed many imported gestures not being recognized, such as letters, circles and short straight strokes. Apps and groups with every trigger turned off are now imported with gestures disabled. Thanks to @htyxyt. (#250)
- If you've already imported from gestures.json, choose **Import and replace current gestures…** to import again. This overwrites your current configuration, so export a backup first.
- Fixed screen-edge gestures that use a mouse button: you can now repeat them without moving the pointer away from the edge first. Thanks to @kiyurei. (#253)

### 中文

- 偏好设置新增“忽略键”：可选 Ctrl、Shift、Alt、Win（Mac 为对应的键）。按住时鼠标键不触发手势，直接交给其他软件，例如用 Win + 右键调整窗口大小。感谢 @pheotry。（#249）
- 如果有已启用的手势需要先按住某个忽略键，这个忽略键不会生效，设置里会列出冲突的手势。
- “从 gestures.json 导入”：修复导入后很多手势识别不了的问题，例如字母、圆圈和短直线。所有触发方式都关掉的程序和分组，现在会导入为禁用手势。感谢 @htyxyt。（#250）
- 已经从 gestures.json 导入过的，请用“导入并替换当前手势…”重新导入；这会覆盖现有配置，请先导出备份。
- 修复屏幕边缘的鼠标按键手势：执行后不用把指针移开边缘，就能再次触发。感谢 @kiyurei。（#253）

## 0.4.9 — 2026-12-23

### English

- **Import from gestures.json**: fixed the whole import failing when the file contains app groups or a taskbar entry. App groups are now imported with their apps and gestures. Taskbar gestures are skipped, because Mousetroke doesn't recognize gestures on the taskbar. Thanks to @htyxyt. (#250)
- **Merge into current gestures** no longer mixes the gestures of different app groups. An app can only be in one group, so imported apps move out of their previous group.

### 中文

- “从 gestures.json 导入”：修复文件里有程序分组或任务栏条目时整份导入失败的问题。程序分组现在会连同成员程序和手势一起导入；Mousetroke 不在任务栏上识别手势，所以任务栏手势会跳过。感谢 @htyxyt。（#250）
- “合并到当前手势”不再把不同程序分组的手势混在一起。一个程序只能在一个分组里，所以导入的程序会从原来的分组移出。

## 0.4.8 — 2026-12-21

### English

- New **Custom screenshot** action (Windows): the screen freezes, then select a region or click a window. Annotate with rectangles, ellipses, arrows, pen, marker, text, mosaic and blur, and pick colors with the magnifier. Copy it (as a picture and PNG) or save it as PNG. Rectangles, ellipses and arrows can be selected again to move, resize or restyle them, and text can be edited or moved. The **Initial selection** can be the area drawn by the gesture, or copy that area right away.
- New **Recognize text** action (Windows): circle some text with a gesture and the recognized text is copied. Choose the **OCR engine**: **Automatic** uses WeChat when it's available, **Built into Windows**, or **WeChat**, which uses the OCR component of your installed WeChat 4.x (Mousetroke doesn't include any WeChat files). It's also in the screenshot toolbar (Ctrl+T). Thanks to @AliSwitch. (#233)
- Screenshots can be pinned to the screen (F3). A pin stays on top after the screenshot closes: drag to move, scroll to zoom, Ctrl+scroll to change opacity, double-click or Esc to close, and right-click to copy, save or recognize text. Thanks to @2010wukong. (#241)
- Search boxes in Settings accept pinyin: the action picker, gesture lists, the gesture library, choosing an existing gesture and choosing an app.
- **Import a Mousetroke config** shows a preview first, and you choose what to merge. **Restore from backup** keeps this computer's sync account.
- The new issue page links to GitHub Discussions for questions, sharing and ideas. Thanks to @bysunlits. (#227)

### 中文

- 新增“自定义截图”动作（Windows）：冻结屏幕后框选区域或点选窗口，可以用矩形、椭圆、箭头、画笔、记号笔、文字、马赛克、模糊标注，用放大镜取色，然后复制（同时放位图和 PNG）或保存为 PNG。画好的矩形、椭圆、箭头可以再选中，移动、改大小、改样式；文字可以再编辑、拖动。“初始选区”可以用手势画的范围，也可以按这个范围直接复制。
- 新增“识别文字”动作（Windows）：用手势圈住文字，识别出的文字直接复制。“识别引擎”可选“自动”（微信能用时用微信）、“Windows 自带”或“微信”；“微信”调用本机已安装的微信 4.x 的识别组件，Mousetroke 不附带微信的任何文件。截图工具条上也能识别文字（Ctrl+T）。感谢 @AliSwitch。（#233）
- 截图可以钉在屏幕上（F3）：截图界面关掉后钉图仍然在最上层，可以拖动、滚轮缩放、Ctrl+滚轮调透明度，双击或 Esc 关闭，右键可以复制、另存为、识别文字。感谢 @2010wukong。（#241）
- 设置里的搜索框都支持拼音：选动作、手势列表、手势库、选已有手势、选程序。
- “导入 Mousetroke 配置”先预览，勾选后再合并；“从备份恢复”保留本机的同步账号。
- 新建 issue 的选择页加上 GitHub Discussions 入口，提问、分享和想法可以发到讨论区。感谢 @bysunlits。（#227）

## 0.4.7 — 2026-12-18

### English

- New **Media** actions for display contrast: **Contrast up** and **Contrast down** adjust the display under the mouse (Windows, external displays with DDC/CI).
- New **Media** actions for one app's own volume, as in the volume mixer: **App volume up / down**, **Set app volume** and **Toggle app mute**. They don't touch the system volume. Choose the app the gesture acts on, or a specific app playing in the background (Windows).
- New **Media** actions for the default recording device: **Microphone volume up / down**, **Set microphone volume** and **Toggle microphone mute**. On Mac, devices without a mute switch are muted by setting the input volume to 0 and restored afterwards. The new volume and contrast actions show the result on screen, such as "Google Chrome volume 40%" or "Microphone muted".
- **Hold down the left button** gestures can use the scroll wheel: add one **Scroll up** or **Scroll down** step, then press the left button without moving and scroll. The action runs once per notch and repeats as you keep scrolling. If you drag first, for example to select text, the wheel scrolls as usual. The spot you pressed still receives a click when you release, so hold on an empty area or the desktop. Thanks to @et3399. (#217)
- **Show gesture list** is a new panel: it shows each app's icon and name, groups the gestures, and filters as you type by name or, in Chinese, by pinyin. Thanks to @lora-Z. (#210)
- New experimental **Floating button** (Windows, off by default) for touch screens: start a stroke on the button and drag out to draw a gesture anywhere on the screen; it applies to the app in front. This also works in apps where a long press can't start a gesture, such as Windows Settings. Long-press to move it, release a long press or right-click for its menu, and use your own picture (cropped, optionally round). New actions show, hide or toggle the button. Thanks to @ferguOCSO. (#215)
- Desktop pet: while a password field has focus, the pet covers its eyes and stops reacting to keys; key text, bubbles and highlights are cleared until focus leaves.
- The **Experimental features** page lists the features on the left and the selected feature's settings on the right.
- Windows: Keystrokes now shows keys on the desktop. Thanks to @gbsix. (#221)

### 中文

- “媒体”分类新增对比度动作：“调高对比度”“调低对比度”，调鼠标所在显示器（Windows，支持 DDC/CI 的外接显示器）。
- “媒体”分类新增应用音量动作：“应用音量增大 / 减小”“设定应用音量”“应用静音切换”，只调某个程序自己的音量（音量合成器里的那一项），不影响系统音量。可以调手势作用的程序，也可以指定一个在后台播放的程序（Windows）。
- “媒体”分类新增麦克风动作：“麦克风音量增大 / 减小”“设定麦克风音量”“麦克风静音切换”，调默认录音设备。Mac 上没有静音开关的设备，静音时把输入音量调到 0，取消静音时恢复。新的音量和对比度动作执行后会在屏幕上显示结果，比如“Google Chrome 音量 40%”“麦克风已静音”。
- “按住左键”手势可以接滚轮：加一步“滚轮向上”或“滚轮向下”，按下左键后不移动、直接滚动，每滚一格执行一次，可以连续滚。先拖动过（比如拖选文字）时，滚轮照常滚动。松开时按下的位置仍会收到一次单击，建议在空白处或桌面上按住。感谢 @et3399。（#217）
- “显示手势列表”改为新的面板：显示程序图标和名称，手势分组显示，可以打字按名称或拼音筛选。感谢 @lora-Z。（#210）
- 实验性功能新增“悬浮按钮”（Windows，默认关闭），给触屏用：在按钮上按下、划出去，就能在整个屏幕上画手势，作用于前台程序。在系统设置这类长按画不出手势的程序里也能用。长按可拖动按钮，长按后松开或右键打开菜单，可以换成自己的图片（可裁剪，可选圆形）。新增显示、隐藏、切换悬浮按钮的动作。感谢 @ferguOCSO。（#215）
- 桌宠：焦点在密码框里时会捂住眼睛，不再响应按键，按键文字、气泡和高亮立即清空，焦点离开后恢复。
- “实验性功能”页面改为左边功能列表、右边选中功能的设置。
- Windows：按键显示在桌面上也能显示了。感谢 @gbsix。（#221）

## 0.4.6 — 2026-12-16

### English

- **Experimental features** (new in the sidebar): **Keystrokes** shows the keys you press on screen, and **Desktop pet** sits on your desktop and reacts to typing, clicks, scrolling and gestures. Both are off by default and ask for confirmation before turning on. Keystrokes shows **Shortcuts only** by default; the pet's **Key feedback** taps along without showing which keys you press unless you choose **Actual keys**. Password fields, the lock screen, full-screen apps and common password managers clear the display. With **Every key** or **Actual keys**, what you type is shown, including passwords typed in a terminal even when it doesn't echo them; pause the display before typing a password, or add the terminal to the excluded apps. When both are off, Mousetroke works exactly as before. (#186)
- Side buttons can run separate gestures for a **Short press** and a **Long press**: choose side button 1 or 2 in the gesture editor, then pick the press type. Set **Side button long-press time** in Preferences (0.2–2 s, default 0.5 s). If no short-press gesture is set, a short press keeps the button's usual function, such as Back in browsers. (#209)
- Action picker: **Send a shortcut** and the **Open** actions (app, file, folder, website) are in one row under the categories, so you can use them from any category. New gestures open the picker in the category you used last. (#198)
- **Run a command**: commands with several quoted parts, such as `"C:\Program Files\Example\tool.exe" "my file.txt"`, no longer break at the space in the path. Commands already wrapped in an extra pair of quotes keep working. (#202)
- Mac: recording a shortcut uses a private connection that checks the code signature of both sides, and the recorded keys go only to the settings window that asked for them. (#208)
- Mac: the gesture name no longer flickers when a gesture runs.

### 中文

- **实验性功能**（侧栏新增）：“按键显示”在屏幕上显示你按下的键；“桌宠”待在桌面上，随打字、点击、滚轮和手势做出动作和表情。两项都默认关闭，开启前需要确认。按键显示默认“只显示组合键”；桌宠的“键位反馈”默认只做敲击动作，不对应你实际按下的键，选“实际键位”才会显示。遇到密码框、锁屏、全屏程序和常见密码管理器时自动清空显示。选“逐个字母”或“实际键位”时，输入的内容（包括终端里不回显的密码）会显示出来，输入密码前请先暂停显示，或把终端加入排除名单。两项都关闭时，Mousetroke 和以前完全一样。（#186）
- 侧键可以分别设置“短按”和“长按”手势：在手势编辑里选侧键 1 或 2，再选按法。“侧键长按时长”在偏好设置里调（0.2–2 秒，默认 0.5 秒）。没有设置短按手势时，短按仍是侧键原来的功能，比如浏览器里的后退。（#209）
- 选动作弹窗：“发送快捷键”和“打开”类动作（程序、文件、文件夹、网站）固定在分类下方一行，在任何分类里都能直接选。新建手势时回到上次选的分类。（#198）
- “运行命令”：命令里有多对引号时，比如 `"C:\Program Files\Example\tool.exe" "my file.txt"`，路径不会再从空格处断开。整条命令外面已经多包了一层引号的老写法照常可用。（#202）
- Mac：录制快捷键改用私有连接，双方互相核对代码签名，录到的键只发给发起录制的设置窗口。（#208）
- Mac：手势执行时，手势名不再闪一下。

## 0.4.5 — 2026-12-16

### English

- **Config sync over WebDAV** (Import & export): add a WebDAV account such as Jianguoyun, test the connection, then upload the current settings or download them on another computer. Syncing only happens when you click; the account and app password stay on each computer and aren't uploaded. Thanks to @Robin-zero. (#185, #201)
- Import & export is reordered: Mousetroke config file, Config sync, Import from StrokesPlus.net, then Import from gestures.json. Config sync shows only its switch until you turn it on.
- Recording a custom shortcut now captures combinations that the system or other apps already use, such as Alt+Tab or Win+Ctrl+← on Windows and ⌘Tab or ⌘Space on Mac. Recording in the action picker and in the action details works the same way: each new combination replaces the previous one, and recording ends when you click **Done** or click elsewhere. (#202)
- New **Display time** for hint text (Appearance → Text style, 0.3–3 s): the gesture name after it runs and the **Unrecognized** hint stay that long. The gesture name no longer disappears almost immediately. (#204)
- **Hold down the left button** gestures show a hint as soon as you press a key that continues a gesture: the keys so far, or the gesture's name once it's complete. After that, pressing a key that can't continue any gesture cancels that attempt, so releasing the left button does nothing. (#204)
- Holding the right button and scrolling the wheel (for example to zoom) keeps working when you pause between scrolls for more than half a second. (#199)
- Downloads are mirrored at `dl.mousetroke.com`. When GitHub can't be reached, checking for and installing updates switch to the mirror automatically, with the same SHA-256 verification.

### 中文

- **WebDAV 配置同步**（导入与导出）：添加坚果云等 WebDAV 账号，测试连接后，上传当前配置，或在另一台电脑上下载。只在手动点击时同步；账号和应用密码只保存在各自电脑上，不会上传。感谢 @Robin-zero。（#185、#201）
- “导入与导出”调整顺序：Mousetroke 配置文件、配置同步、从 StrokesPlus.net 导入、从 gestures.json 导入。配置同步未启用时只显示开关。
- 录制自定义快捷键能录到系统或其他程序已经占用的组合键，如 Windows 上的 Alt+Tab、Win+Ctrl+←，Mac 上的 ⌘Tab、⌘空格。动作选择和动作详情里的录制行为一致：新录的组合替换上一个，点“完成”或点到别处时结束录制。（#202）
- 提示文字新增“停留时长”（外观 → 提示文字样式，0.3–3 秒）：执行后的手势名和“未识别”提示按这个时长停留，手势名不再一闪而过。（#204）
- “按住左键”手势按下能接上手势的键时就立即提示：显示已按的键，按完后显示手势名。中途按到接不上的键，这次作废，松开左键不执行。（#204）
- 按住右键滚动滚轮（如调缩放）时，两次滚动之间停顿超过半秒也不再失效。（#199）
- 下载文件在 `dl.mousetroke.com` 有镜像。连不上 GitHub 时，检查更新和安装更新会自动改用镜像，同样校验 SHA-256。

## 0.4.4 — 2026-12-15

### English

- **Hold down the left button** gestures can also use the other mouse buttons: in **+ Add a step**, choose **Click a mouse button**. For example, bind **Hold down the left button + click the right button** to copy, then drag to select text, click the right button without letting go, and release: the selection is copied and no context menu appears. The 3-second limit applies only to keyboard keys. (#190)
- **Hold down the left button** gestures release the button before running the action, so select all, rename and similar actions are no longer undone by that click. Actions that use the selected text read it first, and copy or cut still runs before the release. On Windows, copying while the left button is held works in Notepad++, Notepad3 and other editors that ignore Ctrl+C at that moment. (#181, #178)
- While you hold a mouse button for a gesture, keys that continue the gesture no longer reach the app; for example, **Hold down the right button** + `1` no longer types `1` into the selection.
- The tray (menu bar on Mac) has a **Restart** item. (#180)
- Sidebar: click a selected group to expand or collapse it; right-click groups, apps, group members or empty space for a menu; press F2 or choose **Rename** to rename right in the list. Drag apps into or out of groups, reorder apps and groups; the order only affects the sidebar. (#193)
- Groups can use your own image as the icon: click **Upload Image…** (PNG, JPG, WebP, SVG or ICO) and crop it. (#193)
- Gesture list: right-click **Rename** or press F2 to rename a gesture in place. A new gesture you leave without choosing an action, adding steps or renaming it is removed automatically. (#193)

### 中文

- “按住左键”手势也能接别的鼠标键：在“+ 添加一步”里选“点击鼠标键”。例如把“按住左键 + 点右键”设成复制，拖选文字后不松开左键、点一下右键再松开，就复制了选中的文字，不会弹出右键菜单。3 秒的时限只针对键盘键。（#190）
- “按住左键”手势先松开左键再执行动作，全选、重命名这类动作不会再被这次点击冲掉；要用选中文字的动作先读好文字，复制、剪切仍在松开前执行。Windows 上，Notepad++、Notepad3 等左键按着时不理会 Ctrl+C 的编辑器也能复制。（#181、#178）
- 按住鼠标键画手势时，能接上手势的键不再输入到程序，比如“按住右键” + `1` 不会再把选中的文字替换成 `1`。
- 托盘（Mac 上为菜单栏）菜单新增“重启”。（#180）
- 侧栏：点已选中的分组可以展开或收起；分组、程序、组内程序和空白处都有右键菜单；按 F2 或选“重命名”直接在列表里改名。程序可以拖进、拖出分组，程序和分组都能拖动排序，这个顺序只影响侧栏显示。（#193）
- 分组可以用自己的图片当图标：点“上传图片…”（PNG、JPG、WebP、SVG、ICO）并裁剪。（#193）
- 手势列表：右键“重命名”或按 F2 在行里改名。新建后没选动作、没加步骤也没改名的手势，离开时自动删除。（#193）

## 0.4.3 — 2026-12-13

### English

- **Import from StrokesPlus.net** (Import & export): choose `StrokesPlus.net.json`, review the **Ready**, **Review** and **Skipped** tabs, then merge or replace. Each action is either converted completely or marked as unsupported; app rules become apps or groups, ignored apps become apps with gestures turned off. Ctrl+Z undoes the import while the settings window is open. Standalone hotkeys, text expansion, macros, floating buttons, event actions and rules matched by window class or title aren't supported yet. (#72)
- Hold Ctrl, Shift or Alt (and ⌘ on Mac) **before** pressing the trigger button and it still matches gestures that use that modifier, either side. Without such a gesture, the plain gesture runs as before. (#72)
- New actions **Maximize** (only maximizes), **Restore** (only restores), **Move to previous display** and **Set volume** (0–100). Key sequences accept the browser keys `BROWSER_BACK` … `BROWSER_HOME`. (#72)
- Gestures drawn a little crooked are recognized more reliably. Small wobbles no longer split a stroke into extra directions, and if a gesture still isn't recognized, Mousetroke looks for its real corners: rounded corners, a small hook when you lift the mouse and slanted sides are tolerated. Shapes that only become a match this way run when you release the button. Gestures with three or more sides (such as a rectangle) no longer need sides of nearly equal length. Back-and-forth strokes on one line are not mistaken for a single stroke. (#173, #179, #188)
- The sidebar is a tree: groups expand to show their apps, with app and gesture counts. Search apps or groups, add apps and groups from one **+** menu, and choose a group when adding an app. (#170)
- Gesture lists can be sorted by **Manual order**, **Recently added**, **Name**, **Drawing** or **Most used**. In manual order, drag gestures or press Alt+↑/↓ (⌥ on Mac) to move them. (#170)
- A new installation only creates the suggested groups (and, on Mac, the apps suggested to turn off) for apps found on this computer. Each group still lists every suggested app, so similar apps installed later join it automatically. Windows now also finds apps through the installed-programs list, so QQ, WeChat, JetBrains IDEs and others are detected even when they aren't running. (#148)
- If the settings window stops responding for more than 2 seconds, this is written to the log to help diagnose freezes. (#177)

### 中文

- 新增“从 StrokesPlus.net 导入”（导入与导出）：选择 `StrokesPlus.net.json`，按“可导入”“需确认”“将跳过”查看后再合并或替换。一个动作要么完整转换，要么标为不支持；程序规则转成程序或分组，忽略的程序转成禁用手势的程序。设置窗口打开期间可以用 Ctrl+Z 撤销导入。独立热键、文本扩展、宏、浮动按钮、事件动作和按窗口类名或标题匹配的规则暂不支持。（#72）
- 先按住 Ctrl、Shift、Alt（Mac 上还有 ⌘）再按触发键，也能匹配带这个修饰键的手势，不分左右；没有对应手势时照常执行不带修饰键的手势。（#72）
- 新增动作“最大化”（只最大化）、“还原”（只还原）、“移到上一个显示器”、“设定音量”（0–100）。键序列支持浏览器键 `BROWSER_BACK` 到 `BROWSER_HOME`。（#72）
- 手势画得稍微歪一点也更容易认出来：轻微抖动不再切出多余的方向；还认不出时，会按真正的拐点重新判断，圆角、收笔带出的小钩、倾斜的边都能容忍，这样认出的手势在松开按键时执行。三条边及以上的手势（如矩形）不再要求各边几乎等长。在同一条线上来回画不会被当成一笔。（#173、#179、#188）
- 侧栏改为树形：分组可以展开看组内程序，显示程序数和手势数。可以搜索程序或分组，添加程序和分组合进一个“+”菜单，添加程序时可以直接选择放进哪个分组。（#170）
- 手势列表可以按手动顺序、最近添加、名称、画法、使用次数排序；手动顺序下可以拖动或按 Alt+↑/↓（Mac 上 ⌥）调整位置。（#170）
- 全新安装只建本机检测到程序的推荐分组（Mac 上建议禁用的程序也一样）；组内仍保留完整的推荐程序清单，以后装上的同类程序自动归入。Windows 还会从已安装程序列表里查找，QQ、微信、JetBrains 系列等没在运行也能检测到。（#148）
- 设置窗口无响应超过 2 秒时写入日志，便于排查卡顿。（#177）

## 0.4.2 — 2026-12-12

### English

- New trigger **Hold down the left button**: hold the left mouse button, press one or more keyboard keys (for example `B` or `EW`), then release the button to run the action. Ordinary clicking, dragging and text selection are not affected, modifier keys are never intercepted, and only keys that continue one of these gestures are blocked. (#163)
- New action **Disable gestures in this app** (Mousetroke category): turns gestures off for the app under the cursor. Turn them back on in Settings. It doesn't apply to the desktop or the settings window. (#162)
- Windows: **Add app…** accepts a file name you type. If the search finds nothing, choose **Add "photos.exe"** (`.exe` is added for you); several names separated by commas or spaces can be added to the disabled list at once. Names match regardless of case or install folder. **Suggested to turn off** now lists only apps found on this computer. (#162)
- The **Volume up**, **Volume down**, **Brighter** and **Darker** actions have a **Step per action (%)** setting (1–50). The built-in wheel gestures keep their behavior; switch their action to one of these to change it. (#166)
- Windows portable edition: new optional `local=` in `mousetroke.ini` (for example `local=%LOCALAPPDATA%\mousetroke`) keeps the log, statistics, update state and the settings window's WebView cache on each PC, so the portable folder can be synced between computers without conflicts. The About page shows this folder with an **Open folder** button. Thanks to @opuslux. (#169)
- The gesture list shows what each action does (site, app, text, menu items and so on), with the full value on hover, and search matches it too. A single click now only selects a gesture; double-click, press Enter or click ✎ to edit it. (#164)
- Screen edge and corner gestures no longer bring the window under the corner to the front, so a corner set to Alt+Tab switches correctly between a maximized and a small window. Other gestures still activate the window under the cursor first. (#166)
- Fast wheel scrolling: the label shows only the latest message instead of queuing every tick. On Windows, brightness is now set without starting PowerShell, and quick scrolls are combined, so it keeps up instead of lagging further behind. (#166)
- **Mousetroke config updated** is no longer shown when Mousetroke changes the settings file itself. The settings window reloads the file when it comes back to the front if it was changed elsewhere. (#162)
- Windows: a label shown while the trail is fading out no longer fades out with it. (#162)

### 中文

- 新增触发方式“按住左键”：按住鼠标左键，按一个或一串键盘键（如 `B`、`EW`），松开左键执行动作。普通的点击、拖动、选文字不受影响；Ctrl/Shift/Alt/Win 从不拦截，只拦下能接上这类手势的键。（#163）
- 新动作“在当前程序中禁用手势”（Mousetroke 分类）：在哪个程序里触发就禁用哪个，之后可在设置里重新打开。桌面和设置窗口不适用。（#162）
- Windows：“添加程序”可以直接输入文件名。搜不到时选“添加「photos.exe」”（自动补 `.exe`）；在禁用列表里可以用逗号或空格一次加多个。按文件名匹配，不分大小写，装在哪个目录都算。“建议禁用”只列本机检测到的程序。（#162）
- “音量加”“音量减”“调亮屏幕”“调暗屏幕”动作可以设置“每次调整（%）”（1–50）。内置的滚轮手势行为不变，想改幅度就把动作换成这几个。（#166）
- Windows 便携版：`mousetroke.ini` 新增可选的 `local=`（如 `local=%LOCALAPPDATA%\mousetroke`），日志、统计、更新状态和设置窗口的 WebView 缓存放在各自电脑上，便携文件夹可以在多台电脑之间同步而不冲突。“关于”页会显示这个文件夹，并有“打开文件夹”按钮。感谢 @opuslux。（#169）
- 手势列表显示动作的具体内容（网址、程序、文字、菜单项等），悬停看完整内容，搜索也能搜到。单击只选中手势，双击、回车或点 ✎ 才打开编辑。（#164）
- 屏幕边缘和角落的手势不再先激活角落下的窗口，用触发角发 Alt+Tab 在最大化窗口和小窗口之间切换正常了。其他手势仍先激活鼠标下的窗口。（#166）
- 快速滚动滚轮时，提示只显示最新一条，不再逐条排队；Windows 调亮度不再经过 PowerShell，连续滚动会合并调节，不再越调越慢。（#166）
- Mousetroke 自己修改配置文件时不再弹“Mousetroke 配置已更新”。设置窗口回到前台时，若配置文件在别处被改过，会重新载入。（#162）
- Windows：轨迹淡出过程中出现的提示不再跟着一起淡掉。（#162）

## 0.4.1 — 2026-12-10

### English

- Shortcuts sent by a gesture now go to the window under the cursor where you started drawing. If that window isn't in front, Mousetroke activates it first; on Mac it also brings that exact window forward. Before, the keys went to whichever window had focus, so drawing **Close tab** over a browser while File Explorer had focus closed File Explorer. Because gestures always act on the window under the cursor, **Preferences → Gestures act on** and the **Activate the window under the cursor before sending** option were removed. Shortcuts sent from Lua scripts still go to the active window. (#159)
- The gesture editor's **Only in this app** now reads **Used only here**, which also fits groups; related messages were reworded the same way. (#158)

### 中文

- 手势发送的快捷键现在发给开始画手势时鼠标下的窗口：它不在前台时会先激活；Mac 上还会把那个窗口提到最前。之前按键发给当前有焦点的窗口，焦点在资源管理器时在浏览器上画“关闭标签页”，关掉的是资源管理器。手势始终作用于鼠标下的窗口，因此去掉了“偏好设置 → 手势作用于”和“先激活鼠标下的窗口再发送”两个选项。Lua 脚本自己发送的按键仍发给活动窗口。（#159）
- 手势编辑面板里的“本程序专用”改为“只用在这里”，分组里也适用；相关提示一并改了说法。（#158）

## 0.4.0 — 2026-12-09

### English

- New **program groups**: put apps of the same kind into one group and give them shared gestures. Click **Group** at the top of the sidebar to start from the suggested **Browsers**, **Code editors**, **Office** or **Chat** group (only apps found on this computer are listed) or from a blank one, then choose a name and an icon. Gestures are matched in the order app → group → **All apps**. Each group has its own **Use gestures**, **Also use global gestures** and **In fullscreen** settings, and an app's own settings take priority. New installs come with the four groups, empty, so nothing changes until you add gestures to them. (#148, #149, #150)
- **Don't downgrade after creating a group.** Settings with groups are saved as version 3, which 0.3.10 and earlier can't read. The first such save keeps your previous file as `config.v2.bak.json`. (#148, #149)
- Sidebar: **App** and **Group** buttons now sit at the top of the list. The settings bar on app and group pages is more compact; explanations moved behind ⓘ icons. (#150)
- **Preferences → Appearance**: the trail, the direction arrows shown while drawing and the gesture name can now be turned on and off separately, with a live preview. The trail and the text each have one color; the separate "recognized" colors were removed, because on Windows they faded out before they could be seen. (#152, #154)
- While you draw, the label now updates as the last stroke grows. It used to stay on a shorter gesture (drawing **Refresh** showed **Forward**) or on the arrows until you released the button. (#151, #155)

### 中文

- 新增“程序分组”：把同一类程序放进一个分组，共用一套手势。在侧栏顶部点“分组”，可以从推荐的“浏览器”“代码编辑器”“办公”“聊天”开始（只列出本机检测到的程序），也可以新建空白分组，名称和图标都能自选。匹配顺序是 程序 → 分组 → 所有程序；分组有自己的“使用手势”“也使用通用手势”和“全屏时”，与程序的设置冲突时以程序为准。全新安装会自带这 4 个分组，里面没有手势，加手势之前行为不变。（#148、#149、#150）
- **用了分组后请不要降级。**含分组的配置保存为版本 3，0.3.10 及更早的版本读不了；第一次保存时，原来的配置会备份为 `config.v2.bak.json`。（#148、#149）
- 侧栏：“程序”“分组”两个按钮移到列表最上方。程序页和分组页的设置条更紧凑，说明文字收进 ⓘ 图标。（#150）
- “偏好设置 → 外观”：轨迹、画的过程中的方向箭头、手势名可以分别开关，并有动态预览。轨迹和文字各只有一种颜色：原来“识别成功”时的颜色已去掉，因为在 Windows 上它还没显示出来就淡出了。（#152、#154）
- 画手势时，提示会跟着最后一笔变长实时更新。之前会停在较短的手势上（画“刷新”显示“前进”），或一直显示箭头，直到松开才对。（#151、#155）

## 0.3.10 — 2026-12-09

### English

- Windows: new **Desktop** in the sidebar for gestures drawn on an empty part of the desktop. It uses the global gestures and screen edges by default, and adds two of its own: the **New tab** drawing creates a new folder, and holding the right button while clicking the left button renames the selected icon. Settings from earlier versions don't have it yet: choose **Desktop** at the top of **Add app…**, or use **Pick a window** and click the desktop. (#141, #142)
- Windows: closing, minimizing, maximizing or pinning a window, quitting an app and force-quitting an app are now skipped on the desktop. Drawing **Close window** there used to open the shutdown dialog, and force-quitting could end File Explorer. (#141, #142)
- Windows portable edition: the zip now contains `mousetroke.ini.sample` instead of `mousetroke.ini`. On first start it is copied to `mousetroke.ini`, so extracting a newer zip over the folder no longer resets your `data=` setting. A `mousetroke.ini` saved in ANSI encoding, for example with a Chinese `data=` path, is now read correctly instead of falling back to the standard edition. (#143, #145)
- Windows: starting Mousetroke from a batch file or script no longer keeps the script's console window open, and closing that window no longer quits Mousetroke. (#144, #146)

### 中文

- Windows：侧栏新增“桌面”，用于在桌面空白处画的手势。默认沿用通用手势和触发角，另有两个桌面手势：用“新建标签页”的画法新建文件夹，按住右键再点左键重命名选中的图标。从旧版本升级的设置里还没有它：在“添加程序…”列表顶部选择“桌面”，或用“点选窗口”点一下桌面。（#141、#142）
- Windows：在桌面上画关闭、最小化、最大化、置顶窗口，以及退出程序、强制结束程序时都会跳过。之前在桌面上画“关闭窗口”会弹出关机对话框，强制结束可能结束资源管理器。（#141、#142）
- Windows 便携版：压缩包里改为 `mousetroke.ini.sample`，首次启动时复制为 `mousetroke.ini`。解压新版压缩包覆盖时，不再冲掉改过的 `data=`。另存为 ANSI 编码的 `mousetroke.ini`（例如 `data=` 里有中文路径）现在也能正确读取，不再退回普通版。（#143、#145）
- Windows：用批处理或脚本启动 Mousetroke 后，脚本的命令行窗口不再一直开着，关闭这个窗口也不会再让 Mousetroke 退出。（#144、#146）

## 0.3.9 — 2026-12-03

### English

- Windows: new **portable edition**. Download `mousetroke-portable.zip` and unzip it to a writable folder: settings, stats, the run log and the settings window's cache are kept in a `data` folder next to `mousetroke.exe` instead of `%APPDATA%`. Change `data=` in `mousetroke.ini` to use another folder, for example on a synced drive. Updates replace only `mousetroke.exe` and keep your data. **About** shows **Portable** after the version. (#132, #133)

### 中文

- Windows：新增便携版。下载 `mousetroke-portable.zip`，解压到一个可写的文件夹即可使用：设置、统计、运行日志和设置窗口的缓存都保存在 `mousetroke.exe` 旁的 `data` 文件夹，不写入 `%APPDATA%`。修改 `mousetroke.ini` 里的 `data=` 可以换到其他文件夹，例如同步盘。自动更新只替换 `mousetroke.exe`，数据保持不变。“关于”页的版本号后显示“便携版”。（#132、#133）

## 0.3.8 — 2026-11-26

### English

- Windows: after drawing a gesture, taskbar thumbnails and other taskbar pop-ups no longer show up behind windows when you use a taskbar replacement such as StartAllBack. The taskbar treated Mousetroke's transparent trail layer as a full-screen app. (#126, #127)

### 中文

- Windows：使用 StartAllBack 等任务栏替换工具时，画过手势后任务栏缩略图和其他任务栏弹出内容不再被压到窗口后面。之前任务栏把 Mousetroke 的透明轨迹层当成了全屏程序。（#126、#127）

## 0.3.7 — 2026-11-25

### English

- Windows: fixed a freeze when a gesture ended near the bottom of the screen, for example just above the taskbar. The trail stayed on screen, the mouse lagged and Mousetroke quit shortly after. It happened most often with high display scaling. (#123, #124)
- **About → Feedback** now has **Report on GitHub** and **Send email**. Both create a diagnostics report (version, system, displays, a settings summary and the recent log), save it next to the log and copy it to the clipboard. GitHub opens a pre-filled bug report; email opens your mail app and shows the report file so you can attach it. **Export diagnostics** next to the run log saves the same report. Your user name is removed from paths; review the report before sending. (#124)
- Windows: the run log now records when Mousetroke stops responding and what it was doing, and why it quit after a crash, so reported problems are easier to track down. (#124)
- Mac: **Add app… → Choose from list** now also lists installed apps, not only running ones. (#115)

### 中文

- Windows：修复手势在屏幕底部附近（例如任务栏上方）结束时卡死的问题。之前轨迹会留在屏幕上、鼠标变卡，随后 Mousetroke 自动退出，显示缩放比例较高时更容易出现。（#123、#124）
- “关于 → 反馈”新增“在 GitHub 提交”和“发邮件”：都会生成诊断信息（版本、系统、显示器、设置摘要、最近的日志），保存到日志旁边并复制到剪贴板。GitHub 会打开预填好的问题表单；邮件会打开邮件程序并选中诊断文件，方便作为附件发送。运行日志旁新增“导出诊断信息”，生成同样的报告。路径中的用户名会被替换掉，发送前可以先查看。（#124）
- Windows：运行日志会记录程序卡住时正在做什么，以及崩溃退出的原因，反馈的问题更容易查清。（#124）
- Mac：“添加程序… → 从列表选择”除了正在运行的程序，也列出已安装的程序。（#115）

## 0.3.6 — 2026-11-23

### English

- New **Fun** category in the action picker with nine full-screen animations: **Fireworks**, **Confetti**, **Throw a bomb**, **Money rain**, **Hearts**, **Black hole**, **Snow**, **Cracked screen** and **Meteor shower**. They play on the screen under the cursor on top of everything, don't affect any window and let clicks pass through. Select one and click **Try it** to preview it. On Mac the screen isn't captured, so the bomb and the black hole play without breaking apart or warping the desktop. (#121)
- Scribbling now stops after 50 direction changes instead of 100, with a new message, and a bomb is thrown at the cursor. The bomb appears at most once every 30 seconds and never in full-screen apps; turn it off in **Preferences → Appearance → Throw a bomb at scribbles (easter egg)**. (#121)
- Windows: **Search**, **Translate** and other actions that use the selected text no longer send old clipboard text when nothing is selected; they show “No selected text found” instead. (#111)
- Windows: the warning about administrator windows now also covers actions chosen from pop-up menus, and gestures recover more reliably after Windows removes the input hooks. (#113)

### 中文

- 动作选择器新增“趣味”分类，有 9 个全屏动画：放烟花、撒礼花、扔炸弹、红包雨、比心、黑洞、下雪、裂屏、流星雨。动画在光标所在的屏幕上最上层播放，不影响任何窗口，鼠标点击照常穿透。选中后点“试一下”可以先看效果。Mac 上不截屏，扔炸弹和黑洞不会把桌面炸碎或扭曲。（#121）
- 乱画的上限从方向变化 100 次改为 50 次，取消时换了新提示，并在光标处扔一颗炸弹。炸弹 30 秒内最多出现一次，全屏程序里不会出现；可在“偏好设置 → 外观 → 乱画时扔炸弹（彩蛋）”关闭。（#121）
- Windows：搜索、翻译等用到选中文字的动作，在没有选中文字时不再把剪贴板里的旧内容发出去，改为提示“没有读到选中的文字”。（#111）
- Windows：管理员窗口的提示也覆盖弹出菜单里选中的动作；系统摘除输入钩子后，手势恢复得更可靠。（#113）

## 0.3.5 — 2026-11-19

### English

- Mac: apps in the sidebar and settings now show their name as in Finder (for example "Windows App") instead of a bundle identifier such as `com.microsoft.rdc.macos`. Apps added earlier are renamed when settings opens; names you changed yourself are kept. (#108)
- Moving a gesture to a single other app with **Move to…** keeps its usage stats together. Previously the stats split into two rows and the old one showed as deleted. (#109)

### 中文

- Mac：侧栏和设置中的程序显示访达里的名称（例如“Windows App”），不再显示 `com.microsoft.rdc.macos` 这类程序标识。之前添加的程序在打开设置时自动改名，你自己改过的名称保持不变。（#108）
- 用“移动到…”把手势移到另一个程序时，使用统计保持为同一条；之前会拆成两条，旧的一条显示为“已删除”。（#109）

## 0.3.4 — 2026-11-18

### English

- New **Stats** page in settings: a yearly calendar of how often gestures, screen edges and key triggers ran (each square is a day, darker means more), plus your most used gestures, apps and hours of the day. Click a day to see just that day. Counts are only kept on your computer. (#106)
- Traditional Chinese (Taiwan) interface and user guide. **System default** picks it for Taiwan, Hong Kong, Macau and Traditional Chinese system languages, and documentation links open the Traditional Chinese guide on the website. Contributed by Amppa. (#88, #96)
- Right-click a gesture in the list and choose **Copy to / Move to…** to put it into one or more other apps. If an app already has the same drawing, choose to skip or replace it; the whole operation can be undone. **Duplicate** moved into the same right-click menu (Ctrl+D / ⌘+D still works). Contributed by Amppa. (#90)
- **Preferences → Appearance** adds **Interface theme** (System, Light or Dark) and **Prompt text size** for the gesture name shown while drawing (16–96 px, default 24 px). Contributed by Amppa. (#89, #92)
- The gesture editor now floats over the list instead of narrowing it; click outside the editor to close it. Contributed by Amppa. (#91)
- **Show gesture list** now works: it pops up the gestures available in the current app with their drawings, and choosing one runs it. (#102)
- **Open or switch to app** can be set to **Run as administrator** (Windows), directly in the action list or in the gesture details. A **Choose from list** button picks the app from running programs and Start menu programs. (#104)
- When an administrator window comes to the front and Mousetroke is not running as administrator, a system notification explains why gestures don't work there and offers **Restart as administrator**. While Mousetroke runs as administrator, apps, commands and links it opens still run with normal rights unless the action asks for administrator. (#101)
- If Windows silently removes Mousetroke's input hooks (for example after the system was busy), they are reinstalled automatically and gestures keep working. (#101)
- Right-clicking a gesture in the list only opens the menu; it no longer opens the details panel. (#103)
- Lua: on Windows, `GetExplorerPath`, `ToggleKeys` and clipboard formats other than text (HTML, files) now work; on Mac, `KeysDown` / `KeysUp` and built-in display brightness. (#99, #100)
- Solid buttons have better contrast in the dark theme. **Undo** on a notification only undoes that operation and disappears once anything else changes. (#98)

### 中文

- 设置新增“统计”页：按年显示触发日历（每格一天，颜色越深次数越多），以及最常用的手势、按程序和按小时的统计；点某一天可只看当天。统计只保存在本机。（#106）
- 新增繁体中文（台湾）界面和使用指南。系统语言为台湾、香港、澳门或繁体中文时，“跟随系统”会选用繁体；文档链接打开网站上的繁体指南。由 Amppa 贡献。（#88、#96）
- 在手势列表中右键单击手势，选择“复制到／移动到…”，可放到一个或多个其他程序。目标程序已有相同画法时可选择跳过或取代，整次操作可撤销。“复制一份”移入同一右键菜单（仍可按 Ctrl+D／⌘+D）。由 Amppa 贡献。（#90）
- “偏好设置 → 外观”新增“界面主题”（跟随系统、浅色、深色）和画手势时手势名的“提示文字大小”（16–96 px，默认 24 px）。由 Amppa 贡献。（#89、#92）
- 手势编辑面板改为浮在列表上方，不再挤窄列表；点击面板外即可收起。由 Amppa 贡献。（#91）
- “显示手势列表”动作可以用了：弹出当前程序可用的手势及画法，选中即执行。（#102）
- “打开或切换到程序”可设置“以管理员身份运行”（Windows），在动作列表或手势详情里都能勾选；新增“从列表选择”，可从正在运行的程序和开始菜单程序中选取。（#104）
- Mousetroke 未以管理员身份运行时，管理员窗口来到前台会弹出系统通知，说明手势在其中无法使用，并提供“以管理员身份重启”。Mousetroke 以管理员身份运行时，它打开的程序、命令和网址仍以普通权限运行，除非动作勾选了“以管理员身份运行”。（#101）
- Windows 静默摘除 Mousetroke 的输入钩子时（例如系统繁忙之后）会自动重装，手势不再失效。（#101）
- 在手势列表中右键单击只弹出菜单，不再打开详情面板。（#103）
- Lua：Windows 支持 `GetExplorerPath`、`ToggleKeys` 及文本以外的剪贴板格式（HTML、文件）；Mac 支持 `KeysDown`／`KeysUp` 与内建屏幕亮度。（#99、#100）
- 深色主题下实心按钮的对比度更高。提示条上的“撤销”只撤销对应的那次操作，之后有任何其他修改即收起。（#98）

## 0.3.3 — 2026-11-16

### English

- New versions are easier to notice: the settings sidebar shows a dot on **About**, a banner appears at the top of the settings window, and the tray menu (menu bar on Mac) lists the new version. On Windows, a system notification appears once per new version; turn it off in Preferences or choose **Ignore this version**.
- Screen edges and corners now work on every display in multi-monitor setups with different resolutions or offsets. Only outer edges where the pointer stops count; the boundary between two displays, and corners that touch another display, do not trigger. (#81)
- Keys sent by Mousetroke on Windows now carry hardware scan codes, so web pages and browser extensions that read `KeyboardEvent.code` respond to them. Home, arrows and other navigation keys are no longer mistaken for numpad keys. (#84)
- Gestures now work in the settings window, except inside the gesture recording area, which still records your stroke. Gestures no longer interfere with Mousetroke's own tray menu.
- The About page links to the author's X account.

### 中文

- 新版本更容易发现：设置侧栏的“关于”上显示圆点，设置窗口顶部出现提示条，托盘菜单（Mac 为菜单栏）列出新版本。Windows 上每个新版本只弹出一次系统通知，可在偏好设置中关闭，或选择“忽略此版本”。
- 多显示器分辨率或位置不同时，每块显示器的屏幕边角都能触发。只认鼠标会停住的外侧边缘；两块显示器的交界处、紧挨另一块屏的角不触发。（#81）
- Windows 上 Mousetroke 发送的按键带上硬件扫描码，依赖 `KeyboardEvent.code` 的网页和浏览器扩展可以正常响应；Home、方向键等导航键不再被识别为小键盘键。（#84）
- 设置窗口中也能使用手势，只有手势录制区域内仍用于录制笔画；手势不再干扰 Mousetroke 自己的托盘菜单。
- 关于页加入作者的 X 账号链接。

## 0.3.2 — 2026-11-15

### English

- Fullscreen pause can now be turned off globally or overridden per app. Mouse gestures and screen-edge triggers share the same policy; existing configurations keep pausing in fullscreen by default. (#79)
- The app page header is redesigned: **Use gestures**, **Also use global gestures** and **In fullscreen** sit together in one settings bar, and search shares the toolbar row with the tabs.

### 中文

- 全屏暂停支持全局关闭和按程序设置例外，鼠标手势与触发角共用同一策略；已有配置仍默认在全屏时暂停。（#79）
- 程序页顶部重新设计：“使用手势”“也使用通用手势”“全屏时”集中到一条设置栏，搜索框与分类标签同在一行。

## 0.3.1 — 2026-11-14

### English

- Fixed vertical or horizontal strokes incorrectly triggering diagonal gestures when the corresponding straight gestures were disabled. Diagonal minimize and maximize gestures now require the matching direction while retaining tolerance for small angle and length variations. (#73)

### 中文

- 修复停用对应的上下左右手势后，直划可能误触发斜向手势的问题。斜向最小化、最大化等手势现在要求方向一致，同时保留轻微角度偏差和长度变化的容差。（#73）

## 0.3.0 — 2026-11-08

### English

- Automatic update checks now read a small `latest.txt` version marker before querying GitHub release information. The release API remains authoritative; manual checks continue to use only the API.
- Gesture library: define a gesture once and use it in several apps with different actions. Re-recording a shared gesture updates every app at once, with one set of samples. Editing a shared gesture shows where it is used and any new conflicts; **Only change this one** keeps the edit to the current app. Existing setups are left untouched until you run **Organize and import**, which merges identical gestures and lets you confirm similar shapes; new installs start with the built-in gestures already in the library. Older versions still read the configuration normally.
- The action picker has a **Send a shortcut** entry: record a key combination such as Ctrl+Shift+K right in the picker and use it as the action.

### 中文

- 自动更新检查先读取小型 `latest.txt` 版本标记，再查询 GitHub 发布信息；始终以发布 API 为准，手动检查仍只请求 API。
- 手势库：同一个手势定义一次，即可在多个程序里执行不同动作；重录共享手势时所有程序同时生效，样本只有一份。修改共享手势时会显示用到它的位置和新产生的冲突，「只改这里」可把修改只留给当前程序。已有配置在运行「整理并导入」之前保持原样：相同的手势自动合并，相似的形状由你确认；新安装的内置手势直接放在手势库中。旧版本仍能正常读取配置。
- 动作选择器新增「发送快捷键」：在选择器里直接录制一个组合键（如 Ctrl+Shift+K）作为动作。

## 0.2.2 — 2026-10-27

### English

- Action library: a searchable picker with about 87 presets, including window layout, text and power actions; shared platform defaults and config v2 upgrades with automatic backup.
- New gestures stay inactive until their recording and action are complete; imported and existing single-click bindings keep working.
- Text actions protect non-text clipboard data and offer a configurable wait before restoring clipboard text. Preset forms validate parameters before saving, and shortcut searches also match action names, descriptions and aliases.
- Startup stops with an error if configuration cannot be read; search and translation URL templates are respected. Windows app switching restores minimized windows, skips desktop and shell windows, and preserves administrator launches. Mac actions no longer wait indefinitely.
- User guides in all ten interface languages: German, Spanish, French, Italian, Japanese, Korean, Brazilian Portuguese and Russian join English and Simplified Chinese. In-app help links follow the interface language.
- Website moved to [mousetroke.com](https://mousetroke.com/).
- Lua: add Mac key-state queries and AX window discovery/state control; check shortcut modifiers on both platforms and return nil on brightness failure (legacy Windows wrappers retain -1). Mac topmost and numeric brightness remain unsupported.
- Complete English and Simplified Chinese user guides, with Lua basics, API reference, examples, send-keys syntax and variable help links in the action editor.

### 中文

- 动作库：支持搜索的动作选择器，约 87 项预置动作，包含窗口布局、文字和电源操作；合并两端默认配置，配置升级到 v2 并自动备份。
- 新建手势在录制和动作完整前不会生效；导入和已有的单击绑定继续正常工作。
- 文字动作保护剪贴板中的非文本数据，可设置恢复剪贴板文本前的等待时间。预置动作表单在保存前校验参数，快捷键搜索也会匹配动作名称、说明和别名。
- 配置无法读取时，启动会报错并停止；搜索和翻译正确使用指定的网址模板。Windows 切换程序时恢复最小化窗口，跳过桌面和系统外壳窗口，并保留管理员启动行为。Mac 动作不再无限等待。
- 使用指南补齐全部十种界面语言：在英文、简体中文之外新增德语、西班牙语、法语、意大利语、日语、韩语、巴西葡萄牙语和俄语；应用内帮助链接跟随界面语言跳转。
- 网站迁至 [mousetroke.com](https://mousetroke.com/)。
- Lua：补齐 Mac 按键状态查询及 AX 窗口查找／状态控制，两平台检查快捷键修饰键，亮度失败统一返回 nil（Windows 旧接口保留 -1）；Mac 置顶和数值亮度控制仍不支持。
- 新增完整的简体中文和英文使用指南，并在动作编辑器中加入 Lua 入门、API 参考、示例、按键语法说明和变量说明链接。

## 0.2.1 — 2026-10-20

### English

- Mac: Update now downloads and verifies the new version, replaces the installed app and restarts it. No second "Open Anyway" is needed after this update, and permissions stay granted. If anything fails, the old version is kept; manual download remains available.
- Mac: first launch opens a short setup guide instead of two system prompts. Usually only Accessibility is needed; once it is on, gestures start right away without restarting.
- Mac: opening Mousetroke from the DMG offers to move it to Applications and reopen it. If an older copy is running, it can be quit and replaced; the old copy goes to the Trash.
- Mac: the DMG window shows where to drag the app and how to get past the first-open warning.
- Mac: if permissions are turned off while Mousetroke is running, it now pauses instead of slowing down the mouse.

### 中文

- Mac：支持应用内一键更新。下载并校验新版本后替换已安装的应用并重新打开，更新后不用再点"仍要打开"，已有权限保持不变。出错时保留旧版本，也可以改为手动下载。
- Mac：首次启动打开简短的设置引导，不再连续弹出两个系统授权框。通常只需打开辅助功能，打开后手势立即可用，无需重启。
- Mac：从 DMG 直接打开时，可一键移到"应用程序"并重新打开；旧版本正在运行时可退出并替换，旧副本移到废纸篓。
- Mac：DMG 窗口标明拖到哪里，并提示首次打开被拦截时怎么办。
- Mac：运行中关闭了权限时，Mousetroke 会自动暂停，不再拖慢鼠标。

## 0.2.0 — 2026-10-20

### English

- Mousetroke for Mac (beta): the same gestures, trails, screen corners and edges, per-app gestures and Lua scripts, in a menu-bar app for macOS 11 or later on Apple silicon and Intel. Defaults follow Mac conventions, such as Mission Control in the top-left corner and Spotlight in the bottom-left.
- The Mac settings window has the same interface, with ⌘⌥⌃⇧ key names, a window picker, launch at login and a warning when a macOS hot corner overlaps a Mousetroke corner.
- Windows: fixed the gesture trail sometimes not showing after the screen went to sleep or the display layout changed.
- Selecting a web address that starts with www. and using a search gesture now opens that address directly.
- Opening Settings again brings the existing window to the front instead of starting another one.
- Lower idle CPU and memory use, and a quieter log.

### 中文

- Mac 版（测试版）：同样的手势、轨迹、屏幕边角、按程序区分的手势和 Lua 脚本，常驻菜单栏，支持 macOS 11 及以上的 Apple 芯片和 Intel 机型。默认手势按 Mac 习惯设置，例如左上角打开调度中心、左下角打开聚焦搜索。
- Mac 设置窗口与 Windows 界面一致：按键显示为 ⌘⌥⌃⇧，支持点选窗口、登录时启动；系统触发角与 Mousetroke 边角冲突时会提醒。
- Windows：修复屏幕休眠唤醒或显示器布局变化后，手势轨迹偶尔不显示的问题。
- 选中以 www. 开头的网址再用搜索手势，会直接打开该网址。
- 再次打开设置时，直接切到已打开的窗口，不会再开一个。
- 降低空闲时的 CPU 与内存占用，日志更精简。

## 0.1.1 — 2026-10-19

### English

- Shape gestures: draw a curve such as G, C, O, S or 6 to run an action. Record the same shape 2–5 times and Mousetroke learns how you draw it.
- The recorder tells lines from curves by itself: a straight stroke becomes a line gesture, a curve becomes a shape. One click switches it if it guessed wrong.
- Recognition is tuned on real hand-drawn strokes: loose, wobbly curves are accepted, while straight gestures are never mistaken for shapes.
- Endless scribbling no longer keeps the gesture going: after 100 direction changes it is cancelled with a short message, and nothing runs.
- Check for updates: automatically once a day (can be turned off in Preferences) or from About. Updating takes one click: the new version is downloaded, its checksum verified, and Mousetroke restarts itself.
- About now links to the website, the source code and feedback.

### 中文

- 形状手势：画 G、C、O、S、6 这类曲线来执行动作。同一个形状录 2–5 次，Mousetroke 会记住你的画法。
- 录制时自动区分直线和曲线：直的录成轨迹，弯的录成形状；判断错了点一下就能切换。
- 识别阈值用真实手绘样本校准：画得随意、有点抖的曲线也能认出来，直线手势不会被误认成形状。
- 乱画不再无限持续：方向变化超过 100 次会自动取消并给个提示，不执行任何动作。
- 检查更新：默认每天自动检查一次（可在偏好设置里关闭），也可以在“关于”里手动检查。一键更新：自动下载、校验 SHA-256、替换并重启。
- “关于”页加入主页、源代码和反馈入口。

## 0.1.0 — 2026-10-18

### English

- First public release: mouse gestures with the right, middle or side buttons, about 50 built-in gestures, screen corners and edges, eight action types, per-app gestures, and an interface in ten languages.

### 中文

- 首个公开版本：右键、中键、侧键手势，约 50 个内置手势，屏幕边角触发，八类动作，按程序区分手势，界面支持十种语言。
