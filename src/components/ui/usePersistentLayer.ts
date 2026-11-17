import { useEffect, type RefObject } from "react";
import { bindPersistentLayer } from "@ui-sdk/core";

export function usePersistentLayer(ref: RefObject<HTMLElement | null>, active = true) {
  useEffect(() => {
    const el = ref.current;
    if (!active || !el) return;
    if (!el.matches(":popover-open")) el.showPopover();
    const release = bindPersistentLayer(el);
    return () => {
      release();
      if (el.isConnected && el.matches(":popover-open")) el.hidePopover();
    };
  }, [ref, active]);
}
