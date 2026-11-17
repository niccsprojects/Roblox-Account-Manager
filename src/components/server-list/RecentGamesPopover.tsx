import { RecentGamesList } from "./RecentGamesList";
import { useTr } from "../../i18n/text";
import { AnchoredPopover } from "../ui/Popover";

export function RecentGamesPopover({
  open,
  onClose,
  anchorRef,
  userId,
  maxRecent,
  onSelect,
}: {
  open: boolean;
  onClose: () => void;
  anchorRef: React.RefObject<HTMLButtonElement | null>;
  userId: number | null;
  maxRecent: number;
  onSelect: (placeId: number) => void;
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
        {t("Recent games")}
      </div>
      <div className="flex-1 min-h-0">
        <RecentGamesList
          userId={userId}
          maxRecent={maxRecent}
          onSelect={(placeId) => {
            onSelect(placeId);
            onClose();
          }}
        />
      </div>
    </AnchoredPopover>
  );
}
