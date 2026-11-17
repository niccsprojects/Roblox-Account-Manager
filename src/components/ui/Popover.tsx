import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { Popover, PopoverContent, createPopoverController } from "@ui-sdk/react/popover";

export function AnchoredPopover({
  open,
  onClose,
  anchorRef,
  side = "bottom",
  align = "end",
  sideOffset = 8,
  className = "",
  children,
}: {
  open: boolean;
  onClose: () => void;
  anchorRef: RefObject<HTMLElement | null>;
  side?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  sideOffset?: number;
  className?: string;
  children: ReactNode;
}) {
  const [controller] = useState(() => createPopoverController());
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open) {
      controller.close();
      return;
    }
    let live = true;
    void controller.open({ anchor: anchorRef.current ?? undefined }).then(() => {
      if (live) onCloseRef.current();
    });
    return () => {
      live = false;
    };
  }, [controller, open, anchorRef]);

  return (
    <Popover
      controller={controller}
      onOpenChange={(next, details) => {
        const target = details.event?.target;
        if (!next && details.reason === "outside-press" && target instanceof Node && anchorRef.current?.contains(target)) {
          details.cancel();
        }
      }}
    >
      <PopoverContent side={side} align={align} sideOffset={sideOffset} collisionPadding={10} className={className}>
        {children}
      </PopoverContent>
    </Popover>
  );
}
