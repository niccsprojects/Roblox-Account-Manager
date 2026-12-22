import { useMemo } from "react";
import {
  Select as SdkSelect,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@ui-sdk/react/select";
import { useTr } from "../../i18n/text";
import { ChevronDown } from "lucide-react";

interface SelectOption {
  value: string;
  label: string;
}

interface SelectProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  className?: string;
  disabled?: boolean;
}

export function Select({ value, options, onChange, className = "", disabled = false }: SelectProps) {
  const t = useTr();
  const items = useMemo(
    () => options.map((o) => ({ value: o.value, label: t(o.label) })),
    [options, t]
  );
  const known = items.some((o) => o.value === value);

  return (
    <div className={`relative theme-modal-scope ${className}`}>
      <SdkSelect
        items={items}
        value={known ? value : null}
        placeholder={t(value)}
        disabled={disabled}
        onValueChange={(next) => {
          if (typeof next === "string") onChange(next);
        }}
      >
        <SelectTrigger
          className={`group w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-xs text-left transition-colors ${
            disabled
              ? "cursor-not-allowed border border-zinc-800/60 bg-zinc-800/40 text-zinc-500"
              : "bg-zinc-800/50 border border-zinc-700/50 text-zinc-300 hover:border-zinc-600 focus:outline-none focus:border-zinc-600"
          }`}
        >
          <SelectValue className="truncate" />
          <ChevronDown
            size={10}
            strokeWidth={2.5}
            className="shrink-0 text-zinc-500 transition-transform group-data-open:rotate-180"
          />
        </SelectTrigger>
        <SelectContent
          sideOffset={4}
          collisionPadding={10}
          className="theme-modal-scope theme-panel theme-border w-(--anchor-width) max-h-[min(280px,var(--available-height))] bg-zinc-900 border border-zinc-700/60 rounded-lg shadow-2xl py-0.5 overflow-y-auto overscroll-contain origin-(--transform-origin)"
        >
          {items.map((o) => (
            <SelectItem
              key={o.value}
              value={o.value}
              className={({ selected, highlighted }) =>
                `w-full text-left px-2.5 py-1.5 text-xs cursor-default outline-none transition-colors ${
                  selected
                    ? "bg-[var(--textboxes-bg)] text-[var(--textboxes-fg)] outline -outline-offset-1 outline-[var(--accent-color)]"
                    : highlighted
                      ? "text-zinc-300 bg-[var(--row-hover)]"
                      : "text-zinc-300"
                }`
              }
            >
              {o.label}
            </SelectItem>
          ))}
        </SelectContent>
      </SdkSelect>
    </div>
  );
}
