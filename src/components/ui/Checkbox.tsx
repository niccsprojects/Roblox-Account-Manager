import { Checkbox as SdkCheckbox } from "@ui-sdk/react/checkbox";
import { Check } from "lucide-react";

export function Checkbox({
  checked,
  onChange,
  disabled,
  ariaLabel,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  ariaLabel?: string;
}) {
  return (
    <SdkCheckbox
      checked={checked}
      disabled={disabled}
      aria-label={ariaLabel}
      onCheckedChange={(next) => onChange(next === true)}
      className="theme-check shrink-0"
    >
      <Check size={11} strokeWidth={3} className="theme-check-icon" />
    </SdkCheckbox>
  );
}
