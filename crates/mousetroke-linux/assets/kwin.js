// Mousetroke 在 KWin 里运行的脚本，由主进程临时加载，不写入用户的 KWin 配置。
// 反向通道：一直保持一个未答复的 Wait 调用，主进程用答复下达命令。
// KWin 在调用出错（超时、主进程退出）时不执行回调，所以主进程必须在 25 秒内答复一次。
const send = (method, ...args) => callDBus("@SERVICE@", "/kwin", "org.mousetroke.KWin", method, ...args);

function describe(w) {
    if (!w) return "";
    const g = w.frameGeometry;
    return JSON.stringify({
        id: String(w.internalId), pid: Math.max(w.pid, 0), class: String(w.resourceClass), desktop_file: String(w.desktopFileName),
        title: w.caption, desktop: w.desktopWindow, panel: w.dock || w.popupWindow, fullscreen: w.fullScreen,
        x: g.x, y: g.y, width: g.width, height: g.height,
    });
}

// 移动按 4 毫秒合并；手势结束时 End 带上最后位置，不会丢掉末尾
let last = 0;
function moved() {
    const now = Date.now();
    if (now - last < 4) return;
    last = now;
    const p = workspace.cursorPos;
    send("Cursor", p.x + " " + p.y);
}

let tracking = false;
function track(on) {
    if (on !== tracking) {
        tracking = on;
        if (on) workspace.cursorPosChanged.connect(moved);
        else workspace.cursorPosChanged.disconnect(moved);
    }
}

// 窗口标识是 UUID 的前 16 个十六进制数字
const find = (id) => workspace.windowList().find((w) => String(w.internalId).replace(/[^0-9a-f]/gi, "").slice(0, 16).toLowerCase() === id);

const area = (w) => workspace.clientArea(KWin.MaximizeArea, w);
function snap(w, side) {
    const a = area(w), width = a.width / 2;
    w.setMaximize(false, false);
    w.frameGeometry = { x: a.x + side * width, y: a.y, width, height: a.height };
}
function shift(w, step) {
    const all = workspace.screens.slice().sort((a, b) => a.geometry.x - b.geometry.x || a.geometry.y - b.geometry.y);
    const at = all.findIndex((s) => s.name === w.output.name);
    workspace.sendClientToScreen(w, all[(at + step + all.length) % all.length]);
}
const operations = {
    minimize(w) { w.minimized = true; },
    maximize(w) { w.minimized = false; w.setMaximize(true, true); },
    restore(w) { w.minimized = false; w.setMaximize(false, false); },
    toggle_maximize(w) { const on = w.maximizeMode !== 3; w.setMaximize(on, on); },
    toggle_topmost(w) { w.keepAbove = !w.keepAbove; },
    close(w) { w.closeWindow(); },
    snap_left(w) { snap(w, 0); },
    snap_right(w) { snap(w, 1); },
    center(w) {
        const a = area(w), g = w.frameGeometry;
        w.frameGeometry = { x: a.x + (a.width - g.width) / 2, y: a.y + (a.height - g.height) / 2, width: g.width, height: g.height };
    },
    next_monitor(w) { shift(w, 1); },
    prev_monitor(w) { shift(w, -1); },
};

// 答复 1 = 刚切换过来，0 = 本来就在前台，-1 = 窗口已不在
function activate(number, w) {
    const switched = w && workspace.activeWindow !== w;
    if (switched) workspace.activeWindow = w;
    send("Activated", number + " " + (!w || workspace.activeWindow !== w ? -1 : switched ? 1 : 0));
}

// 只有在角落停稳才跨进程询问窗口。缓存屏幕矩形，避免每次移动都查询 KWin。
let displays = [], radius = 0, corner = null;
const dwell = new QTimer();
dwell.singleShot = true;
function checkCorner() {
    const p = workspace.cursorPos;
    let hit = null;
    for (const g of displays) {
        const x = p.x - g.x, y = p.y - g.y;
        if (x < 0 || y < 0 || x >= g.width || y >= g.height) continue;
        const right = g.width - 1 - x, bottom = g.height - 1 - y;
        if (Math.min(x, right) <= radius && Math.min(y, bottom) <= radius)
            hit = g.name + ":" + (x < right) + ":" + (y < bottom);
        break;
    }
    if (hit === corner) return;
    corner = hit;
    if (hit && !tracking) dwell.start();
    else dwell.stop();
}
dwell.timeout.connect(() => {
    if (tracking) return;
    const p = workspace.cursorPos;
    send("Corner", p.x + " " + p.y, describe(workspace.windowAt(p, 1)[0]), describe(workspace.activeWindow));
});

const commands = {
    corners(size, delay) {
        if (radius) workspace.cursorPosChanged.disconnect(checkCorner);
        radius = Number(size);
        dwell.stop();
        dwell.interval = Number(delay);
        corner = null;
        if (radius) workspace.cursorPosChanged.connect(checkCorner);
    },
    keep() {},
    begin(number) {
        const p = workspace.cursorPos;
        send("Begin", number + " " + p.x + " " + p.y, describe(workspace.windowAt(p, 1)[0]), describe(workspace.activeWindow));
        track(true);
    },
    end(number) {
        track(false);
        const p = workspace.cursorPos;
        send("End", number + " " + p.x + " " + p.y);
    },
    activate(number, id) { activate(number, find(id)); },
    activate_app(number, encoded) {
        const name = decodeURIComponent(encoded).toLowerCase();
        const same = (w) => [w.desktopFileName, w.resourceClass, w.resourceName].some((n) => String(n).toLowerCase() === name);
        activate(number, workspace.stackingOrder.filter((w) => w.normalWindow && same(w)).pop());
    },
    refocus(pid, id) {
        const w = find(id), active = workspace.activeWindow;
        if (w && !w.minimized && active && String(active.pid) === pid) workspace.activeWindow = w;
    },
    window(operation, id) {
        const w = find(id);
        if (w) operations[operation](w);
    },
};

// 主进程被暂停过久等情况下那次调用已经超时、不会再有回调：重新挂起一个。平时每 15 秒就有答复，不会触发
const lost = new QTimer();
lost.singleShot = true;
lost.interval = 30000;
function wait() {
    lost.start();
    send("Wait", (names) => {
        for (const command of names.split(" ")) {
            const [name, ...args] = command.split(":");
            try {
                commands[name](...args);
            } catch (e) {
                print("mousetroke: " + command + ": " + e); // 单个命令出错不能断掉反向通道
            }
        }
        wait();
    });
}
lost.timeout.connect(wait);

function screens() {
    displays = workspace.screens.map((s) => {
        const g = s.geometry, a = workspace.clientArea(KWin.MaximizeArea, s, workspace.currentDesktop);
        return { name: s.name, scale: s.devicePixelRatio, x: g.x, y: g.y, width: g.width, height: g.height, work: [a.x, a.y, a.width, a.height] };
    });
    send("Screens", JSON.stringify(displays));
}

workspace.screensChanged.connect(screens);
workspace.virtualScreenGeometryChanged.connect(screens);
screens();
wait();
