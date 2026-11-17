import { Switch, SwitchThumb } from "@ui-sdk/react/switch";
import { useTr } from "../../i18n/text";

export function ToggleRow({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  const t = useTr();
  return (
    <label className="flex items-center justify-between py-1.5">
      <span className="text-xs text-[var(--panel-fg)]">{t(label)}</span>
      <Switch
        checked={checked}
        onCheckedChange={(next) => onChange(next)}
        className="w-8 h-[18px] rounded-full transition-colors relative border bg-[var(--toggle-off-bg)] border-[var(--toggle-off-bg)] data-checked:bg-[var(--toggle-on-bg)] data-checked:border-[var(--toggle-on-bg)]"
      >
        <SwitchThumb className="w-3.5 h-3.5 rounded-full bg-[var(--toggle-knob-bg)] absolute top-[2px] left-[2px] transition-all data-checked:left-[17px]" />
      </Switch>
    </label>
  );
}
