import { useEffect, useId, useState } from 'react';

interface NumberFieldProps {
  label: string;
  value: number | undefined;
  onChange: (value: number | undefined) => void;
  /** Displayed unit, e.g. "CHF" or "%". */
  unit?: string;
  /** Percent fields store fractions (0.07) but display 7. */
  percent?: boolean;
  /** Allows clearing the field (value becomes undefined). */
  optional?: boolean;
  error?: string | undefined;
  step?: number;
  /** Hides the label visually (it stays available to screen readers). */
  compact?: boolean;
  /** Short explanation shown below the field. */
  hint?: string | undefined;
}

const toDisplay = (value: number | undefined, percent: boolean): string =>
  value === undefined ? '' : String(percent ? Math.round(value * 100 * 1e6) / 1e6 : value);

/** Numeric input that keeps the raw text while typing and commits parsed numbers. */
export const NumberField = ({ label, value, onChange, unit, percent = false, optional = false, error, step, compact = false, hint }: NumberFieldProps) => {
  const id = useId();
  const suffix = percent ? '%' : unit;
  const [text, setText] = useState(() => toDisplay(value, percent));

  const parse = (raw: string): number | undefined => {
    if (raw.trim() === '') return optional ? undefined : Number.NaN;
    const parsed = Number(raw.replace(',', '.'));
    return percent ? parsed / 100 : parsed;
  };

  // Re-sync the text only when the value was changed from outside (reload, discard, restore).
  useEffect(() => {
    if (!Object.is(parse(text), value)) setText(toDisplay(value, percent));
  }, [value, percent]);

  const handleChange = (raw: string) => {
    setText(raw);
    onChange(parse(raw));
  };

  return (
    <label className={`field${error ? ' field--invalid' : ''}`} htmlFor={id}>
      <span className={compact ? 'visually-hidden' : 'field__label'}>{label}</span>
      <span className="field__control">
        <input
          id={id}
          inputMode="decimal"
          value={text}
          step={step}
          aria-invalid={Boolean(error)}
          onChange={(e) => handleChange(e.target.value)}
        />
        {suffix && <span className="field__unit">{suffix}</span>}
      </span>
      {hint && !error && <span className="field__hint">{hint}</span>}
      {error && <span className="field__error">{error}</span>}
    </label>
  );
};
