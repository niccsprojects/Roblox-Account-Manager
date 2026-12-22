import { useMemo, type InputEvent } from "react";
import {
  NumberInput,
  NumberInputControl,
  NumberInputDecrement,
  NumberInputGroup,
  NumberInputIncrement,
} from "@ui-sdk/react/number-input";

function stepPrecision(step: number): number {
  const text = String(step);
  if (text.includes("e-") || text.includes("E-")) {
    const exp = Number.parseInt(text.split(/e-/i)[1] || "0", 10);
    return Number.isFinite(exp) ? Math.max(0, exp) : 0;
  }
  const dot = text.indexOf(".");
  return dot >= 0 ? text.length - dot - 1 : 0;
}

function typeDecimalPoint(e: InputEvent<HTMLInputElement>) {
  const data = (e.nativeEvent as globalThis.InputEvent).data;
  if (!data?.includes(",")) return;
  e.preventDefault();
  document.execCommand("insertText", false, data.replace(/,/g, "."));
}

const stepButtonClass =
  "flex h-1/2 items-center justify-center text-[9px] text-[var(--panel-muted)] hover:text-[var(--panel-fg)] hover:bg-[rgba(255,255,255,0.06)] transition disabled:opacity-50 disabled:cursor-not-allowed";

export function NumericInput({
  value,
  onChange,
  onCommit,
  min,
  max,
  step = 1,
  integer,
  disabled,
  showStepper,
  className,
  containerClassName,
  incrementLabel = "Increment",
  decrementLabel = "Decrement",
}: {
  value: number;
  onChange: (value: number) => void;
  onCommit?: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  integer?: boolean;
  disabled?: boolean;
  showStepper?: boolean;
  className?: string;
  containerClassName?: string;
  incrementLabel?: string;
  decrementLabel?: string;
}) {
  const effectiveStep = Number.isFinite(step) && step > 0 ? step : 1;
  const preferInteger = integer ?? Number.isInteger(effectiveStep);
  const format = useMemo<Intl.NumberFormatOptions>(
    () => ({ useGrouping: false, maximumFractionDigits: preferInteger ? 0 : stepPrecision(effectiveStep) }),
    [effectiveStep, preferInteger]
  );

  return (
    <NumberInput
      value={value}
      min={min}
      max={max}
      step={preferInteger ? Math.max(1, Math.round(effectiveStep)) : effectiveStep}
      format={format}
      disabled={disabled}
      onValueChange={(next) => {
        if (next !== null && next !== value) onChange(next);
      }}
      onValueCommit={(next) => {
        if (next !== null) onCommit?.(next);
      }}
    >
      <NumberInputGroup className={containerClassName || "relative w-full"}>
        <NumberInputControl className={className} onBeforeInput={typeDecimalPoint} />
        {showStepper ? (
          <div className="absolute inset-y-1 right-1 flex w-7 flex-col overflow-hidden rounded-md border theme-border bg-[linear-gradient(180deg,rgba(255,255,255,0.12),rgba(255,255,255,0.03))]">
            <NumberInputIncrement aria-label={incrementLabel} className={`${stepButtonClass} border-b theme-border`}>
              ^
            </NumberInputIncrement>
            <NumberInputDecrement aria-label={decrementLabel} className={stepButtonClass}>
              v
            </NumberInputDecrement>
          </div>
        ) : null}
      </NumberInputGroup>
    </NumberInput>
  );
}
