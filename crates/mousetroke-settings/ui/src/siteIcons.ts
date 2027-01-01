import { useEffect, useState } from "react";
import { api } from "./api";
import { menuSites } from "./menuIcon";
import type { Config } from "./types";

// 网站图标（#328）：打开设置和改完网址后在后台取，解码成 64×64 的 PNG 存在本机，弹出菜单只读存下的文件。
// 只有域名会发出去；取不到就显示首字色块，下次打开设置再试。

const SIZE = 64;
/** 同时取几个。 */
const PARALLEL = 4;

export interface SiteIcon {
  url: string;
  /** 整体偏暗：深色界面里垫一块浅色底。 */
  dark: boolean;
}

const cache = new Map<string, SiteIcon>();
const tried = new Set<string>();
const listeners = new Set<() => void>();

async function put(host: string, url: string) {
  const { data } = (await draw(url)).getImageData(0, 0, SIZE, SIZE);
  cache.set(host, { url, dark: isDark(data) });
  listeners.forEach((l) => l());
}

/** 本机存下的网站图标；没有时为 undefined。 */
export function useSiteIcon(host: string | undefined): SiteIcon | undefined {
  const [, refresh] = useState(0);
  useEffect(() => {
    const listener = () => refresh((n) => n + 1);
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, []);
  return host ? cache.get(host) : undefined;
}

/** RGBA 像素里不透明部分的平均亮度低于 64；与 mousetroke-labs menu.rs 的 is_dark 同一规则。 */
export function isDark(data: ArrayLike<number>): boolean {
  let light = 0, alpha = 0;
  for (let i = 0; i < data.length; i += 4) {
    light += (data[i] * 0.299 + data[i + 1] * 0.587 + data[i + 2] * 0.114) * data[i + 3];
    alpha += data[i + 3];
  }
  return light < alpha * 64;
}

/** 图片（多是 ICO）画进 64×64，按比例居中。 */
function draw(src: string): Promise<CanvasRenderingContext2D> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onerror = reject;
    img.onload = () => {
      const [w, h] = [img.naturalWidth || SIZE, img.naturalHeight || SIZE];
      const k = SIZE / Math.max(w, h);
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = SIZE;
      const ctx = canvas.getContext("2d")!;
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(img, (SIZE - w * k) / 2, (SIZE - h * k) / 2, w * k, h * k);
      resolve(ctx);
    };
    img.src = src;
  });
}

async function fetchOne(host: string) {
  const source = await api.fetchSiteIcon(host);
  if (!source) return;
  const png = (await draw(source)).canvas.toDataURL("image/png");
  await put(host, png);
  await api.saveSiteIcon(host, png);
}

/** 读出本机存下的图标，再补齐没有的和旧的；每个网站在这次打开设置期间只取一次。 */
export async function syncSiteIcons(hosts: string[]) {
  const todo = hosts.filter((h) => !tried.has(h));
  if (!todo.length) return;
  todo.forEach((h) => tried.add(h));
  const saved = await api.siteIcons(todo).catch(() => null);
  if (!saved) return;
  for (const [host, icon] of Object.entries(saved)) if (icon.url) void put(host, icon.url).catch(() => {});
  const queue = Object.keys(saved).filter((h) => saved[h].stale);
  const worker = async () => {
    for (let host = queue.shift(); host; host = queue.shift()) await fetchOne(host).catch(() => {});
  };
  await Promise.all(Array.from({ length: PARALLEL }, worker));
}

/** 配置里的网站变了就同步；正在输入网址时等输完（离开输入框），不拿打到一半的域名去取。 */
export function useSiteIconSync(config: Config) {
  const key = menuSites(config).join("\n");
  useEffect(() => {
    if (!key) return;
    const run = () => void syncSiteIcons(key.split("\n"));
    if (!document.activeElement?.matches("input, textarea")) return run();
    document.addEventListener("focusout", run, { once: true });
    return () => document.removeEventListener("focusout", run);
  }, [key]);
}
