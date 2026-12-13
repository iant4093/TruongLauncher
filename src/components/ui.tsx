import React from 'react';

export const ViewHeader: React.FC<{
  title: string;
  subtitle?: string;
  actions?: React.ReactNode;
}> = ({ title, subtitle, actions }) => (
  <div className="view-header">
    <div>
      <h2>{title}</h2>
      {subtitle && <div className="view-subtitle">{subtitle}</div>}
    </div>
    {actions && <div className="view-actions">{actions}</div>}
  </div>
);

export const SectionTitle: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div className="section-title">{children}</div>
);

export type BadgeTone = 'muted' | 'warn' | 'ok' | 'danger' | 'info';

export const Badge: React.FC<{ children: React.ReactNode; tone?: BadgeTone }> = ({
  children,
  tone = 'muted',
}) => {
  const toneClass =
    tone === 'warn'
      ? 'badge-warn'
      : tone === 'ok'
        ? 'badge-ok'
        : tone === 'danger'
          ? 'badge-danger'
          : tone === 'info'
            ? 'badge-info'
            : '';
  return <span className={`badge ${toneClass}`.trim()}>{children}</span>;
};

export const ToggleRow: React.FC<{
  label: string;
  description?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}> = ({ label, description, checked, disabled = false, onChange }) => (
  <label className="toggle-row">
    <span>
      {label}
      {description && <div className="toggle-description">{description}</div>}
    </span>
    <input
      className="toggle-switch"
      type="checkbox"
      checked={checked}
      disabled={disabled}
      onChange={(e) => onChange(e.target.checked)}
    />
  </label>
);

export const EmptyState: React.FC<{
  icon?: React.ReactNode;
  title: string;
  description?: string;
  actions?: React.ReactNode;
}> = ({ icon, title, description, actions }) => (
  <div className="empty-state">
    {icon}
    <div className="empty-state-title">{title}</div>
    {description && <div className="empty-state-description">{description}</div>}
    {actions && <div className="empty-actions">{actions}</div>}
  </div>
);
