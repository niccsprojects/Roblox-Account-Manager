import { useEffect, useState } from "react";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";

const IS_MAC = navigator.userAgent.includes("Macintosh");

async function fillsWorkArea(): Promise<boolean> {
  const [monitor, size] = await Promise.all([currentMonitor(), getCurrentWindow().outerSize()]);
  if (!monitor) return false;
  const area = monitor.workArea.size;
  return size.width >= area.width && size.height >= area.height;
}

export function useWindowMaximized(enabled = true): boolean {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!enabled) return;
    const appWindow = getCurrentWindow();
    const update = () => {
      (IS_MAC ? fillsWorkArea() : appWindow.isMaximized()).then(setMaximized).catch(() => {});
    };
    update();
    const unlisten = appWindow.onResized(update);
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, [enabled]);

  return maximized;
}
