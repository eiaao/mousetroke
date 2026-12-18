import { memo, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { t, type MsgKey } from "../i18n";
import { isMac } from "../platform";
import type { LabsSettings } from "../types";
import parts from "../../../../mousetroke-labs/assets/pet/manifest.json";
import keyboards from "../../../../mousetroke-labs/assets/pet/foldpet-layouts.json";

const files = import.meta.glob<string>([
  "../../../../mousetroke-labs/assets/pet/**/*.{svg,png}",
  "!../../../../mousetroke-labs/assets/pet/characters/ai/*-reach.png",
], {
  eager: true, query: "?url", import: "default",
});
const src = (file: string) => files["../../../../mousetroke-labs/assets/pet/" + file];
const tr = (id: string) => t(("labs." + id) as MsgKey);

type Pet = LabsSettings["pet"];
type Board = typeof parts.board[number];
const pieces = { character: parts.characters, board: parts.board, mouse: parts.mouse, pad: parts.pad };
type Slot = keyof typeof pieces;
type Item = typeof pieces[Slot][number];
const filters: Record<Slot, string[]> = {
  character: ["catalog_all", "dolls", "variants", "cats", "dogs", "friends"],
  board: ["catalog_all", "light", "dark"],
  mouse: [], pad: [],
};

function image(file: string) {
  return <image key={file} href={src(file)} width="920" height="454" />;
}

// Synthetic input only. The bubble and highlighted keys use the same sample.
function keySample(pet: Pet) {
  if (pet.key_mode === "all") return { keys: ["KeyF"], label: "F" };
  if (pet.key_mode === "controls") return { keys: ["Escape"], label: "Esc" };
  return isMac() ? { keys: ["MetaLeft", "KeyC"], label: "⌘C" } : { keys: ["ControlLeft", "KeyC"], label: "Ctrl+C" };
}

// Preview and swatches share the physical layout, base key groups and accent keys.
function Keyboard({ board, pet, mini = false, covered = false }: { board: Board; pet: Pet; mini?: boolean; covered?: boolean }) {
  const layoutId = (pet.layout === "auto" ? "tkl" : pet.layout) + (pet.enter === "iso" ? "-iso" : "-ansi");
  const layout = keyboards.layouts[layoutId as keyof typeof keyboards.layouts] ?? keyboards.layouts["tkl-ansi"];
  const caps = (keyboards.keycaps[pet.legends as keyof typeof keyboards.keycaps] ?? keyboards.keycaps.us) as Record<string, string>;
  const [left, top, width, height] = layout.bounds;
  const dx = width / layout.units[0], dy = height / layout.units[1];
  const pressed = mini || covered ? [] : keySample(pet).keys;
  const capsLayer = <>
    <g transform={`translate(889 0) scale(${(width + 22) / 632} 1) translate(-889 0)`}>{image(board.layers[0])}</g>
    <g transform={`translate(${left} ${top})`}>
      {layout.keys.map(([code, x, y, w, h, shape]) => {
        const name = String(code), label = caps[name] ?? name.replace(/^(Key|Digit|Numpad)/, "");
        const plain = /^(Key|Digit|Numpad)/.test(name) || name === "Space";
        const fill = pressed.includes(name) ? "#18c8ff" : board.colors[board.accent.includes(name) ? 3 : plain ? 1 : 2];
        return <g key={name} transform={`translate(${+x * dx} ${+y * dy})`}>
          {shape === "iso"
            ? <polygon points={keyboards.isoEnterShapeU.map(([a,b]) => [a*dx,b*dy].join(",")).join(" ")} fill={fill} />
            : <rect x={1} y={1} width={+w*dx-2} height={+h*dy-2} rx={2} fill={fill} />}
          {!mini && label.length <= 3 && <text textAnchor="middle" x={+w*dx/2} y={+h*dy/2+4} fontSize={11} fill={board.colors[4]}>{label}</text>}
        </g>;
      })}
    </g>
  </>;
  if (!mini) return capsLayer;
  return <svg aria-hidden="true" viewBox={`${left-16} 300 ${width+32} 154`}>{capsLayer}</svg>;
}

type Character = typeof parts.characters[number];

const expressions = ["idle", "tap", "focus", "combo", "bonus", "sleep", "cover"] as const;
type Mood = typeof expressions[number];

function CompanionFace({ item, mood }: {item: Character; mood: Mood}) {
  return <svg x={220} y={70} width={300} height={200} overflow="hidden"
    viewBox={`${expressions.indexOf(mood)*300} 0 300 200`}>
    <image href={src(item.layers[4])} width={2100} height={200}/>
  </svg>;
}

// Same eye anchors and raised paws as the desktop renderer. The last
// cell of the companion face strip contains the closed eyelids.
function RaisedPaws({ item }: { item: Character }) {
  return <g data-cover-paws="" strokeLinecap="round">
    {item.anchors.eyes?.map(([x, y], i) => {
      const [sx, sy] = parts.anchors.shoulders[i];
      const side = i === 0 ? -1 : 1;
      const arm = `M${sx} ${sy} Q${sx + side * 32} 218 ${x} ${y}`;
      return <g key={i}>
        <path d={arm} fill="none" stroke="#1d2c53" strokeWidth={51}/>
        <path d={arm} fill="none" stroke={item.shade} strokeWidth={40}/>
        <path d={arm} fill="none" stroke={item.coat} strokeWidth={34} transform="translate(0 -3)"/>
        <image href={src(item.layers[1])} x={-36} y={-30} width={72} height={60}
          transform={`translate(${x} ${y}) rotate(${side * 150}) scale(1.22)`}/>
      </g>;
    })}
  </g>;
}

function Portrait({ item, mini = false, mood = "idle" }: {item: Character; mini?: boolean; mood?: Mood}) {
  if (!item.tile) {
    if (!mini) return <CompanionFace item={item} mood={mood}/>;
    return <svg aria-hidden="true" viewBox="166 0 408 291" overflow="hidden">
      {image(item.layers[0])}<CompanionFace item={item} mood={mood}/>
      {mood === "cover" && <RaisedPaws item={item}/>}
    </svg>;
  }
  const poses = item.moods;
  if (mood === "cover") {
    const height = parts.anchors.portraitBase[1];
    return <svg {...(mini ? {} : {x: poses.centerX - 224, y: 0, width: 448, height})}
      aria-hidden="true" viewBox={`0 0 448 ${height}`}>
      <image href={src(poses.cover)} width={448} height={height} filter="url(#labs-portrait-matte)"/>
    </svg>;
  }
  const [x,y,w,h] = mood === "idle" ? item.tile : poses[mood];
  const [atlasW, atlasH] = item.atlasSize;
  const height = parts.anchors.portraitBase[1];
  const side = expressions.indexOf(mood) - 1;
  const separate = poses.arms && side >= 0 && side < 4;
  const center = separate ? poses.activeX[side] : poses.centerX;
  const width = height * w / h;
  const crop = (rect: number[], size: number, left: number) => (
    <svg x={left} width={rect[2] * size} height={rect[3] * size} viewBox={rect.join(" ")} overflow="hidden">
      <image href={src(item.layers[0])} width={atlasW} height={atlasH} filter="url(#labs-portrait-matte)"/>
    </svg>
  );
  // The four active busts share a short sleeve. Show both hands at rest
  // using the same fingertip anchors as the desktop's reduced-motion pose.
  const arms = poses.arms;
  const [sx, sy, fx, fy] = poses.sleeves[0];
  return <svg {...(mini ? {} : {x: center - width/2, y: 0, width, height})}
    aria-hidden="true" viewBox={`${center-width/2} 0 ${width} ${height}`} overflow="hidden">
    {crop([x,y,w,h],height/h,center-width/2)}
    {separate && arms && [411,502].map((tip,i)=>{
      const angle = Math.atan2(41, 12-i) - Math.atan2(fy-sy,fx-sx);
      const degrees = Math.max(-.26,Math.min(.26,angle))*180/Math.PI;
      return <g key={tip} transform={`translate(${tip} 314) scale(${i ? -.8 : .8} .8) rotate(${degrees}) translate(${-fx} ${-fy})`}>
        {crop(arms[0],1,0)}
      </g>;
    })}
  </svg>;
}

function Expressions({ body, mood }: {body: Character; mood: Mood}) {
  return <g className="wardrobe-expressions" key={body.id}>
    {expressions.map(id => <g key={id} data-active={id === mood}>
      <Portrait item={body} mood={id}/>
    </g>)}
  </g>;
}

function Foreground({ body, mood }: {body: Character; mood: Mood}) {
  if (body.tile) return <Expressions body={body} mood={mood}/>;
  if (mood === "cover") return <RaisedPaws item={body}/>;
  return <>
    {image(body.layers[3])}
    {parts.anchors.restPaws.map(([x,y]) =>
      <image key={x} href={src(body.layers[1])} x={x-36} y={y-30} width="72" height="60" />)}
  </>;
}

function PetPreview({ pet, mood }: { pet: Pet; mood: Mood }) {
  const body = parts.characters.find(i => i.id === pet.character) ?? parts.characters[0];
  const board = parts.board.find(i => i.id === pet.board) ?? parts.board[0];
  const layer = (id: "mouse" | "pad") => (parts[id].find(i => i.id === pet[id]) ?? parts[id][0]).layers[0];
  return <svg viewBox="0 0 920 454" width={[230, 322, 460][pet.size]} role="img" aria-label={tr("preview")}>
    <defs>
      <filter id="labs-portrait-matte" colorInterpolationFilters="sRGB">
        <feComponentTransfer><feFuncA type="linear" slope="2.1" intercept="-1.054" /></feComponentTransfer>
      </filter>
    </defs>
    {!body.tile && <>{image(body.layers[0])}<Expressions body={body} mood={mood}/></>}
    {pet.show_pad !== false && image(layer("pad"))}
    {pet.show_mouse !== false && image(layer("mouse"))}
    <Keyboard board={board} pet={pet} covered={mood === "cover"}/>
    {pet.show_keys && mood !== "cover" && <g aria-label={tr("show_keys")}>
      <rect x={610} y={30} width={300} height={64} rx={32} fill="#057ebc" />
      <text textAnchor="middle" x={760} y={75} fontSize={36} fill="white">{keySample(pet).label}</text>
    </g>}
    <Foreground body={body} mood={mood}/>
  </svg>;
}


function Thumbnail({ item, slot, pet }: { item: Item; slot: Slot; pet: Pet }) {
  if ("series" in item) return item.tile ? <Portrait item={item} mini/> : <img alt="" draggable={false} src={src(item.layers[2])} />;
  if ("tone" in item) return <Keyboard board={item} pet={pet} mini />;
  return <svg aria-hidden="true" viewBox={slot === "mouse" ? "65 260 160 190" : "14 260 250 194"}>
    {image(item.layers[0])}
  </svg>;
}

function stepFocus(e: KeyboardEvent<HTMLButtonElement>) {
  const offset = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
  if (!offset) return;
  const buttons = Array.from(e.currentTarget.parentElement!.querySelectorAll("button"));
  e.preventDefault();
  buttons[(buttons.indexOf(e.currentTarget) + offset + buttons.length) % buttons.length].focus();
}

const icons = {
  visible: "M2 12Q12-3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0",
  close: "M6 6l12 12M18 6 6 18",
  hidden: "M3 3l18 18M10 5q7-1 12 7l-2 3M6 6q-3 2-4 6 7 11 16 6M9 9a4 4 0 0 0 6 6",
  prev: "m15 6-6 6 6 6", next: "m9 6 6 6-6 6", check: "m5 12 4 4L19 6",
};
function Icon({ name }: { name: keyof typeof icons }) {
  return <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={icons[name]}/></svg>;
}

export const Wardrobe = memo(function Wardrobe({ pet, onChange }: {
  pet: Pet; onChange: (next: Partial<Pet>) => void;
}) {
  const [open, setOpen] = useState<Slot>();
  const slot = open ?? "character";
  const triggers = useRef<Partial<Record<Slot, HTMLButtonElement | null>>>({});
  const choices = useRef<HTMLDivElement>(null);
  const [groups, setGroups] = useState<Partial<Record<Slot, string>>>({});
  const [trial, tryItem] = useState<string>();
  const [mood, setMood] = useState<Mood>("idle");
  const selected = parts.characters.find(c => c.id === pet.character);
  const group = groups[slot] ?? "catalog_all";
  const all: Item[] = pieces[slot];
  const items = all.filter(i => group === "catalog_all" || ("series" in i && i.series === group) ||
    ("tone" in i && i.tone === group));
  const current = all.find(i => i.id === (trial ?? pet[slot])) ?? all[0];
  const choose = (id: string) => {
    tryItem(undefined);
    if (slot === "character") setMood("idle");
    if (id !== pet[slot]) onChange({ [slot]: id });
  };
  const cycle = (delta: number) => {
    const at = items.findIndex(i => i.id === pet[slot]);
    const next = at < 0 ? (delta < 0 ? items.length - 1 : 0) : (at + delta + items.length) % items.length;
    choose(items[next].id);
  };
  const closePicker = () => {
    triggers.current[slot]?.focus();
    setOpen(undefined);
    tryItem(undefined);
  };
  useEffect(() => {
    const grid = choices.current;
    if (!grid) return;
    const selected = grid.querySelector<HTMLButtonElement>('[aria-pressed=true]');
    grid.scrollTop = selected?.offsetTop ?? 0;
    grid.scrollIntoView?.({ block: "nearest" });
  }, [open, group]);
  return <div className="wardrobe" onKeyDown={e => {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      closePicker();
    }
  }}>
    <div className="wardrobe-overview">
      <div className="wardrobe-stage">
        <button type="button" aria-label={tr("previous")} onClick={() => cycle(-1)}><Icon name="prev" /></button>
        <PetPreview pet={trial ? { ...pet, [slot]: trial } : pet}
          mood={slot === "character" && trial && trial !== pet.character ? "idle" : mood} />
        <button type="button" aria-label={tr("next")} onClick={() => cycle(1)}><Icon name="next" /></button>
        <output>{open ? t(current.name as MsgKey) : tr("moods") + " · " + tr("mood_" + mood)}</output>
        {selected && <div className="wardrobe-moods" role="group" aria-label={tr("moods")}>
          {expressions.map(id => <button key={id} type="button" aria-pressed={mood === id}
            title={tr("mood_" + id)} aria-label={tr("mood_" + id)}
            onClick={() => { tryItem(undefined); setMood(id); }} onKeyDown={stepFocus}>
            <Portrait item={selected} mood={id} mini/>
          </button>)}
        </div>}
      </div>
      <div className="wardrobe-slots" role="group" aria-label={tr("pet")}>
        {(Object.keys(pieces) as Slot[]).map(id => {
          const item = pieces[id].find(part => part.id === pet[id]) ?? pieces[id][0];
          const visibility = id === "mouse" ? "show_mouse" : id === "pad" ? "show_pad" : undefined;
          const visible = !visibility || pet[visibility] !== false;
          const label = t(item.name as MsgKey);
          return <div key={id} className="wardrobe-slot" data-open={open === id} data-visible={visible}>
            <button type="button" className="wardrobe-pick" ref={node => { triggers.current[id] = node; }}
              aria-expanded={open === id} aria-controls={open === id ? "wardrobe-picker" : undefined}
              onClick={() => { setOpen(open === id ? undefined : id); tryItem(undefined); }}>
              <Thumbnail item={item} slot={id} pet={pet}/>
              <span><small>{tr(id)}</small><strong title={label}>{label}</strong></span>
              <Icon name="next" />
            </button>
            {visibility && <button type="button" className="wardrobe-visible" aria-label={tr(visibility)}
              aria-pressed={visible} title={visible ? tr("hide_" + id) : tr(visibility)}
              onClick={() => onChange({ [visibility]: !visible })}>
              <Icon name={visible ? "visible" : "hidden"}/>
            </button>}
          </div>;
        })}
      </div>
    </div>
    {open && <div id="wardrobe-picker">
      <div className="wardrobe-tools">
        <strong>{tr(slot)}</strong>
        {filters[slot].map(id => <button type="button" key={id} aria-pressed={group === id}
          onClick={() => { setGroups({ ...groups, [slot]: id }); tryItem(undefined); }}>{tr(id)}</button>)}
        <span>{tr("try_on")}</span>
        <button type="button" aria-label={t("common.close")} onClick={closePicker}><Icon name="close"/></button>
      </div>
      <div ref={choices} className="labs-parts" data-slot={slot} data-series={group} role="group" aria-label={tr(slot)}>
        {items.map(item => {
          const label = t(item.name as MsgKey);
          const [name, kind] = label.split(" · ");
          return <button key={item.id} type="button" aria-pressed={pet[slot] === item.id} aria-label={label}
            onMouseEnter={() => tryItem(item.id)} onMouseLeave={() => tryItem(undefined)}
            onFocus={() => tryItem(item.id)} onBlur={() => tryItem(undefined)}
            onKeyDown={stepFocus} onClick={() => choose(item.id)}>
            <Thumbnail item={item} slot={slot} pet={pet}/>
            <span>{name}</span>{kind && <small>{kind}</small>}
            {pet[slot] === item.id && <i><Icon name="check"/></i>}
          </button>;
        })}
      </div>
    </div>}
  </div>;
});
