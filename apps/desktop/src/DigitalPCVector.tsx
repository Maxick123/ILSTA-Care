import type { ReactNode } from 'react';

export type PcPart = 'cpu' | 'cooling' | 'ram' | 'gpu' | 'storage' | 'psu';

export const pcPartLabels: Record<PcPart, string> = {
  cpu: 'Процессор',
  cooling: 'Охлаждение',
  ram: 'Оперативная память',
  gpu: 'Видеокарта',
  storage: 'Накопители',
  psu: 'Блок питания',
};

function Part({ id, active, selected, onHover, onSelect, onDismiss, children }: {
  id: PcPart;
  active: boolean;
  selected: boolean;
  onHover: (id: PcPart | null) => void;
  onSelect: (id: PcPart) => void;
  onDismiss: () => void;
  children: ReactNode;
}) {
  return <g className="pc-part" data-active={active} role="button" tabIndex={0}
    aria-label={`Посмотреть: ${pcPartLabels[id]}`} aria-pressed={selected}
    onPointerEnter={() => onHover(id)} onPointerLeave={() => onHover(null)}
    onFocus={() => onHover(id)} onBlur={() => onHover(null)}
    onClick={() => onSelect(id)}
    onKeyDown={(event) => {
      if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); onSelect(id); }
      if (event.key === 'Escape') { event.preventDefault(); onDismiss(); }
    }}>
    <title>{pcPartLabels[id]}</title>{children}
  </g>;
}

function Fan({ cx, cy, radius }: { cx: number; cy: number; radius: number }) {
  const blade = `M ${cx + radius * .12} ${cy - radius * .12} C ${cx + radius * .42} ${cy - radius * .55}, ${cx + radius * .22} ${cy - radius * .82}, ${cx - radius * .06} ${cy - radius * .72} C ${cx - radius * .18} ${cy - radius * .62}, ${cx - radius * .16} ${cy - radius * .26}, ${cx + radius * .12} ${cy - radius * .12} Z`;
  return <g className="pc-fan" aria-hidden="true">
    <circle cx={cx} cy={cy} r={radius} className="pc-fan__rim" />
    <circle cx={cx} cy={cy} r={radius * .82} className="pc-fan__inner" />
    {[0, 60, 120, 180, 240, 300].map((angle) => <path key={angle} d={blade} transform={`rotate(${angle} ${cx} ${cy})`} className="pc-fan__blade" />)}
    <circle cx={cx} cy={cy} r={radius * .18} className="pc-fan__hub" />
  </g>;
}

