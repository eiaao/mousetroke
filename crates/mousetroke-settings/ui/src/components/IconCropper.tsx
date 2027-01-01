import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { Modal } from "./Dialogs";
import { CROP_VIEW, ICON_OUT, cropLimits, initialCrop, moveCrop, outputRect, zoomCrop, type Crop } from "../iconCrop";

/** 可上传的图片格式（#193）；GIF 不支持。 */
export const ICON_ACCEPT = "image/png,image/jpeg,image/webp,image/svg+xml,image/x-icon,image/vnd.microsoft.icon,.png,.jpg,.jpeg,.webp,.svg,.ico";

/**
 * 读出图片；没有固有尺寸的 SVG 按 512 见方画。读不出就报错，不换成默认图标。
 * 用 data: 地址：设置窗口的安全规则（tauri.conf.json 的 img-src）只放行 'self' 和 data:，blob: 会被拦下。
 */
export function loadImage(file: File): Promise<{ img: HTMLImageElement; w: number; h: number }> {
  const failed = () => new Error(t("ui.groups.icon_load_failed", { name: file.name }));
  return new Promise((resolve, reject) => {
    if (file.type === "image/gif" || /\.gif$/i.test(file.name)) return reject(failed());
    const reader = new FileReader();
    reader.onerror = () => reject(failed());
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const svg = file.type === "image/svg+xml" || /\.svg$/i.test(file.name);
        const w = img.naturalWidth || (svg ? 512 : 0);
        const h = img.naturalHeight || (svg ? 512 : 0);
        if (!w || !h) return reject(failed());
        resolve({ img, w, h });
      };
      img.onerror = () => reject(failed());
      img.src = reader.result as string;
    };
    reader.readAsDataURL(file);
  });
}

/** 选图标弹窗里的“上传图片”（#193）：选文件 → 裁剪 → PNG 图片数据。`cropper` 不为空时替换整个弹窗。 */
export function useIconUpload(onPick: (dataUrl: string) => void, onClose: () => void, options: { out?: number; previews?: number[] } = {}) {
  const file = useRef<HTMLInputElement>(null);
  const [image, setImage] = useState<{ img: HTMLImageElement; w: number; h: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const choose = () => file.current?.click();
  const fileInput = (
    <input ref={file} type="file" accept={ICON_ACCEPT} hidden onChange={(e) => {
      const f = e.target.files?.[0];
      e.target.value = "";
      if (!f) return;
      setError(null);
      loadImage(f).then(setImage, (err: Error) => setError(err.message));
    }} />
  );
  const cropper = image && (
    <Modal title={t("ui.groups.icon_crop_title")} onClose={onClose} onEscape={() => (setImage(null), true)}>
      {fileInput}
      <IconCropper key={image.img.src} {...image} {...options} onDone={onPick} onRechoose={choose} onCancel={() => setImage(null)} />
    </Modal>
  );
  return { choose, fileInput, error, cropper };
}

/** 正方形取景框：拖动移动、滚轮或滑块缩放；确定后画成 `out` 见方的 PNG（默认 ICON_OUT）。
 *  `previews` 为右侧预览的边长（分组图标是侧栏 28、16；悬浮按钮是三档大小）。
 *  `roundable` 时多一个「圆形裁切」选项：勾上后取景框显示圆形，输出时圆外透明。 */
export function IconCropper({ img, w, h, onDone, onRechoose, onCancel, out = ICON_OUT, previews = [28, 16], roundable = false }: { img: HTMLImageElement; w: number; h: number; onDone: (dataUrl: string) => void; onRechoose: () => void; onCancel: () => void; out?: number; previews?: number[]; roundable?: boolean }) {
  const [crop, setCrop] = useState<Crop>(() => initialCrop(w, h));
  const [round, setRound] = useState(false);
  const drag = useRef<{ x: number; y: number } | null>(null);
  const view = useRef<HTMLDivElement>(null);
  // 选图时原来的按钮被换掉，焦点会落到对话框外，Esc 就关不掉：每次换图把焦点放回来
  const rechoose = useRef<HTMLButtonElement>(null);
  useEffect(() => rechoose.current?.focus(), []);
  const { min, max } = cropLimits(w, h);

  // 滚轮缩放要阻止页面滚动，React 的 onWheel 是被动监听，只能手动挂
  useEffect(() => {
    const el = view.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      setCrop((c) => zoomCrop(c, w, h, c.scale * Math.exp(-e.deltaY / 400), e.clientX - r.left, e.clientY - r.top));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [w, h]);

  const imageAt = (size: number) => {
    const k = size / CROP_VIEW;
    return <img src={img.src} alt="" draggable={false} style={{ position: "absolute", left: crop.x * k, top: crop.y * k, width: w * crop.scale * k, height: h * crop.scale * k, maxWidth: "none" }} />;
  };
  const save = () => {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = out;
    const ctx = canvas.getContext("2d")!;
    ctx.imageSmoothingQuality = "high";
    if (round) {
      ctx.beginPath();
      ctx.arc(out / 2, out / 2, out / 2, 0, Math.PI * 2);
      ctx.clip();
    }
    const r = outputRect(crop, w, h, out);
    ctx.drawImage(img, r.x, r.y, r.w, r.h);
    onDone(canvas.toDataURL("image/png"));
  };

  return (
    <>
    <div className="modal-body icon-cropper">
      <p className="field-help">{t("ui.groups.icon_crop_help")}</p>
      <div className="icon-crop-main">
        <div
          ref={view}
          className={"icon-crop-view checker" + (round ? " round" : "")}
          style={{ width: CROP_VIEW, height: CROP_VIEW }}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            drag.current = { x: e.clientX, y: e.clientY };
          }}
          onPointerMove={(e) => {
            const d = drag.current;
            if (!d) return;
            drag.current = { x: e.clientX, y: e.clientY };
            setCrop((c) => moveCrop(c, w, h, e.clientX - d.x, e.clientY - d.y));
          }}
          onPointerUp={() => (drag.current = null)}
          onPointerCancel={() => (drag.current = null)}
        >
          {imageAt(CROP_VIEW)}
        </div>
        <div className="icon-crop-previews" aria-hidden>
          {previews.map((size) => (
            <span key={size} className={"icon-crop-preview checker" + (round ? " round" : "")} style={{ width: size, height: size }}>{imageAt(size)}</span>
          ))}
        </div>
      </div>
      <label className="icon-crop-zoom">
        <span>{t("ui.groups.icon_zoom")}</span>
        <input type="range" min={Math.log(min)} max={Math.log(max)} step={0.01} value={Math.log(crop.scale)}
          onChange={(e) => setCrop((c) => zoomCrop(c, w, h, Math.exp(Number(e.target.value)), CROP_VIEW / 2, CROP_VIEW / 2))} />
      </label>
      {roundable && <label className="icon-crop-round">
        <input type="checkbox" className="switch" checked={round} onChange={(e) => setRound(e.target.checked)} />
        <span>{t("ui.groups.icon_crop_round")}</span>
      </label>}
    </div>
    <footer className="modal-foot btn-row">
      <button ref={rechoose} type="button" className="btn" onClick={onRechoose}>{t("ui.groups.icon_rechoose")}</button>
      <span className="spacer" />
      <button type="button" className="btn" onClick={onCancel}>{t("common.cancel")}</button>
      <button type="button" className="btn primary" onClick={save}>{t("common.ok")}</button>
    </footer>
    </>
  );
}
