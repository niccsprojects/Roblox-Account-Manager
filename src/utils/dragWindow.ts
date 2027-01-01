import type { MouseEvent as ReactMouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { IS_MAC } from "./platform";

export function dragWindow(down: ReactMouseEvent) {
  if (!IS_MAC) {
    void getCurrentWindow().startDragging();
    return;
  }
  if (down.button !== 0) return;
  down.preventDefault();

  const grab = { grabX: down.clientX, grabY: down.clientY };
  const stop = () => {
    window.removeEventListener("mousemove", move);
    window.removeEventListener("mouseup", stop);
  };
  const move = (e: MouseEvent) => {
    if (e.buttons & 1) void invoke("move_window_to_pointer", grab);
    else stop();
  };
  window.addEventListener("mousemove", move);
  window.addEventListener("mouseup", stop);
}
