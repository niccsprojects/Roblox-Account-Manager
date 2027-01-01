import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useTr } from "../../i18n/text";

interface OldData {
  folder: string;
  savedAtMs: number;
}

export function OldDataOffer({ className, foundClassName = className }: { className: string; foundClassName?: string }) {
  const t = useTr();
  const [found, setFound] = useState<OldData | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    invoke<OldData | null>("find_old_data")
      .then((data) => current && setFound(data))
      .catch(() => {});
    invoke<string | null>("old_data_error")
      .then((reason) => current && reason && setError(t("Your old data could not be brought back. {{reason}}", { reason })))
      .catch(() => {});
    return () => {
      current = false;
    };
  }, []);

  async function bringBack(folder: string) {
    setBusy(true);
    setError("");
    try {
      await invoke("use_old_data", { folder });
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  async function chooseFolder() {
    const folder = await open({ directory: true, title: t("Choose the folder of your old RAM") });
    if (typeof folder === "string") await bringBack(folder);
  }

  return (
    <div className={`text-[12px] ${found ? foundClassName : className}`}>
      {found ? (
        <div className="theme-border flex items-center justify-between gap-4 rounded-xl border px-4 py-3 text-left">
          <div className="min-w-0">
            <p className="text-[13px] font-medium text-[var(--panel-fg)]">{t("Accounts from your old RAM found")}</p>
            <p className="theme-muted truncate" title={found.folder}>
              {found.folder}
            </p>
            <p className="theme-muted">
              {t("Last saved {{date}}", { date: new Date(found.savedAtMs).toLocaleString() })}
            </p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={() => void bringBack(found.folder)}
            className="theme-btn h-9 shrink-0 px-[18px] text-[12.5px] font-medium !border-[var(--accent-color)] !text-[var(--panel-fg)] disabled:opacity-50"
          >
            {t("Bring back")}
          </button>
        </div>
      ) : null}
      <p className={`theme-muted text-center ${found ? "mt-2" : ""}`}>
        {found ? t("Not the right one?") : t("Used RAM before and your accounts are missing?")}{" "}
        <button
          type="button"
          disabled={busy}
          onClick={() => void chooseFolder()}
          className="theme-accent underline-offset-2 hover:underline"
        >
          {t("Choose its folder")}
        </button>
      </p>
      {error ? <p className="mt-2 text-center text-red-300">{error}</p> : null}
    </div>
  );
}
