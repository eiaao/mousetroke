// 搜索框的文字匹配：和“显示手势列表”面板同一规则（mousetroke-core cheatsheet::rank）。

/** 汉字 → 不带声调的读音（多音字全部列出）；后端启动后给一次，拿到之前只按文字匹配。 */
let readings = new Map<string, string[]>();

export function initPinyin(table: Record<string, string[]>) {
  readings = new Map(Object.entries(table));
}

/**
 * 名称是否匹配搜索词：不区分大小写的子串；汉字还可以用拼音（多音字任一读音），
 * 每个字打全拼或声母首字母（zh/ch/sh 可打两个字母），最后一个字可以只打一半；搜索词里的空格可省略。
 */
export function matchText(label: string, query: string): boolean {
  return matchRange(label, query) !== null;
}

/** 同 `matchText`，返回命中的是名称里的哪几个字：[起, 止)。 */
export function matchRange(label: string, query: string): [number, number] | null {
  const l = Array.from(label.toLowerCase());
  const q = Array.from(query.toLowerCase());
  // failed[li * (q + 1) + qi]：从名称第 li 个字、搜索词第 qi 个字符起已确认匹配不上
  const failed = new Uint8Array((l.length + 1) * (q.length + 1));
  let end = 0;
  const consume = (li: number, qi: number): boolean => {
    if (qi === q.length) {
      end = li;
      return true;
    }
    const key = li * (q.length + 1) + qi;
    if (li === l.length || failed[key]) return false;
    const hit =
      (q[qi] === l[li] && consume(li + 1, qi + 1)) ||
      (q[qi] === " " && consume(li, qi + 1)) ||
      (readings.get(l[li]) ?? []).some((reading) => {
        const initial = reading[1] === "h" && "zcs".includes(reading[0]) ? 2 : 1;
        for (let k = 1; k <= Math.min(reading.length, q.length - qi); k++) {
          if (q[qi + k - 1] !== reading[k - 1]) return false;
          // 打到搜索词末尾时允许半个音节；中间只能是全拼或声母
          if ((qi + k === q.length || k === reading.length || k <= initial) && consume(li + 1, qi + k)) return true;
        }
        return false;
      });
    if (!hit) failed[key] = 1;
    return hit;
  };
  for (let start = 0; start < Math.max(l.length, 1); start++) if (consume(start, 0)) return [start, end];
  return null;
}
