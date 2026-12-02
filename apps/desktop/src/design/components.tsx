import type { ButtonHTMLAttributes, HTMLAttributes, ReactNode } from 'react';
import { ArrowRight, ChevronRight, Info } from 'lucide-react';

export function Surface({ children, className = '', ...props }: HTMLAttributes<HTMLDivElement>) {
  return <div className={`surface ${className}`} {...props}>{children}</div>;
}

export function Button({ children, variant = 'primary', className = '', ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: 'primary' | 'secondary' | 'quiet' }) {
  return <button className={`button button--${variant} ${className}`} {...props}>{children}</button>;
}

export function PageHeader({ eyebrow, title, description, action }: { eyebrow: string; title: string; description?: string; action?: ReactNode }) {
  return <header className="page-header">
    <div><p className="eyebrow">{eyebrow}</p><h1>{title}</h1>{description && <p className="page-subtitle">{description}</p>}</div>
    {action && <div className="page-header__action">{action}</div>}
  </header>;
}

export function EmptyState({ title, description, icon, compact = false }: { title: string; description: string; icon?: ReactNode; compact?: boolean }) {
  return <div className={`empty-state ${compact ? 'empty-state--compact' : ''}`}>
    <span className="empty-state__icon" aria-hidden="true">{icon ?? <Info size={22} strokeWidth={1.7} />}</span>
    <div><h3>{title}</h3><p>{description}</p></div>
  </div>;
}

export function StatusIndicator({ tone = 'neutral', children }: { tone?: 'neutral' | 'success' | 'warning' | 'error'; children: ReactNode }) {
  return <span className={`status-indicator status-indicator--${tone}`}><span aria-hidden="true" className="status-indicator__dot" />{children}</span>;
}

export function SummaryStrip({ items }: { items: { label: string; value: string; level?: 0 | 1 | 2 | 3; icon: ReactNode; onClick: () => void }[] }) {
  return <div className="summary-strip" aria-label="Сводка по компьютеру">
    {items.map((item) => <button type="button" className="summary-strip__item" key={item.label} onClick={item.onClick}>
      <span className="summary-strip__icon" aria-hidden="true">{item.icon}</span>
      <span className="summary-strip__body"><strong>{item.label}</strong><small>{item.value}</small><span className="summary-strip__rail" aria-hidden="true">{[1, 2, 3].map((step) => <i key={step} data-filled={step <= (item.level ?? 0)} />)}</span></span>
      <ArrowRight size={16} aria-hidden="true" />
    </button>)}
  </div>;
}

export function FeatureRow({ title, detail, onClick }: { title: string; detail: string; onClick?: () => void }) {
  return <button type="button" className="feature-row" onClick={onClick} disabled={!onClick}>
    <span><strong>{title}</strong><small>{detail}</small></span>{onClick && <ChevronRight size={17} aria-hidden="true" />}
  </button>;
}
