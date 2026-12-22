import { useRef } from "react";
import { useModalClose } from "../../hooks/useModalClose";
import { useTr } from "../../i18n/text";

interface InstalledBrowserNoticeDialogProps {
  browserName: string | null;
  onContinue: () => void;
  onUseBundled: () => void;
  onClose: () => void;
}

export function InstalledBrowserNoticeDialog({
  browserName,
  onContinue,
  onUseBundled,
  onClose,
}: InstalledBrowserNoticeDialogProps) {
  const t = useTr();
  const { visible, closing, handleClose } = useModalClose(browserName !== null, onClose);
  const lastName = useRef("");
  if (browserName) lastName.current = browserName;

  if (!visible) return null;

  return (
    <div
      className={`fixed inset-0 z-[70] flex items-center justify-center bg-black/60 backdrop-blur-sm ${
        closing ? "animate-fade-out" : "animate-fade-in"
      }`}
      onClick={handleClose}
    >
      <div
        className={`theme-panel theme-border rounded-2xl border w-[420px] max-w-[calc(100vw-24px)] flex flex-col overflow-hidden shadow-2xl ${
          closing ? "animate-scale-out" : "animate-scale-in"
        }`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b theme-border">
          <div className="text-[15px] font-semibold text-[var(--panel-fg)]">{t("Installed browser")}</div>
        </div>
        <div className="p-4 space-y-3">
          <section className="theme-surface rounded-xl border theme-border p-3 text-[12px] leading-5 text-[var(--panel-fg)]">
            {t("RAM found {{browser}} on this computer and will open the account there.", {
              browser: lastName.current,
            })}{" "}
            {t("It starts with a throwaway profile that is deleted when you close the window.")}{" "}
            {t("RAM only writes this account's cookie into that profile and reads nothing back.")}
          </section>
          <div className="grid grid-cols-2 gap-1.5">
            <button onClick={onUseBundled} className="sidebar-btn-sm">
              {t("Use bundled instead")}
            </button>
            <button onClick={onContinue} className="sidebar-btn-sm">
              {t("Continue")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
