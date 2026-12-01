import { useState } from 'react';
import type { RuntimeCapabilities } from '@ilsta/contracts';
import { ArrowRight, Cpu, Fan, HardDrive, MemoryStick, MonitorCog, X } from 'lucide-react';
import { Button, StatusIndicator } from './design/components';
import pcImage from './assets/obsidian-pc-lit.webp';
import pcImage1x from './assets/obsidian-pc-lit-1x.webp';

const parts = [
  { id: 'cooling', label: 'Охлаждение', left: '43%', top: '28%', icon: Fan },
  { id: 'cpu', label: 'Процессор', left: '42%', top: '39%', icon: Cpu },
  { id: 'ram', label: 'Оперативная память', left: '56%', top: '36%', icon: MemoryStick },
  { id: 'gpu', label: 'Видеокарта', left: '43%', top: '60%', icon: MonitorCog },
  { id: 'storage', label: 'Накопители', left: '38%', top: '76%', icon: HardDrive },
] as const;

type PartId = (typeof parts)[number]['id'];

export default function DigitalPC({ capabilities, expanded = false, onDetails }: { capabilities: RuntimeCapabilities | null; expanded?: boolean; onDetails?: () => void }) {
  const [selected, setSelected] = useState<PartId | null>(null);
  const [hovered, setHovered] = useState<PartId | null>(null);
  const part = parts.find((item) => item.id === (selected ?? hovered));
  const PartIcon = part?.icon;
  const lite = capabilities?.profile === 'lite';

  return <div className={`digital-pc ${expanded ? 'digital-pc--expanded' : ''}`} aria-label="Концептуальная модель компьютера">
    <div className="digital-pc__halo" aria-hidden="true" />
    {!lite && <img src={pcImage1x} srcSet={`${pcImage1x} 1x, ${pcImage} 2x`} width="656" height="600" alt="Иллюстрация настольного ПК с видимыми комплектующими. Это типовая модель, а не изображение вашего устройства." className="digital-pc__image" />}
    {lite && <div className="digital-pc__schematic" aria-label="Упрощённая схема типового ПК"><div className="schematic-board"><div className="schematic-cpu" /><div className="schematic-ram" /><div className="schematic-gpu" /><div className="schematic-storage" /></div><div className="schematic-fans"><i /><i /><i /></div></div>}
    {parts.map((item) => <button
      className={`hardware-hotspot ${selected === item.id ? 'hardware-hotspot--active' : ''}`}
      style={{ left: item.left, top: item.top }}
      type="button" key={item.id} aria-label={`Посмотреть: ${item.label}`}
      aria-pressed={selected === item.id}
      onMouseEnter={() => setHovered(item.id)} onMouseLeave={() => setHovered(null)}
      onFocus={() => setHovered(item.id)} onBlur={() => setHovered(null)}
      onClick={() => setSelected(selected === item.id ? null : item.id)}
    ><span aria-hidden="true">+</span></button>)}
    {part && <div className="component-inspector" role="region" aria-label={`Сведения: ${part.label}`}>
      <div className="component-inspector__head"><span>{PartIcon && <PartIcon size={21} strokeWidth={1.6} />}<strong>{part.label}</strong></span><button type="button" className="icon-button" aria-label="Закрыть сведения" onClick={() => setSelected(null)}><X size={16} /></button></div>
      <StatusIndicator>Данные не получены</StatusIndicator>
      <p>Состав этой модели условный. Инвентаризация оборудования появится на этапе диагностики.</p>
      {part.id === 'cpu' && capabilities && <p>Сейчас определено логических потоков CPU: {capabilities.logical_cpus}.</p>}
      {part.id === 'ram' && capabilities?.physical_memory_bytes && <p>Доступный ОС объём RAM: {(capabilities.physical_memory_bytes / 1_073_741_824).toFixed(1)} ГиБ.</p>}
      {onDetails && <Button variant="quiet" onClick={onDetails}>Мой компьютер <ArrowRight size={16} /></Button>}
    </div>}
    <div className="digital-pc__caption">Иллюстрация · состав устройства пока не определён</div>
  </div>;
}
