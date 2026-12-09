import { useEffect, useRef, useState } from 'react';
import type { RuntimeCapabilities } from '@ilsta/contracts';
import { ArrowRight, CircuitBoard, Cpu, Fan, HardDrive, MemoryStick, MonitorCog, PlugZap, X } from 'lucide-react';
import { Button } from './design/components';
import DigitalPCVector, { pcPartLabels, type PcPart } from './DigitalPCVector';
import DigitalPCImage from './DigitalPCImage';

const parts = {
  motherboard: { icon: CircuitBoard, tipTop: '20%' },
  cooling: { icon: Fan, tipTop: '22%' },
  fans: { icon: Fan, tipTop: '37%' },
  cpu: { icon: Cpu, tipTop: '28%' },
  ram: { icon: MemoryStick, tipTop: '27%' },
  gpu: { icon: MonitorCog, tipTop: '52%' },
  storage: { icon: HardDrive, tipTop: '62%' },
  psu: { icon: PlugZap, tipTop: '63%' },
} as const;

const fields: Record<PcPart, string[]> = {
  motherboard: ['Модель', 'Чипсет', 'Версия BIOS'],
  cpu: ['Модель', 'Температура', 'Частота', 'Нагрузка'],
  cooling: ['Модель', 'Температура'],
  fans: ['Скорость вращения'],
  ram: ['Объём', 'Частота', 'Использование'],
  gpu: ['Модель', 'Температура', 'Нагрузка', 'Видеопамять'],
  storage: ['Модель', 'Объём', 'Состояние'],
  psu: ['Модель', 'Мощность', 'Состояние'],
};

export default function DigitalPC({ capabilities, expanded = false, onDetails }: { capabilities: RuntimeCapabilities | null; expanded?: boolean; onDetails?: () => void }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  const [selected, setSelected] = useState<PcPart | null>(null);
  const [hovered, setHovered] = useState<PcPart | null>(null);
  const active = selected ?? hovered;
  const quality = capabilities?.profile;
  const useImage = quality === 'balanced' || quality === 'performance';
  const PartIcon = active ? parts[active].icon : null;
  const dismiss = () => { setSelected(null); setHovered(null); };
  useEffect(() => {
    const node = containerRef.current;
    if (!node) return;
    if (typeof IntersectionObserver === 'undefined') { setVisible(document.visibilityState === 'visible'); return; }
    let intersects = false;
    const update = () => setVisible(intersects && document.visibilityState === 'visible');
    const observer = new IntersectionObserver(([entry]) => { intersects = entry.isIntersecting; update(); }, { threshold: 0.05 });
    observer.observe(node);
    document.addEventListener('visibilitychange', update);
    return () => { observer.disconnect(); document.removeEventListener('visibilitychange', update); };
  }, []);
  const tilt = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!useImage) return;
    if (event.pointerType === 'touch') return;
    const node = containerRef.current;
    if (!node) return;
    if (node.closest<HTMLElement>('.app-shell')?.dataset.userMotion === 'reduced' || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const profile = node.closest<HTMLElement>('.app-shell')?.dataset.profile;
    const limit = profile === 'performance' ? 7 : profile === 'balanced' ? 3.5 : 1;
    const bounds = node.getBoundingClientRect();
    node.style.setProperty('--pc-tilt-x', `${((0.5 - (event.clientY - bounds.top) / bounds.height) * limit).toFixed(2)}deg`);
    node.style.setProperty('--pc-tilt-y', `${(((event.clientX - bounds.left) / bounds.width - 0.5) * limit).toFixed(2)}deg`);
  };
  const resetTilt = () => {
    containerRef.current?.style.setProperty('--pc-tilt-x', '0deg');
    containerRef.current?.style.setProperty('--pc-tilt-y', '0deg');
    setHovered(null);
  };
  const modelProps = { active, selected, onHover: setHovered, onSelect: (id: PcPart) => setSelected(selected === id ? null : id), onDismiss: dismiss };
  return <div ref={containerRef} className={`digital-pc ${expanded ? 'digital-pc--expanded' : ''}`} data-visible={visible} data-renderer={useImage ? 'image' : 'lite'} aria-label="Концептуальная модель компьютера" onPointerMove={tilt} onPointerLeave={resetTilt}>
    {useImage
      ? <DigitalPCImage {...modelProps} />
      : <DigitalPCVector {...modelProps} />}
    {active && <div className="component-inspector" data-part={active} role="region" aria-label={`Сведения: ${pcPartLabels[active]}`}
      style={{ top: parts[active].tipTop, pointerEvents: selected ? 'auto' : 'none' }} onKeyDown={(event) => { if (event.key === 'Escape') dismiss(); }}>
      <div className="component-inspector__head"><span>{PartIcon && <PartIcon size={18} strokeWidth={1.6} />}<strong>{pcPartLabels[active]}</strong></span>{selected && <button type="button" className="icon-button" aria-label="Закрыть сведения" onClick={dismiss}><X size={16} /></button>}</div>
      <p className="component-inspector__status">Данные не получены</p>
      <dl className="component-inspector__facts">{fields[active].map((field) => <div key={field}><dt>{field}</dt><dd>{active === 'ram' && field === 'Объём' && capabilities?.physical_memory_bytes ? `${(capabilities.physical_memory_bytes / 1_073_741_824).toFixed(1)} ГиБ · данные ОС` : 'Нет данных'}</dd></div>)}</dl>
      {active === 'cpu' && useImage && <p>Процессор скрыт под кулером; выделено его расположение.</p>}
      {active === 'psu' && useImage && <p>Блок питания скрыт под кожухом; выделена его область.</p>}
      {active === 'cpu' && capabilities && <p>Логических потоков CPU по данным ОС: {capabilities.logical_cpus}.</p>}
      {selected && onDetails && <Button variant="quiet" onClick={onDetails}>Мой компьютер <ArrowRight size={16} /></Button>}
    </div>}
    <div className="digital-pc__caption">{useImage ? 'Иллюстрация типового ПК · состав устройства пока не определён' : 'Схематичная модель · состав устройства пока не определён'}</div>
  </div>;
}
