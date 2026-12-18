import assert from "node:assert/strict";
import { after, test } from "node:test";
import { createServer } from "vite";
import { act, createElement, useState } from "react";
import { JSDOM } from "jsdom";

const server = await createServer({ server: { middlewareMode: true, hmr: false, ws: false }, appType: "custom" });
after(() => server.close());
const dom = new JSDOM("<!doctype html><body></body>", { url: "http://localhost/" });
Object.assign(globalThis, { window: dom.window, document: dom.window.document, localStorage: dom.window.localStorage,
  location: dom.window.location, IS_REACT_ACT_ENVIRONMENT: true });
Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
const { createRoot } = await import("react-dom/client");
const { Labs } = await server.ssrLoadModule("/src/components/Labs.tsx");
const { t } = await server.ssrLoadModule("/src/i18n/index.ts");
after(() => dom.window.close());

test("Pet can mirror real keys with text and bubbles off, and old shared settings stay stable", async () => {
  const host = document.createElement("div");
  const app = createRoot(host);
  let saved;
  const render = () => app.render(createElement(Labs, { value: saved, onChange(v) { saved = v; render(); } }));
  const click = selector => act(() => host.querySelector(selector).click());
  const mode = () => host.querySelector('.labs-settings select option[value="all"]').parentElement;
  const choose = value => act(() => {
    mode().value = value;
    mode().dispatchEvent(new window.Event("change", { bubbles: true }));
  });
  const modal = () => host.querySelector('[role="dialog"]');
  const accept = () => click('[role="dialog"] .primary');
  try {
    await act(() => { render(); });
    await click(".labs-feature input");
    await accept();
    await click(".labs-basics input");
    assert.equal(mode().getAttribute("aria-label"), t("labs.pet_mode"));
    assert.equal(mode().querySelector('option[value="all"]').textContent, t("labs.actual_keys"));
    await choose("all");
    assert.ok(modal().textContent.includes(t("labs.pet_expose")));
    await click('[role="dialog"] footer button');
    assert.equal(mode().value, "shortcuts");
    await choose("all");
    await accept();
    assert.equal(saved.pet.key_mode, "all");
    assert.equal(saved.pet.show_keys, false);
    assert.equal(saved.keyviz.enabled, false);
    assert.equal(saved.keyviz.mode, "shortcuts");
    assert.equal(host.querySelector('svg[role="img"] g[aria-label]'), null);
    assert.equal(host.querySelectorAll('svg[role="img"] [fill="#18c8ff"]').length, 1);
    await click(".labs-feature input");
    await click(".labs-feature input");
    assert.equal(modal(), null);
    assert.equal(mode().value, "all");
    // A saved shared setting must not follow subsequent overlay edits.
    const legacy = structuredClone(saved);
    delete legacy.pet.key_mode;
    legacy.keyviz.mode = "controls";
    legacy.excluded_apps = ["iTerm2", "my-app"];
    saved = legacy;
    await act(() => { render(); });
    assert.equal(mode().value, "controls");
    await click(".labs-feature:nth-of-type(2) button"); // 按键显示
    await choose("shortcuts");
    assert.equal(saved.pet.key_mode, "controls");
    assert.equal(saved.keyviz.mode, "shortcuts");
    assert.deepEqual(saved.excluded_apps, ["iTerm2", "my-app"]);
  } finally {
    await act(() => { app.unmount(); });
  }
});

