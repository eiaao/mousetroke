import { useRef, useState } from "react";
import { t } from "../i18n";

/** 列表里改名的输入框：回车或点别处保存，Esc 取消，清空或没变不改（#193）。 */
export function RenameInput({ initial, onDone }: { initial: string; onDone: (name: string | null) => void }) {
  const [value, setValue] = useState(initial);
  const done = useRef(false);
  const finish = (name: string | null) => {
    if (done.current) return;
    done.current = true;
    const v = name?.trim();
    onDone(v && v !== initial ? v : null);
  };
  return (
    <input
      className="nav-rename"
      aria-label={t("ui.list.name_aria")}
      value={value}
      autoFocus
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setValue(e.target.value)}
      onBlur={() => finish(value)}
      // 按键只给输入框：外层列表的 Delete、空格、方向键等快捷键不能跟着触发
      onKeyDown={(e) => {
        e.stopPropagation();
        // 输入法选字时的回车只是上屏，不算确认
        if (e.nativeEvent.isComposing || e.keyCode === 229) return;
        if (e.key === "Enter") { e.preventDefault(); finish(value); }
        else if (e.key === "Escape") { e.preventDefault(); finish(null); }
      }}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      // 右键给系统的剪切、复制、粘贴菜单，不弹外层的分组或手势菜单
      onContextMenu={(e) => e.stopPropagation()}
    />
  );
}
