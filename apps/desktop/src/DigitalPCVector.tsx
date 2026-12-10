import type { ReactNode } from 'react';

export type PcPart = 'motherboard' | 'cpu' | 'cooling' | 'fans' | 'ram' | 'gpu' | 'storage' | 'psu';

export const pcPartLabels: Record<PcPart, string> = {
  motherboard: 'Материнская плата',
  cpu: 'Процессор',
  cooling: 'Охлаждение',
  fans: 'Вентиляторы',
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
    <g className="pc-fan__rotor" style={{ transformOrigin: `${cx}px ${cy}px` }}>
      {[0, 60, 120, 180, 240, 300].map((angle) => <path key={angle} d={blade} transform={`rotate(${angle} ${cx} ${cy})`} className="pc-fan__blade" />)}
    </g>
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
    <defs aria-hidden="true">
      <linearGradient id="pc-shell-material" x1="0" y1="0" x2="1" y2="1"><stop offset="0" className="pc-stop--silver" /><stop offset=".055" className="pc-stop--edge" /><stop offset=".16" className="pc-stop--shell" /><stop offset=".72" className="pc-stop--front" /><stop offset=".94" className="pc-stop--shell" /><stop offset="1" className="pc-stop--silver" /></linearGradient>
      <linearGradient id="pc-front-material" x1="0" y1="0" x2="1" y2=".2"><stop offset="0" className="pc-stop--edge" /><stop offset=".16" className="pc-stop--front" /><stop offset=".78" className="pc-stop--chip" /><stop offset="1" className="pc-stop--detail" /></linearGradient>
      <linearGradient id="pc-top-material" x1="0" y1="0" x2="0" y2="1"><stop offset="0" className="pc-stop--silver" /><stop offset=".2" className="pc-stop--top" /><stop offset="1" className="pc-stop--front" /></linearGradient>
      <linearGradient id="pc-window-material" x1="0" y1="0" x2="1" y2="1"><stop offset="0" className="pc-stop--window-highlight" /><stop offset=".38" className="pc-stop--window" /><stop offset="1" className="pc-stop--window-deep" /></linearGradient>
      <linearGradient id="pc-board-material" x1="0" y1="0" x2="1" y2="1"><stop offset="0" className="pc-stop--board-highlight" /><stop offset=".28" className="pc-stop--board" /><stop offset="1" className="pc-stop--window" /></linearGradient>
      <linearGradient id="pc-metal-material" x1="0" y1="0" x2="1" y2="1"><stop offset="0" className="pc-stop--silver" /><stop offset=".08" className="pc-stop--top" /><stop offset=".43" className="pc-stop--metal" /><stop offset=".87" className="pc-stop--front" /><stop offset="1" className="pc-stop--edge" /></linearGradient>
      <linearGradient id="pc-fan-material" x1="0" y1="0" x2="1" y2="1"><stop offset="0" className="pc-stop--silver" /><stop offset=".18" className="pc-stop--metal" /><stop offset=".75" className="pc-stop--front" /><stop offset="1" className="pc-stop--edge" /></linearGradient>
      <linearGradient id="pc-glass-reflection" x1="0" y1="0" x2="1" y2="1"><stop offset="0" className="pc-stop--reflection" /><stop offset=".45" className="pc-stop--reflection-clear" /><stop offset="1" className="pc-stop--reflection-clear" /></linearGradient>
      <linearGradient id="pc-rgb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#8db8e8" /><stop offset=".5" stopColor="#a49ad8" /><stop offset="1" stopColor="#d2b4c9" /></linearGradient>
    </defs>
    <g className="pc-orbit" aria-hidden="true"><path d="M50 367 C-8 287 82 206 205 187 M393 91 C558 -2 680 49 665 173 C657 242 615 298 565 329 M606 392 C500 492 244 555 107 488" /><circle cx="607" cy="391" r="3" /></g>
    <path d="M102 493 H601 L625 505 H118 Z" className="pc-case__ground" aria-hidden="true" />
    <path d="M65 79 Q65 65 79 65 H572 Q582 65 582 75 L626 86 V469 L582 480 H79 Q65 480 65 466 Z" className="pc-case__outer" />
    <path d="M582 75 L626 86 V469 L582 480 Z" className="pc-case__front" />
    <path d="M79 65 H572 Q579 65 582 75 L626 86 H105 Z" className="pc-case__top" />
    <path d="M83 91 Q83 84 90 84 H563 Q572 84 572 93 V452 Q572 459 565 459 H90 Q83 459 83 452 Z" className="pc-case__window" />
    <path d="M99 102 H555 V449 H99 Z" className="pc-case__inner-rail" aria-hidden="true" />
    <path d="M99 103 H555 M99 449 H555" className="pc-case__inner-bevel" aria-hidden="true" />
    <path d="M94 103 H555 M94 450 H555 M99 103 V450 M551 103 V450" className="pc-case__trim" />
    <path d="M99 480 V490 H151 L158 480 M502 480 L509 490 H557 V480" className="pc-case__feet" />
    <path d="M595 94 H611 M595 101 H611 M595 448 H611" className="pc-case__vent" />
    <path d="M599 113 V432 M606 113 V432 M613 113 V432 M91 112 V443" className="pc-case__edge-detail" aria-hidden="true" />
    <circle cx="80" cy="81" r="3" className="pc-case__screw" /><circle cx="565" cy="81" r="3" className="pc-case__screw" />
    <circle cx="80" cy="465" r="3" className="pc-case__screw" /><circle cx="565" cy="465" r="3" className="pc-case__screw" />

    <Part {...partProps('motherboard')}>
    <path d="M142 109 H449 L476 135 V393 H142 Z" className="pc-part__surface pc-board" />
    <path d="M148 116 H443 L468 139 V383 M150 388 H465" className="pc-board__bevel" aria-hidden="true" />
    <path d="M449 109 V135 H476 M163 128 H276 M163 137 H235 M163 147 H214 M443 154 H462 M443 164 H462" className="pc-board__silk" />
    <path d="M172 177 H203 V199 H226 M172 188 H194 V213 H226 M176 286 H210 V267 H228 M173 303 H222 V289 H250 M364 165 H371 V125 H421 M364 181 H381 V139 H438 M366 270 H422 V308 H461 M367 282 H407 V321 H454 M200 315 H200 V335 M216 315 V327 H247 M427 236 H460 V254 M420 249 H450 V266 M258 294 V324 H289" className="pc-board__trace" />
    {[0, 1, 2, 3, 4].map((index) => <path key={index} d={`M153 ${222 + index * 13} H174 M449 ${195 + index * 15} H465`} className="pc-board__port" />)}
    <path d="M160 358 H451 M160 372 H434 M160 386 H421" className="pc-board__slot" />
    <path d="M164 121 h5 m-5 8 h5 m-5 8 h5 M451 347 h12 m-12 8 h12 m-12 8 h12" className="pc-board__pins" />
    <rect x="142" y="109" width="334" height="284" className="pc-part__hit" />
    </Part>

    <Part {...partProps('cpu')}>
      <path d="M221 174 H315 L323 182 V276 L315 284 H221 L213 276 V182 Z" className="pc-part__surface pc-cpu__socket" />
      <path d="M231 188 H305 L310 193 V264 L305 269 H231 L226 264 V193 Z" className="pc-cpu__plate" />
      <path d="M231 189 H305 L300 196 H234 L229 258 V195 Z" className="pc-component__light" aria-hidden="true" />
      <path d="M244 201 H292 V255 H244 Z" className="pc-cpu__die" />
      <path d="M251 211 H285 M251 220 H285 M251 229 H285 M251 238 H285 M251 247 H285" className="pc-cpu__fins" />
      <text x="268" y="267" textAnchor="middle" className="pc-part__label">CPU</text>
      <circle cx="268" cy="227" r="18" className="pc-marker__ring" aria-hidden="true" />
      <path d="M268 220 v14 m-7 -7 h14" className="pc-marker__cross" aria-hidden="true" />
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
      <text x="433" y="291" textAnchor="middle" className="pc-part__label">RAM</text>
      <circle cx="390" cy="232" r="18" className="pc-marker__ring" aria-hidden="true" />
      <path d="M390 225 v14 m-7 -7 h14" className="pc-marker__cross" aria-hidden="true" />
      <rect x="356" y="151" width="67" height="155" className="pc-part__hit" />
    </Part>

    <Part {...partProps('gpu')}>
      <path d="M169 317 H423 L446 329 V392 L424 404 H169 L157 394 V329 Z" className="pc-part__surface pc-gpu__shroud" />
      <path d="M173 324 H416 L435 333 V387 L418 397 H173 Z" className="pc-gpu__face" />
      <path d="M174 326 H416 L427 333 H182 L175 342 Z" className="pc-component__light" aria-hidden="true" />
      <Fan cx={243} cy={361} radius={28} /><Fan cx={352} cy={361} radius={28} />
      <text x="298" y="332" textAnchor="middle" className="pc-part__label">GPU</text>
      <circle cx="298" cy="360" r="21" className="pc-marker__ring" aria-hidden="true" />
      <path d="M298 352 v16 m-8 -8 h16" className="pc-marker__cross" aria-hidden="true" />
      <path d="M169 404 V411 H191 V404 M390 404 V411 H418 V404 M155 337 H145 V386 H155 M446 345 H456 V371 H446" className="pc-gpu__bracket" />
      <path d="M278 326 H318 M282 395 H314 M414 337 L427 344 V374" className="pc-gpu__detail" />
      <rect x="149" y="309" width="315" height="90" className="pc-part__hit" />
    </Part>

    <g transform="translate(0 -15)"><Part {...partProps('storage')}>
      <path d="M156 430 H295 L307 440 V469 H156 Z" className="pc-part__surface pc-storage__case" />
      <path d="M166 440 H278 M166 448 H245 M166 456 H218" className="pc-storage__groove" />
      <circle cx="288" cy="451" r="7" className="pc-storage__port" />
      <path d="M321 437 H370 L379 444 V465 H321 Z" className="pc-storage__secondary" />
      <path d="M328 444 H362 M328 451 H352" className="pc-storage__groove" />
      <rect x="149" y="424" width="240" height="53" className="pc-part__hit" />
    </Part></g>

    <g transform="translate(0 -15)"><Part {...partProps('psu')}>
      <path d="M398 416 H498 L510 428 V472 H398 Z" className="pc-part__surface pc-psu__case" />
      <path d="M405 426 H481 M405 462 H481" className="pc-psu__edge" />
      <circle cx="455" cy="445" r="13" className="pc-psu__vent" />
      <path d="M442 445 H468 M455 432 V458 M446 436 L464 454 M464 436 L446 454" className="pc-psu__grille" />
      <path d="M489 433 H501 M489 441 H501 M489 449 H501" className="pc-psu__port" />
      <rect x="392" y="416" width="124" height="64" className="pc-part__hit" />
    </Part></g>

    <Part {...partProps('cooling')}>
      <path d="M318 171 H347 L356 183 V275 L347 284 H318 M321 181 H344 M321 193 H344 M321 205 H344 M321 217 H344 M321 229 H344 M321 241 H344 M321 253 H344 M321 265 H344" className="pc-part__surface pc-cooling__heatsink" />
      <path d="M343 184 C362 156, 385 152, 401 141 M343 268 C360 295, 377 301, 392 303" className="pc-cooling__pipe" />
      <rect x="315" y="164" width="46" height="127" className="pc-part__hit" />
    </Part>
    <Part {...partProps('fans')}>
      <path d="M500 111 H595 V453 H500 Z" className="pc-cooling__rail" />
      <Fan cx={548} cy={174} radius={43} /><Fan cx={548} cy={283} radius={43} /><Fan cx={548} cy={392} radius={43} />
      <rect x="500" y="108" width="99" height="347" className="pc-part__hit" />
    </Part>
    <path d="M508 119 V446 M588 119 V446" className="pc-illumination" aria-hidden="true" />
    <g className="pc-balanced-detail" aria-hidden="true">
      <path d="M111 123 H130 V395 H111 Z M458 149 H465 V343 H458 Z" className="pc-detail__frame" />
      <path d="M173 149 H204 M173 157 H195 M172 331 H182 M426 331 H439 M180 409 H434" className="pc-detail__etch" />
      <path d="M211 163 H325 M213 299 H354 M363 145 H421" className="pc-detail__reflection" />
    </g>
    <g className="pc-premium-detail" aria-hidden="true">
      <path d="M105 117 H123 V438 H105 M125 117 V438 M464 144 V384 M476 147 V387" className="pc-detail__machined" />
      <path d="M177 124 H439 M178 131 H430 M178 379 H214 M389 379 H442 M163 419 H449" className="pc-detail__etch" />
      <path d="M199 156 H271 L285 144 H348 M180 291 H231 L251 307 H279 M396 302 H438 L449 284 M449 169 H460 M449 181 H460 M449 193 H460" className="pc-detail__circuit" />
      <path d="M208 324 H425 M177 389 H427 M206 196 L217 184 M312 274 L326 287" className="pc-detail__reflection" />
      <circle cx="548" cy="174" r="49" className="pc-detail__fan-halo" /><circle cx="548" cy="283" r="49" className="pc-detail__fan-halo" /><circle cx="548" cy="392" r="49" className="pc-detail__fan-halo" />
      <path d="M589 117 V443 M603 113 V449" className="pc-detail__front-glint" />
    </g>
    <path d="M91 94 H559 L545 116 H179 L100 316 V119 Z" className="pc-case__reflection" aria-hidden="true" />
    <path d="M103 106 H551 M103 444 H551" className="pc-case__glass-edge" aria-hidden="true" />
  </svg>;
}