test("Labs prompts, independent switches, swaps and reset", async () => {
  const host = document.createElement("div");
  // A button only submits a form that is connected to the document.
  document.body.append(host);
  const app = createRoot(host);
  let saved;
  function Harness() {
    const [value, set] = useState();
    return createElement(Labs, { value, onChange(v) { saved = v; set(v); } });
  }
  try {
    await act(() => app.render(createElement(Harness)));
    const modal = () => host.querySelector('[role="dialog"]');
    const click = node => act(() => node.click());
    const toggle = name => [...host.querySelectorAll(".switch, .wardrobe-visible")]
      .find(s => s.getAttribute("aria-label") === t("labs." + name));
    const panel = name => click([...host.querySelectorAll(".labs-feature button")]
      .find(b => b.querySelector("strong").textContent === t("labs." + name)));
    const advanced = () => host.querySelector(".labs-advanced");
    assert.ok(toggle("show_keys").checked);
    assert.ok(!toggle("click_through").checked);
    assert.equal(advanced().open, false);
    assert.equal(host.querySelector(".labs-exclusions").open, false);
    assert.equal(host.querySelector(".labs-key-preview"), null);
    await panel("keyviz");
    assert.equal(host.querySelector(".wardrobe"), null);
    assert.ok(toggle("collapse").checked);
    assert.equal(saved, undefined);
    await click(toggle("keyviz"));
    assert.ok(modal().textContent.includes(t("labs.warning")));
    await click(modal().querySelector("footer button"));
    assert.equal(saved, undefined);
    await click(toggle("keyviz"));
    await click(modal().querySelector(".primary"));
    assert.equal(saved.keyviz.enabled, true);
    assert.equal(saved.keyviz.rows, 1);
    const defaults = ["1Password", "Bitwarden", "KeePass", "KeePassXC", "Dashlane", "Enpass"];
    assert.deepEqual(saved.excluded_apps, defaults);
    assert.equal(host.querySelectorAll(".labs-key-preview kbd").length, 1);
    await click(advanced().querySelector("summary"));
    const rows = advanced().querySelector('input[type=range][max="6"]');
    await act(() => {
      Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value").set.call(rows, "6");
      rows.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    assert.equal(saved.keyviz.rows, 6);
    assert.equal(host.querySelectorAll(".labs-key-preview kbd").length, 6);
    const position = host.querySelector('option[value="bottom_center"]').parentElement;
    await act(() => { position.value = "bottom_center"; position.dispatchEvent(new window.Event("change", { bubbles: true })); });
    assert.equal(saved.keyviz.position, "bottom_center");
    await click(toggle("pet"));
    const bubble = () => host.querySelector('svg[role="img"] g[aria-label]');
    assert.ok(bubble());
    await click(toggle("show_keys"));
    assert.equal(saved.pet.show_keys, false);
    assert.equal(bubble(), null);
    await click(advanced().querySelector("summary"));
    assert.equal(advanced().open, true);
    await click(toggle("click_through"));
    assert.equal(saved.pet.click_through, true);
    assert.equal(saved.keyviz.enabled, true);
    assert.equal(saved.pet.enabled, true);
    assert.equal(modal(), null);
    await panel("keyviz");
    assert.equal(advanced().open, false);
    const mode = host.querySelector(".labs-settings select");
    const choose = () => act(() => { mode.value = "all"; mode.dispatchEvent(new window.Event("change", { bubbles: true })); });
    await choose();
    assert.ok(modal().textContent.includes(t("labs.expose")));
    await click(modal().querySelector("footer button"));
    assert.equal(saved.keyviz.mode, "shortcuts");
    await choose();
    await click(modal().querySelector(".primary"));
    assert.equal(saved.keyviz.mode, "all");
    assert.equal(saved.pet.key_mode, "shortcuts");
    await click(toggle("pet"));
    assert.equal(saved.pet.enabled, false);
    await click(toggle("pet"));
    assert.equal(modal(), null);
    assert.equal(saved.pet.enabled, true);
    await click(toggle("keyviz"));
    assert.equal(saved.keyviz.mode, "all");
    assert.equal(saved.keyviz.enabled, false);
    assert.equal(saved.pet.enabled, true);
    await click(toggle("keyviz"));
    assert.equal(modal(), null);
    assert.equal(saved.keyviz.enabled, true);
    assert.equal(saved.keyviz.mode, "all");
    await panel("pet");
    assert.equal(toggle("show_keys").checked, false);
    const options = () => host.querySelectorAll(".labs-parts button");
    const selectItem = async (parent, label) => click([...host.querySelectorAll(parent + " button")].find(
      b => (b.getAttribute("aria-label") || b.textContent).startsWith(t("labs." + label))));
    const slot = name => selectItem(".wardrobe-slots", name);
    const filter = name => selectItem(".wardrobe-tools", name);
    assert.equal(options().length, 0);
    await slot("character");
    assert.equal(options().length, 27);
    await act(() => options()[0].dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    assert.equal(options().length, 0);
    await slot("character");
    assert.equal(options().length, 27);
    await filter("dolls");
    assert.equal(options().length, 12);
    const preview = () => host.querySelector('svg[role="img"] image').getAttribute("href");
    const start = preview();
    await act(() => options()[0].dispatchEvent(new window.MouseEvent("mouseover", { bubbles:true })));
    assert.notEqual(start, preview());
    assert.equal(saved.pet.character, "niangao-cat");
    await act(() => options()[0].dispatchEvent(new window.MouseEvent("mouseout", { bubbles:true })));
    assert.equal(start, preview());
    const moods = () => host.querySelectorAll(".wardrobe-moods button");
    for (const id of ["chatgpt", "claude"]) {
      await selectItem(".labs-parts", id);
      assert.equal(saved.pet.character, id);
      assert.equal(moods().length, 7);
      assert.equal(moods()[0].getAttribute("aria-pressed"), "true");
      const beforePreview = JSON.stringify(saved);
      const poses = new Set();
      for (const button of moods()) {
        await click(button);
        assert.equal(button.getAttribute("aria-pressed"),"true");
        const art = host.querySelector('.wardrobe-expressions [data-active=true] image[filter]');
        const cover = button === moods()[6];
        assert.ok(art.getAttribute("href").includes(id + (cover ? "-cover.png" : "-moods.png")));
        if (cover) assert.equal(host.querySelector('svg[role="img"] [fill="#18c8ff"]'), null);
        poses.add(art.parentElement.getAttribute("viewBox"));
      }
      assert.equal(poses.size, 7);
      assert.equal(JSON.stringify(saved), beforePreview);
    }
    await click(host.querySelectorAll(".wardrobe-stage button")[0]);
    assert.equal(saved.pet.character, "mistral");
    assert.equal(moods().length, 7);
    assert.equal(moods()[0].getAttribute("aria-pressed"), "true");
    await selectItem(".labs-parts","doubao");
    assert.equal(saved.pet.character,"doubao");
    await filter("variants");
    assert.equal(options().length, 6);
    await click(options()[0]);
    assert.equal(saved.pet.character, "chatgpt-pearl");
    await click(moods()[4]);
    assert.equal(host.querySelectorAll(".wardrobe-expressions [data-active=true] image[filter]").length, 3);
    await filter("dogs");
    assert.equal(options().length, 3);
    await click(options()[0]);
    assert.equal(saved.pet.character, "mugi-shiba");
    assert.equal(moods().length, 7);
    assert.equal(moods()[0].getAttribute("aria-pressed"), "true");
    const faces = new Set();
    for (const button of moods()) {
      await click(button);
      const face = host.querySelector(".wardrobe-expressions [data-active=true] svg");
      faces.add(face.getAttribute("viewBox"));
    }
    assert.equal(faces.size, 7);
    assert.equal(host.querySelectorAll('svg[role="img"] [data-cover-paws] image').length, 2);
    await click(toggle("show_keys"));
    assert.equal(bubble(), null);
    await click(moods()[0]);
    assert.ok(bubble());
    await click(toggle("show_keys"));
    await filter("cats");
    assert.equal(options().length, 3);
    await filter("friends");
    await click(options()[0]);
    await slot("board");
    assert.equal(options().length, 9);
    assert.ok(options()[0].querySelectorAll("rect").length >= 60);
    await filter("dark");
    assert.equal(options().length, 4);
    // Vite may return an inline data URL instead of a file path.
    const layer = i => options()[i].querySelector("image").getAttribute("href");
    const boardSrc = layer(0);
    await click(options()[0]);
    await slot("mouse");
    assert.equal(options().length, 7);
    await click(options()[3]);
    assert.equal(saved.pet.mouse, "sage-mouse");
    await slot("pad");
    assert.equal(options().length, 7);
    await click(options()[6]);
    assert.equal(saved.pet.pad, "abyss-pad");
    assert.equal(saved.pet.mouse, "sage-mouse");
    await slot("mouse");
    const mouseSrc = layer(1);
    await click(options()[1]);
    await slot("pad");
    const padSrc = layer(1);
    await click(options()[1]);
    assert.deepEqual([saved.pet.character, saved.pet.mouse, saved.pet.pad, saved.pet.board],
      ["manman-capybara", "midnight", "mint", "obsidian"]);
    const images = () => [...host.querySelectorAll('svg[role="img"] image')].map(el => el.getAttribute("href"));
    assert.ok(mouseSrc && padSrc && boardSrc);
    assert.equal(toggle("show_mouse").getAttribute("aria-pressed"), "true");
    assert.equal(toggle("show_pad").getAttribute("aria-pressed"), "true");
    for (const [name, mouse, pad] of [
      ["show_mouse", false, true], ["show_pad", false, false],
      ["show_mouse", true, false], ["show_pad", true, true],
    ]) {
      await click(toggle(name));
      assert.equal(saved.pet.show_mouse, mouse);
      assert.equal(saved.pet.show_pad, pad);
      assert.equal(toggle("show_mouse").getAttribute("aria-pressed"), String(mouse));
      assert.equal(toggle("show_pad").getAttribute("aria-pressed"), String(pad));
      assert.equal(images().includes(mouseSrc), mouse);
      assert.equal(images().includes(padSrc), pad);
      assert.ok(images().includes(boardSrc));
      assert.equal(saved.pet.mouse, "midnight");
      assert.equal(saved.pet.pad, "mint");
    }
    assert.ok(host.querySelector('svg[role="img"] image').getAttribute("href"));
    await click(host.querySelector(".labs-exclusions summary"));
    const tags = () => host.querySelectorAll(".labs-tags button");
    const count = tags().length;
    const manual = host.querySelector(".labs-exclusions input");
    await act(() => {
      Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value").set.call(manual, "WindowsTerminal");
      manual.dispatchEvent(new window.Event("input", { bubbles: true }));
    });
    await click(host.querySelector(".labs-exclusions form button"));
    assert.deepEqual(saved.excluded_apps, [...defaults, "WindowsTerminal"]);
    await click(toggle("show_keys"));
    assert.deepEqual(saved.excluded_apps, [...defaults, "WindowsTerminal"]);
    await click(tags()[count]);
    await click(tags()[0]);
    assert.equal(tags().length, count - 1);
    assert.equal(host.querySelector(".labs-exclusions summary span").textContent, String(count - 1));
    await click(host.querySelector(".labs-reset"));
    assert.ok(modal().textContent.includes(t("labs.reset_hint")));
    await click(modal().querySelector("footer button"));
    assert.equal(saved.pet.mouse, "midnight");
    await click(host.querySelector(".labs-reset"));
    await click(modal().querySelector(".primary"));
    assert.equal(saved, undefined);
    assert.equal(toggle("keyviz").checked, false);
    assert.equal(toggle("pet").checked, false);
    assert.equal(tags().length, count);
    assert.equal(host.querySelector(".labs-exclusions").open, false);
    assert.equal(options().length, 0);
    await click(moods()[4]);
    assert.ok(host.querySelector(".wardrobe-stage output").textContent.includes(t("labs.mood_bonus")));
    assert.equal(saved, undefined);
  } finally {
    await act(() => { app.unmount(); });
    host.remove();
  }
});

test("Floating button turns on without the key privacy prompt and has its own settings", async () => {
  const host = document.createElement("div");
  document.body.append(host);
  const app = createRoot(host);
  let saved;
  function Harness() {
    const [value, set] = useState();
    return createElement(Labs, { value, onChange(v) { saved = v; set(v); } });
  }
  try {
    await act(() => app.render(createElement(Harness)));
    const click = node => act(() => node.click());
    const toggle = name => [...host.querySelectorAll(".switch")].find(s => s.getAttribute("aria-label") === t("labs." + name));
    const groups = [...host.querySelectorAll(".labs-group")].map(h => h.textContent);
    assert.deepEqual(groups, [t("labs.group_display"), t("labs.group_input")]);
    await click(toggle("floater"));
    assert.equal(host.querySelector('[role="dialog"]'), null, "悬浮按钮不显示输入内容，不弹隐私确认");
    assert.equal(saved.floater.enabled, true);
    assert.equal(saved.acknowledged, false);
    await click([...host.querySelectorAll(".labs-feature button")].find(b => b.querySelector("strong").textContent === t("labs.floater")));
    assert.ok(host.querySelector(".labs-floater-preview"));
    assert.equal(host.querySelector(".labs-exclusions"), null, "排除列表只在按键类功能里");
    const size = host.querySelector(`.labs-settings select[aria-label="${t("labs.size")}"]`);
    await act(() => {
      size.value = "large";
      size.dispatchEvent(new window.Event("change", { bubbles: true }));
    });
    assert.equal(saved.floater.size, 2);
    await click(toggle("floater_lock"));
    assert.equal(saved.floater.locked, true);
    assert.equal(saved.pet.enabled, false, "其他功能不受影响");
  } finally {
    act(() => app.unmount());
    host.remove();
  }
});
