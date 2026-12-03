import { useState } from 'react';
import type { RuntimeCapabilities } from '@ilsta/contracts';
import { ArrowRight, Cpu, Fan, HardDrive, MemoryStick, MonitorCog, PlugZap, X } from 'lucide-react';
import { Button } from './design/components';
import DigitalPCVector, { pcPartLabels, type PcPart } from './DigitalPCVector';

const parts = {
  cooling: { icon: Fan, tipTop: '22%' },
  cpu: { icon: Cpu, tipTop: '28%' },
  ram: { icon: MemoryStick, tipTop: '27%' },
  gpu: { icon: MonitorCog, tipTop: '52%' },
  storage: { icon: HardDrive, tipTop: '62%' },
  psu: { icon: PlugZap, tipTop: '63%' },
} as const;

export default function DigitalPC({ capabilities, expanded = false, onDetails }: { capabilities: RuntimeCapabilities | null; expanded?: boolean; onDetails?: () => void }) {
  const [selected, setSelected] = useState<PcPart | null>(null);
  const [hovered, setHovered] = useState<PcPart | null>(null);
  const active = selected ?? hovered;
  const PartIcon = active ? parts[active].icon : null;
  const dismiss = () => { setSelected(null); setHovered(null); };
  return <div className={`digital-pc ${expanded ? 'digital-pc--expanded' : ''}`} aria-label="Концептуальная модель компьютера">
    <DigitalPCVector active={active} selected={selected} onHover={setHovered} onSelect={(id) => setSelected(selected === id ? null : id)} onDismiss={dismiss} />
    {active && <div className="component-inspector" role="region" aria-label={`Сведения: ${pcPartLabels[active]}`}
      style={{ top: parts[active].tipTop }} onKeyDown={(event) => { if (event.key === 'Escape') dismiss(); }}>
      <div className="component-inspector__head"><span>{PartIcon && <PartIcon size={18} strokeWidth={1.6} />}<strong>{pcPartLabels[active]}</strong></span>{selected && <button type="button" className="icon-button" aria-label="Закрыть сведения" onClick={dismiss}><X size={16} /></button>}</div>
      <p className="component-inspector__status">Данные не получены</p>
      <p>Это схематичное изображение. Сведения о компоненте появятся после диагностики.</p>
      {active === 'cpu' && capabilities && <p>Логических потоков CPU по данным ОС: {capabilities.logical_cpus}.</p>}
      {active === 'ram' && capabilities?.physical_memory_bytes && <p>Объём RAM по данным ОС: {(capabilities.physical_memory_bytes / 1_073_741_824).toFixed(1)} ГиБ.</p>}
      {selected && onDetails && <Button variant="quiet" onClick={onDetails}>Мой компьютер <ArrowRight size={16} /></Button>}
    </div>}
    <div className="digital-pc__caption">Схематичная модель · состав устройства пока не определён</div>
  </div>;
}
