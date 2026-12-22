import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  Menu,
  MenuContent,
  MenuItem as SdkMenuItem,
  MenuSeparator,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
  MenuTrigger,
  createMenuController,
} from "@ui-sdk/react/menu";
import { useTr } from "../../i18n/text";

export interface MenuItem {
  label: string;
  action?: () => void;
  separator?: boolean;
  submenu?: MenuItem[];
  devOnly?: boolean;
  className?: string;
}

export const menuPanelClass =
  "theme-modal-scope theme-panel theme-border bg-zinc-900/95 backdrop-blur-xl border border-zinc-700/50 rounded-xl shadow-2xl outline-none max-h-(--available-height) overflow-y-auto";

const focusRing =
  "outline-none focus-visible:outline-1 focus-visible:outline-solid focus-visible:outline-[var(--accent-color)] focus-visible:-outline-offset-1";

export function MenuEntry({
  onSelect,
  className = "",
  highlightClassName = "bg-[var(--row-hover)]",
  keepOpen = false,
  children,
}: {
  onSelect: () => void;
  className?: string;
  highlightClassName?: string;
  keepOpen?: boolean;
  children: ReactNode;
}) {
  return (
    <SdkMenuItem
      closeOnSelect={!keepOpen}
      onSelect={() => {
        onSelect();
      }}
      className={({ highlighted }) =>
        `cursor-default ${focusRing} ${highlighted ? highlightClassName : ""} ${className}`
      }
    >
      {children}
    </SdkMenuItem>
  );
}

export function MenuDivider({ className = "my-1 border-t border-zinc-800/80" }: { className?: string }) {
  return <MenuSeparator className={className} />;
}

export function MenuItems({ items }: { items: MenuItem[] }) {
  const t = useTr();
  return (
    <>
      {items.map((item, i) => {
        if (item.separator) return <MenuDivider key={i} />;
        if (item.submenu) {
          return (
            <MenuSub key={i}>
              <MenuSubTrigger
                className={`flex w-[calc(100%-0.5rem)] items-center justify-between px-3 py-1.5 text-[13px] text-left rounded-md mx-1 cursor-default text-zinc-300 data-highlighted:bg-[var(--row-hover)] data-open:bg-[var(--textboxes-bg)] data-open:text-[var(--panel-fg)] ${focusRing}`}
              >
                <span>{t(item.label)}</span>
                <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="text-zinc-600">
                  <path d="m9 18 6-6-6-6" />
                </svg>
              </MenuSubTrigger>
              <MenuSubContent sideOffset={2} collisionPadding={8} className={`${menuPanelClass} min-w-[200px] py-1 pl-1`}>
                <MenuItems items={item.submenu} />
              </MenuSubContent>
            </MenuSub>
          );
        }
        return (
          <MenuEntry
            key={i}
            onSelect={() => item.action?.()}
            className={`flex items-center px-3 py-1.5 text-[13px] rounded-md mx-1 ${item.className || "text-zinc-300"}`}
          >
            {t(item.label)}
          </MenuEntry>
        );
      })}
    </>
  );
}

export function ContextMenuPopup({
  position,
  onClose,
  className = "",
  children,
}: {
  position: { x: number; y: number } | null;
  onClose: () => void;
  className?: string;
  children: ReactNode;
}) {
  const [controller] = useState(() => createMenuController());
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const x = position?.x;
  const y = position?.y;

  useEffect(() => {
    if (x === undefined || y === undefined) {
      controller.close();
      return;
    }
    let live = true;
    if (controller.isOpen()) controller.close();
    void controller.open({ anchor: { x, y }, focus: "popup" }).then(() => {
      if (live) onCloseRef.current();
    });
    return () => {
      live = false;
    };
  }, [controller, x, y]);

  return (
    <Menu controller={controller} modal={false}>
      <MenuContent side="right" align="start" sideOffset={0} collisionPadding={8} className={`${menuPanelClass} ${className}`}>
        {children}
      </MenuContent>
    </Menu>
  );
}

export function DropdownMenu({
  trigger,
  triggerClassName = "",
  triggerLabel,
  className = "",
  panelClassName = menuPanelClass,
  side = "bottom",
  align = "end",
  sideOffset = 6,
  children,
}: {
  trigger: ReactNode;
  triggerClassName?: string | ((state: { open: boolean }) => string);
  triggerLabel?: string;
  className?: string;
  panelClassName?: string;
  side?: "top" | "bottom";
  align?: "start" | "center" | "end";
  sideOffset?: number;
  children: ReactNode;
}) {
  return (
    <Menu>
      <MenuTrigger className={triggerClassName} aria-label={triggerLabel}>
        {trigger}
      </MenuTrigger>
      <MenuContent side={side} align={align} sideOffset={sideOffset} collisionPadding={8} className={`${panelClassName} ${className}`}>
        {children}
      </MenuContent>
    </Menu>
  );
}
