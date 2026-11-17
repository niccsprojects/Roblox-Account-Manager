import type { ServerData } from "./types";
import { useTr } from "../../i18n/text";
import { ContextMenuPopup, MenuDivider, MenuEntry } from "../ui/Menu";

export function ServerContextMenu({
  x,
  y,
  onClose,
  onJoin,
  onCopyJobId,
  onLoadRegion,
}: {
  x: number;
  y: number;
  server: ServerData;
  onClose: () => void;
  onJoin: () => void;
  onCopyJobId: () => void;
  onLoadRegion: () => void;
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
        {t("Join Server")}
      </MenuEntry>
      <MenuEntry
        onSelect={onCopyJobId}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-zinc-300 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-zinc-500">
          <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
          <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
        </svg>
        {t("Copy Job ID")}
      </MenuEntry>
      <MenuDivider className="h-px bg-zinc-800 my-0.5" />
      <MenuEntry
        onSelect={onLoadRegion}
        className="flex items-center gap-2.5 w-full px-3 py-1.5 text-[12px] text-zinc-300 text-left"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-sky-400">
          <circle cx="12" cy="12" r="10" />
          <path d="M2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" />
        </svg>
        {t("Load Region")}
      </MenuEntry>
    </ContextMenuPopup>
  );
}
