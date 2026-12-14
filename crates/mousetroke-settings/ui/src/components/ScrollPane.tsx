import { useLayoutEffect, useRef, type ReactNode } from "react";

/** 保留原生滚动与键盘导航。渐隐只出现在还有内容的一端，浮动滑块不挤占列表宽度。 */
export function ScrollPane({ className, children, onContextMenu }: { className: string; children: ReactNode; onContextMenu?: (e: React.MouseEvent<HTMLDivElement>) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLDivElement>(null);
  const drag = useRef<{ start: number; top: number } | null>(null);

  useLayoutEffect(() => {
    const el = box.current!;
    const bar = thumb.current!;
    const frame = el.parentElement!;
    let timer: number;
    const measure = () => {
      const { clientHeight: height, scrollHeight, scrollTop } = el;
      const max = scrollHeight - height;
      frame.classList.toggle("has-above", scrollTop > 1);
      frame.classList.toggle("has-below", scrollTop < max - 1);
      bar.hidden = max <= 1;
      if (max <= 1) return;
      const size = Math.max(24, height * height / scrollHeight);
      bar.style.height = size + "px";
      bar.style.transform = `translateY(${scrollTop * (height - size) / max}px)`;
    };
    const scroll = () => {
      measure();
      frame.classList.add("moving");
      window.clearTimeout(timer);
      timer = window.setTimeout(() => frame.classList.remove("moving"), 650);
    };
    measure();
    const observer = typeof ResizeObserver !== "undefined" ? new ResizeObserver(measure) : null;
    observer?.observe(el);
    observer?.observe(el.firstElementChild!);
    el.addEventListener("scroll", scroll, { passive: true });
    const wheel = (e: WheelEvent) => {
      if (e.ctrlKey) return;
      const scale = e.deltaMode === 1 ? 32 : e.deltaMode === 2 ? el.clientHeight : 1;
      el.scrollTop += e.deltaY * scale;
      e.preventDefault();
    };
    bar.addEventListener("wheel", wheel, { passive: false });
    return () => {
      observer?.disconnect();
      el.removeEventListener("scroll", scroll);
      bar.removeEventListener("wheel", wheel);
      window.clearTimeout(timer);
    };
  }, []);

  return (
    <div className={`scroll-frame ${className}`} onContextMenu={onContextMenu}>
      <div ref={box} className="scroll-view"><div className="scroll-content">{children}</div></div>
      <div ref={thumb} className="scroll-thumb" aria-hidden
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          drag.current = { start: e.clientY, top: box.current!.scrollTop };
        }}
        onPointerMove={(e) => {
          if (!drag.current) return;
          const el = box.current!;
          const travel = el.clientHeight - e.currentTarget.offsetHeight;
          if (travel > 0) el.scrollTop = drag.current.top + (e.clientY - drag.current.start) * (el.scrollHeight - el.clientHeight) / travel;
        }}
        onLostPointerCapture={() => { drag.current = null; }}
      />
    </div>
  );
}
