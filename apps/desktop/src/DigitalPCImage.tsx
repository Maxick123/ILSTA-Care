import { pcPartLabels, type PcPart } from './DigitalPCVector';
import './design/digital-pc-image.css';

// Paths use the source image's 1312×1199 coordinate system. Only the painted
// component silhouettes receive pointer events; the original PNG is unchanged.
const parts: { part: PcPart; shape: string; fillRule?: 'evenodd' }[] = [
  { part: 'motherboard', fillRule: 'evenodd', shape: 'M 346 310 L 755 296 L 787 319 L 788 858 L 376 864 L 349 843 Z M 350 338 L 621 328 L 624 615 L 351 621 Z M 626 318 L 716 314 L 721 608 L 626 611 Z M 350 617 L 789 611 L 790 769 L 350 774 Z M 385 775 L 693 770 L 695 858 L 385 859 Z' },
  { part: 'psu', shape: 'M 210 890 L 491 889 L 495 1027 L 211 1034 Z' },
  { part: 'storage', shape: 'M 410 818 L 525 782 L 645 782 L 669 813 L 650 848 L 408 851 Z' },
  { part: 'gpu', shape: 'M 271 644 L 354 631 L 705 623 L 756 625 L 788 643 L 787 715 L 750 746 L 666 753 L 645 766 L 324 765 L 278 745 Z' },
  { part: 'cooling', fillRule: 'evenodd', shape: 'M 358 349 L 428 335 L 451 350 L 585 332 L 613 360 L 614 565 L 585 596 L 445 599 L 425 586 L 354 586 Z M 471 416 L 548 408 L 563 422 L 562 505 L 475 516 L 458 499 Z' },
  { part: 'cpu', shape: 'M 471 416 L 548 408 L 563 422 L 562 505 L 475 516 L 458 499 Z' },
  { part: 'ram', shape: 'M 632 340 L 648 337 L 651 582 L 634 587 Z M 654 336 L 669 334 L 673 583 L 657 585 Z M 677 333 L 691 332 L 695 582 L 680 584 Z M 699 331 L 712 331 L 717 581 L 702 582 Z' },
  { part: 'fans', shape: 'M 1115 316 A 88 140 0 1 1 939 316 A 88 140 0 1 1 1115 316 Z M 1117 614 A 89 142 0 1 1 939 614 A 89 142 0 1 1 1117 614 Z M 1118 914 A 90 145 0 1 1 938 914 A 90 145 0 1 1 1118 914 Z' },
];

export default function DigitalPCImage({ active, selected, onHover, onSelect, onDismiss }: {
  active: PcPart | null;
  selected: PcPart | null;
  onHover: (part: PcPart | null) => void;
  onSelect: (part: PcPart) => void;
  onDismiss: () => void;
}) {
  return <div className="digital-pc__image-scene">
    <div className="digital-pc__ambient" aria-hidden="true">
      <svg className="digital-pc__ambient-lines" viewBox="0 0 1200 650" preserveAspectRatio="none">
        <path className="digital-pc__ambient-glow" d="M -40 555 C 225 480 344 585 540 520 S 921 442 1240 302" />
        <path className="digital-pc__ambient-glow" d="M -65 610 C 202 566 390 652 610 580 S 926 510 1240 464" />
        <path d="M -40 555 C 225 480 344 585 540 520 S 921 442 1240 302" />
        <path d="M -65 610 C 202 566 390 652 610 580 S 926 510 1240 464" />
      </svg>
      <div className="digital-pc__surface" />
      <div className="digital-pc__contact-shadow" />
    </div>
    <div className="digital-pc__image-stage">
    <img className="digital-pc__image" src="/images/digital-pc-reference.png" width="1312" height="1199"
      alt="Концептуальное изображение системного блока. Реальный состав компьютера ещё не определён." draggable="false" />
    <svg className="digital-pc__parts" viewBox="0 0 1312 1199" aria-label="Комплектующие на изображении">
      {parts.map(({ part, shape, fillRule }) => <g key={part} role="button" tabIndex={0}
        className="digital-pc__part" data-part={part} data-active={active === part}
        aria-label={`Посмотреть: ${pcPartLabels[part]}`} aria-pressed={selected === part}
        onPointerEnter={() => onHover(part)} onPointerLeave={() => onHover(null)}
        onFocus={() => onHover(part)} onBlur={() => onHover(null)} onClick={() => onSelect(part)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') { event.preventDefault(); onDismiss(); }
          if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); onSelect(part); }
        }}>
        <path d={shape} fillRule={fillRule} />
      </g>)}
    </svg>
    </div>
  </div>;
}
