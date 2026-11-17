import { useTr } from "../../i18n/text";
import { ContextMenuPopup, MenuDivider, MenuEntry } from "../ui/Menu";

export function FavoriteContextMenu({
  x,
  y,
  onClose,
  onJoin,
  onRename,
  onRemove,
  onCopyPlaceId,
}: {
  x: number;
  y: number;
  onClose: () => void;
  onJoin: () => void;
  onRename: () => void;
  onRemove: () => void;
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
        onSelect={onRename}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-zinc-300 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-zinc-500">
          <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
          <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
        </svg>
        {t("Rename")}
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
      <MenuEntry
        onSelect={onRemove}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-red-400 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
          <polyline points="3 6 5 6 21 6" />
          <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
        </svg>
        {t("Remove")}
      </MenuEntry>
    </ContextMenuPopup>
  );
}