export default function DigitalPCVector({ active, selected, onHover, onSelect, onDismiss }: {
  active: PcPart | null;
  selected: PcPart | null;
  onHover: (id: PcPart | null) => void;
  onSelect: (id: PcPart) => void;
  onDismiss: () => void;
}) {
  const partProps = (id: PcPart) => ({ id, active: active === id, selected: selected === id, onHover, onSelect, onDismiss });
  return <svg className="digital-pc__vector" viewBox="0 0 680 540" role="group" aria-label="Схема типового ПК" xmlns="http://www.w3.org/2000/svg">
    <path d="M91 53 L572 53 L615 76 L615 484 L572 506 L91 506 Z" className="pc-case__outer" />
    <path d="M572 53 L615 76 L615 484 L572 506 Z" className="pc-case__front" />
    <path d="M91 53 L572 53 L615 76 L134 76 Z" className="pc-case__top" />
    <path d="M108 87 H552 V472 H108 Z" className="pc-case__window" />
    <path d="M118 96 H542 M118 463 H542 M125 96 V463 M535 96 V463" className="pc-case__trim" />
    <path d="M122 506 V516 H174 L181 506 M489 506 L496 516 H548 V506" className="pc-case__feet" />
    <path d="M585 86 H602 M585 93 H602 M585 470 H602" className="pc-case__vent" />
    <circle cx="112" cy="75" r="3" className="pc-case__screw" /><circle cx="553" cy="75" r="3" className="pc-case__screw" />
    <circle cx="112" cy="485" r="3" className="pc-case__screw" /><circle cx="553" cy="485" r="3" className="pc-case__screw" />

    <path d="M142 109 H449 L476 135 V393 H142 Z" className="pc-board" />
    <path d="M449 109 V135 H476 M163 128 H276 M163 137 H235 M163 147 H214 M443 154 H462 M443 164 H462" className="pc-board__silk" />
    <path d="M172 177 H203 V199 H226 M172 188 H194 V213 H226 M176 286 H210 V267 H228 M173 303 H222 V289 H250 M364 165 H371 V125 H421 M364 181 H381 V139 H438 M366 270 H422 V308 H461 M367 282 H407 V321 H454 M200 315 H200 V335 M216 315 V327 H247 M427 236 H460 V254 M420 249 H450 V266 M258 294 V324 H289" className="pc-board__trace" />
    {[0, 1, 2, 3, 4].map((index) => <path key={index} d={`M153 ${222 + index * 13} H174 M449 ${195 + index * 15} H465`} className="pc-board__port" />)}
    <path d="M160 358 H451 M160 372 H434 M160 386 H421" className="pc-board__slot" />
    <path d="M164 121 h5 m-5 8 h5 m-5 8 h5 M451 347 h12 m-12 8 h12 m-12 8 h12" className="pc-board__pins" />

    <Part {...partProps('cpu')}>
      <path d="M221 174 H315 L323 182 V276 L315 284 H221 L213 276 V182 Z" className="pc-part__surface pc-cpu__socket" />
      <path d="M231 188 H305 L310 193 V264 L305 269 H231 L226 264 V193 Z" className="pc-cpu__plate" />
      <path d="M244 201 H292 V255 H244 Z" className="pc-cpu__die" />
      <path d="M251 211 H285 M251 220 H285 M251 229 H285 M251 238 H285 M251 247 H285" className="pc-cpu__fins" />
      {[0, 1, 2, 3, 4, 5].map((index) => <path key={index} d={`M${229 + index * 13} 171 v-7 M${229 + index * 13} 286 v7`} className="pc-cpu__pin" />)}
      <rect x="207" y="169" width="121" height="120" className="pc-part__hit" />
    </Part>

    <Part {...partProps('ram')}>
      {[0, 1].map((index) => <g key={index} transform={`translate(${365 + index * 24} 161)`}>
        <path d="M0 0 H17 L19 7 V127 L16 133 H2 L0 127 Z" className="pc-part__surface pc-ram__stick" />
        <path d="M4 13 H15 M4 119 H15" className="pc-ram__edge" />
        {[0, 1, 2, 3, 4, 5].map((chip) => <rect key={chip} x="4" y={21 + chip * 15} width="10" height="10" rx="1" className="pc-ram__chip" />)}
        <path d="M4 133 V139 M8 133 V139 M12 133 V139 M16 133 V139" className="pc-ram__contact" />
      </g>)}
      <rect x="356" y="151" width="67" height="155" className="pc-part__hit" />
    </Part>

    <Part {...partProps('gpu')}>
      <path d="M169 317 H423 L446 329 V392 L424 404 H169 L157 394 V329 Z" className="pc-part__surface pc-gpu__shroud" />
      <path d="M173 324 H416 L435 333 V387 L418 397 H173 Z" className="pc-gpu__face" />
      <Fan cx={243} cy={361} radius={28} /><Fan cx={352} cy={361} radius={28} />
      <path d="M169 404 V411 H191 V404 M390 404 V411 H418 V404 M155 337 H145 V386 H155 M446 345 H456 V371 H446" className="pc-gpu__bracket" />
      <path d="M278 326 H318 M282 395 H314 M414 337 L427 344 V374" className="pc-gpu__detail" />
      <rect x="149" y="309" width="315" height="105" className="pc-part__hit" />
    </Part>

    <Part {...partProps('storage')}>
      <path d="M156 430 H295 L307 440 V469 H156 Z" className="pc-part__surface pc-storage__case" />
      <path d="M166 440 H278 M166 448 H245 M166 456 H218" className="pc-storage__groove" />
      <circle cx="288" cy="451" r="7" className="pc-storage__port" />
      <path d="M321 437 H370 L379 444 V465 H321 Z" className="pc-storage__secondary" />
      <path d="M328 444 H362 M328 451 H352" className="pc-storage__groove" />
      <rect x="149" y="424" width="240" height="53" className="pc-part__hit" />
    </Part>

    <Part {...partProps('psu')}>
      <path d="M398 416 H498 L510 428 V472 H398 Z" className="pc-part__surface pc-psu__case" />
      <path d="M405 426 H481 M405 462 H481" className="pc-psu__edge" />
      <circle cx="455" cy="445" r="13" className="pc-psu__vent" />
      <path d="M442 445 H468 M455 432 V458 M446 436 L464 454 M464 436 L446 454" className="pc-psu__grille" />
      <path d="M489 433 H501 M489 441 H501 M489 449 H501" className="pc-psu__port" />
      <rect x="392" y="410" width="124" height="70" className="pc-part__hit" />
    </Part>

    <Part {...partProps('cooling')}>
      <path d="M318 171 H347 L356 183 V275 L347 284 H318 M321 181 H344 M321 193 H344 M321 205 H344 M321 217 H344 M321 229 H344 M321 241 H344 M321 253 H344 M321 265 H344" className="pc-part__surface pc-cooling__heatsink" />
      <path d="M343 184 C362 156, 385 152, 401 141 M343 268 C360 295, 377 301, 392 303" className="pc-cooling__pipe" />
      <path d="M526 111 H573 V453 H526 Z" className="pc-cooling__rail" />
      <Fan cx={550} cy={174} radius={35} /><Fan cx={550} cy={283} radius={35} /><Fan cx={550} cy={392} radius={35} />
      <rect x="522" y="108" width="59" height="347" className="pc-part__hit" />
      <rect x="315" y="164" width="46" height="127" className="pc-part__hit" />
    </Part>
  </svg>;
}
