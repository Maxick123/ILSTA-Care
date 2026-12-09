import { useEffect, useLayoutEffect, useRef, useState } from 'react';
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

const connectorAnchors: Partial<Record<PcPart, [number, number]>> = {
  motherboard: [763, 550], cpu: [607, 458], cooling: [608, 475], fans: [1028, 177], storage: [541, 832],
};

export default function DigitalPC({ capabilities, expanded = false, onDetails }: { capabilities: RuntimeCapabilities | null; expanded?: boolean; onDetails?: () => void }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const connectorRef = useRef<SVGSVGElement>(null);
  const connectorFrame = useRef<number | null>(null);
  const [visible, setVisible] = useState(false);
  const [selected, setSelected] = useState<PcPart | null>(null);
  const [hovered, setHovered] = useState<PcPart | null>(null);
  const active = selected ?? hovered;
  const quality = capabilities?.profile;
  const useImage = quality === 'balanced' || quality === 'performance';
  const PartIcon = active ? parts[active].icon : null;
  const dismiss = () => { setSelected(null); setHovered(null); };
  const updateConnector = () => {
    const root = containerRef.current;
    const svg = connectorRef.current;
    const anchor = active ? connectorAnchors[active] : undefined;
    const stage = root?.querySelector<HTMLElement>('.digital-pc__image-stage');
    const card = root?.querySelector<HTMLElement>('.component-inspector');
    if (!root || !svg || !anchor || !stage || !card) return;
    const rootBox = root.getBoundingClientRect();
    const stageBox = stage.getBoundingClientRect();
    const cardBox = card.getBoundingClientRect();
    const x = stageBox.left - rootBox.left + stageBox.width * anchor[0] / 1312;
    const y = stageBox.top - rootBox.top + stageBox.height * anchor[1] / 1199;
    const toRight = cardBox.left + cardBox.width / 2 > stageBox.left + stageBox.width * anchor[0] / 1312;
    const endX = (toRight ? cardBox.left : cardBox.right) - rootBox.left;
    const endY = Math.max(cardBox.top + 16, Math.min(cardBox.bottom - 16, rootBox.top + y)) - rootBox.top;
    const bend = Math.max(12, Math.abs(endX - x) * .32) * (toRight ? 1 : -1);
    svg.setAttribute('viewBox', `0 0 ${rootBox.width} ${rootBox.height}`);
    const path = active === 'fans' && !toRight
      ? `M ${x} ${y} L ${x} ${stageBox.top - rootBox.top - 12} Q ${endX + 30} ${stageBox.top - rootBox.top - 20}, ${endX + 18} ${endY - 18} L ${endX} ${endY}`
      : `M ${x} ${y} C ${x + bend} ${y}, ${endX - bend} ${endY}, ${endX} ${endY}`;
    svg.querySelector('path')?.setAttribute('d', path);
  };
  const scheduleConnector = () => {
    if (connectorFrame.current !== null || !connectorRef.current) return;
    connectorFrame.current = requestAnimationFrame(() => { connectorFrame.current = null; updateConnector(); });
  };
  useLayoutEffect(() => {
    if (!useImage || !active || !connectorAnchors[active]) return;
    const root = containerRef.current;
    if (!root) return;
    const observer = new ResizeObserver(scheduleConnector);
    observer.observe(root);
    const stage = root.querySelector('.digital-pc__image-stage');
    const card = root.querySelector('.component-inspector');
    if (stage) observer.observe(stage);
    if (card) observer.observe(card);
    scheduleConnector();
    return () => { observer.disconnect(); if (connectorFrame.current !== null) cancelAnimationFrame(connectorFrame.current); connectorFrame.current = null; };
  }, [active, useImage, expanded]);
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
    scheduleConnector();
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
    {useImage && active && connectorAnchors[active] && <svg ref={connectorRef} className="digital-pc__connector" data-part={active} aria-hidden="true"><path /></svg>}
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
