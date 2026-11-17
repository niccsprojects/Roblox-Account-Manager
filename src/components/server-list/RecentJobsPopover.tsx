import { RecentJobsList } from "./RecentJobsList";
import { useTr } from "../../i18n/text";
import { AnchoredPopover } from "../ui/Popover";

export function RecentJobsPopover({
  open,
  onClose,
  anchorRef,
  onSelect,
}: {
  open: boolean;
  onClose: () => void;
  anchorRef: React.RefObject<HTMLButtonElement | null>;
  onSelect: (raw: string) => void;
}) {
  const t = useTr();
  return (
    <AnchoredPopover
      open={open}
      onClose={onClose}
      anchorRef={anchorRef}
      className="theme-modal-scope theme-panel theme-border w-[320px] max-h-[min(440px,var(--available-height))] bg-zinc-900 border border-zinc-700/60 rounded-xl shadow-2xl p-2 flex flex-col overflow-hidden outline-none origin-(--transform-origin)"
    >
      <div className="text-[10px] font-semibold uppercase tracking-wider text-zinc-500 px-1 pb-2">
        {t("Recent servers")}
      </div>
      <div className="flex-1 min-h-0">
        <RecentJobsList
          onSelect={(raw) => {
            onSelect(raw);
            onClose();
          }}
        />
      </div>
    </AnchoredPopover>
  );
}
