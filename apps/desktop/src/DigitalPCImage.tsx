import { pcPartLabels, type PcPart } from './DigitalPCVector';
import './design/digital-pc-image.css';

const hotspots: { part: PcPart; left: number; top: number; width: number; height: number; markerX: number; markerY: number }[] = [
  { part: 'motherboard', left: 18, top: 23, width: 45, height: 51, markerX: 21, markerY: 50 },
  { part: 'psu', left: 19, top: 75, width: 45, height: 19, markerX: 40, markerY: 48 },
  { part: 'storage', left: 32, top: 69, width: 30, height: 11, markerX: 67, markerY: 45 },
  { part: 'gpu', left: 22, top: 51, width: 42, height: 19, markerX: 50, markerY: 58 },
  { part: 'cooling', left: 30, top: 28, width: 20, height: 25, markerX: 22, markerY: 65 },
  { part: 'cpu', left: 40, top: 29, width: 10, height: 12, markerX: 20, markerY: 33 },
  { part: 'ram', left: 49, top: 23, width: 14, height: 31, markerX: 32, markerY: 46 },
  { part: 'fans', left: 72, top: 11, width: 19, height: 82, markerX: 58, markerY: 46 },
];

export default function DigitalPCImage({ active, selected, onHover, onSelect, onDismiss }: {
  active: PcPart | null;
  selected: PcPart | null;
  onHover: (part: PcPart | null) => void;
  onSelect: (part: PcPart) => void;
  onDismiss: () => void;
}) {
  return <div className="digital-pc__image-stage">
    <img className="digital-pc__image" src="/images/digital-pc-reference.png" width="1312" height="1199"
      alt="Концептуальное изображение системного блока. Реальный состав компьютера ещё не определён." draggable="false" />
    {hotspots.map(({ part, left, top, width, height, markerX, markerY }) => <button key={part} type="button"
      className="digital-pc__hotspot" data-active={active === part} aria-label={`Посмотреть: ${pcPartLabels[part]}`}
      aria-pressed={selected === part} style={{ left: `${left}%`, top: `${top}%`, width: `${width}%`, height: `${height}%` }}
      onPointerEnter={() => onHover(part)} onPointerLeave={() => onHover(null)}
      onFocus={() => onHover(part)} onBlur={() => onHover(null)} onClick={() => onSelect(part)}
      onKeyDown={(event) => { if (event.key === 'Escape') { event.preventDefault(); onDismiss(); } }}>
      <span aria-hidden="true" style={{ left: `${markerX}%`, top: `${markerY}%` }} />
    </button>)}
  </div>;
}
