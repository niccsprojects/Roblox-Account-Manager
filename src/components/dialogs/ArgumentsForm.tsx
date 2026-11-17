import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useStore } from "../../store";
import { useTr } from "../../i18n/text";
import { AnchoredPopover } from "../ui/Popover";
import { Checkbox } from "../ui/Checkbox";

export function ArgumentsForm({
  open,
  onClose,
  anchorRef,
}: {
  open: boolean;
  onClose: () => void;
  anchorRef: React.RefObject<HTMLButtonElement | null>;
}) {
  const t = useTr();
  const store = useStore();
  const [isTeleport, setIsTeleport] = useState(false);
  const [useOldJoin, setUseOldJoin] = useState(false);

  useEffect(() => {
    if (!open) return;
    const s = store.settings;
    if (s?.Developer) {
      setIsTeleport(s.Developer.IsTeleport === "true");
      setUseOldJoin(s.Developer.UseOldJoin === "true");
    }
  }, [open]);

  function toggle(key: string, val: boolean, setter: (v: boolean) => void) {
    setter(val);
    invoke("update_setting", { section: "Developer", key, value: String(val) }).catch(() => {});
  }

  return (
    <AnchoredPopover
      open={open}
      onClose={onClose}
      anchorRef={anchorRef}
      className="theme-modal-scope theme-panel theme-border w-[280px] max-h-[min(440px,var(--available-height))] bg-zinc-900 border border-zinc-700/60 rounded-xl shadow-2xl p-3 space-y-2.5 overflow-y-auto outline-none origin-(--transform-origin)"
    >
      <div className="text-[10px] font-semibold uppercase tracking-wider text-zinc-500">
        {t("Launch Arguments")}
      </div>

      <label className="flex items-center gap-2 cursor-pointer">
        <Checkbox checked={isTeleport} onChange={(v) => toggle("IsTeleport", v, setIsTeleport)} />
        <span className="text-xs text-zinc-300">{t("Is Teleport")}</span>
      </label>

      <label className="flex items-center gap-2 cursor-pointer">
        <Checkbox checked={useOldJoin} onChange={(v) => toggle("UseOldJoin", v, setUseOldJoin)} />
        <span className="text-xs text-zinc-300">{t("Use Old Join Method")}</span>
      </label>
    </AnchoredPopover>
  );
}
