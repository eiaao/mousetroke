// 自定义分组图标的裁剪（#193）：正方形取景框里移动、缩放图片，输出 ICON_OUT 见方的 PNG。

/** 取景框边长（界面像素）。 */
export const CROP_VIEW = 240;
/** 输出图标边长：侧栏 16、详情页 28，按 2 倍屏和更高缩放留足。 */
export const ICON_OUT = 128;
/** 自定义图标在配置里的前缀：只认重新绘制出的 PNG。 */
export const ICON_DATA_PREFIX = "data:image/png;base64,";

/** 图片左上角在取景框里的位置，与每个图片像素在界面上的大小。 */
export type Crop = { scale: number; x: number; y: number };

function limits(w: number, h: number) {
  const cover = CROP_VIEW / Math.min(w, h);
  return { min: CROP_VIEW / Math.max(w, h), max: cover * 8, cover };
}

/** 某一边：比取景框大时不许露出空白，比取景框小时不许移出框外。 */
function clampAxis(pos: number, size: number): number {
  const [lo, hi] = size >= CROP_VIEW ? [CROP_VIEW - size, 0] : [0, CROP_VIEW - size];
  return Math.min(hi, Math.max(lo, pos));
}

function clamped(c: Crop, w: number, h: number): Crop {
  return { scale: c.scale, x: clampAxis(c.x, w * c.scale), y: clampAxis(c.y, h * c.scale) };
}

/** 打开时：短边刚好铺满取景框，居中。 */
export function initialCrop(w: number, h: number): Crop {
  const scale = limits(w, h).cover;
  return { scale, x: (CROP_VIEW - w * scale) / 2, y: (CROP_VIEW - h * scale) / 2 };
}

export function moveCrop(c: Crop, w: number, h: number, dx: number, dy: number): Crop {
  return clamped({ ...c, x: c.x + dx, y: c.y + dy }, w, h);
}

/** 缩放到 scale（限制在“整张放得下”到“铺满的 8 倍”之间），取景框里 (cx, cy) 处的图片位置不动。 */
export function zoomCrop(c: Crop, w: number, h: number, scale: number, cx: number, cy: number): Crop {
  const { min, max } = limits(w, h);
  const s = Math.min(max, Math.max(min, scale));
  const k = s / c.scale;
  return clamped({ scale: s, x: cx - (cx - c.x) * k, y: cy - (cy - c.y) * k }, w, h);
}

/** 缩放滑块的取值范围。 */
export function cropLimits(w: number, h: number): { min: number; max: number } {
  const { min, max } = limits(w, h);
  return { min, max };
}

/** 整张图片画到输出画布上的位置和大小（输出像素）；`out` 为输出边长。 */
export function outputRect(c: Crop, w: number, h: number, out = ICON_OUT): { x: number; y: number; w: number; h: number } {
  const k = out / CROP_VIEW;
  return { x: c.x * k, y: c.y * k, w: w * c.scale * k, h: h * c.scale * k };
}
