import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useConfirm } from "../../hooks/usePrompt";
import { tr } from "../../i18n/text";

export function QuitGuard() {
  const confirm = useConfirm();

  useEffect(() => {
    const unlisten = listen<number>("confirm-quit", async (event) => {
      const quit = await confirm(
        tr("Quitting also closes all {{count}} open Roblox clients. Quit anyway?", { count: event.payload }),
        true
      );
      await invoke("answer_quit", { quit });
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [confirm]);

  return null;
}
