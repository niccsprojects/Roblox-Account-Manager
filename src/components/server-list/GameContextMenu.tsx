import type { GameEntry } from "./types";
import { useTr } from "../../i18n/text";
import { ContextMenuPopup, MenuDivider, MenuEntry } from "../ui/Menu";

export function GameContextMenu({
  x,
  y,
  onClose,
  onJoin,
  onFavorite,
  onCopyPlaceId,
}: {
  x: number;
  y: number;
  game: GameEntry;
  onClose: () => void;
  onJoin: () => void;
  onFavorite: () => void;
  onCopyPlaceId: () => void;
}) {
  const t = useTr();
  return (
    <ContextMenuPopup position={{ x, y }} onClose={onClose} className="w-44 py-1">
      <MenuEntry
        onSelect={onJoin}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-zinc-300 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-emerald-400">
          <polygon points="5 3 19 12 5 21 5 3" />
        </svg>
        {t("Join Game")}
      </MenuEntry>
      <MenuEntry
        onSelect={onFavorite}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-zinc-300 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-amber-400">
          <polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2" />
        </svg>
        {t("Favorite")}
      </MenuEntry>
      <MenuDivider className="h-px bg-zinc-800 my-0.5" />
      <MenuEntry
        onSelect={onCopyPlaceId}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-zinc-300 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-zinc-500">
          <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
          <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
        </svg>
        {t("Copy Place ID")}
      </MenuEntry>
    </ContextMenuPopup>
  );
}
