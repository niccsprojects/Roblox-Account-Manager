import { useEffect, useState } from "react";
import { useStore } from "../../store";
import { useTr } from "../../i18n/text";

export function StatusBar() {
  const t = useTr();
  const store = useStore();
  const [tickNow, setTickNow] = useState(Date.now());
  const selected = store.selectedIds.size;
  const total = store.accounts.length;
  const filtered = store.searchQuery ? store.groups.reduce((n, g) => n + g.accounts.length, 0) : total;
  const showPresence = store.settings?.General?.ShowPresence === "true";
  const onlineCount = showPresence
    ? store.accounts.filter((a) => (store.presenceByUserId.get(a.UserID) ?? 0) >= 1).length
    : 0;
  const inGameCount = showPresence
    ? store.accounts.filter((a) => (store.presenceByUserId.get(a.UserID) ?? 0) >= 2).length
    : 0;
  const launchedCount = store.launchedByProgram.size;
  const bottingActive = store.bottingStatus?.active === true;
  const nextRestartMs = bottingActive
    ? store.bottingStatus?.accounts
        ?.map((a) => a.nextRestartAtMs)
        .filter((v): v is number => typeof v === "number")
        .sort((a, b) => a - b)[0] ?? null
    : null;
  const bottingCountdown = nextRestartMs
    ? Math.max(0, Math.ceil((nextRestartMs - tickNow) / 1000))
    : null;
  const bottingLabel =
    bottingCountdown === null
      ? "-"
      : `${Math.floor(bottingCountdown / 60)}:${String(bottingCountdown % 60).padStart(2, "0")}`;
  const browserDownload = store.browserDownload;
  const browserDownloading = browserDownload?.active === true;
  const afkActive = store.afkStatus?.active === true;
  const afkNextMs = afkActive ? store.afkStatus?.nextCycleAtMs ?? null : null;
  const afkCountdown = afkNextMs ? Math.max(0, Math.ceil((afkNextMs - tickNow) / 1000)) : null;
  const afkLabel =
    afkCountdown === null
      ? "-"
      : `${Math.floor(afkCountdown / 60)}:${String(afkCountdown % 60).padStart(2, "0")}`;
  const scheduledClose = store.scheduledClose;
  const closeCountdown = scheduledClose
    ? Math.max(0, Math.ceil((scheduledClose.closeAtMs - tickNow) / 1000))
    : null;
  const closeLabel =
    closeCountdown === null
      ? "-"
      : `${Math.floor(closeCountdown / 60)}:${String(closeCountdown % 60).padStart(2, "0")}`;

  useEffect(() => {
    if (!bottingActive && !afkActive && !scheduledClose) return;
    setTickNow(Date.now());
    const timer = window.setInterval(() => setTickNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [bottingActive, afkActive, scheduledClose]);

  return (
    <div className="theme-surface theme-border flex items-center justify-between gap-3 px-4 py-2 border-t text-[12px] shrink-0">
      <div className="flex items-center min-w-0 overflow-hidden pr-1">
        <div
          className={`overflow-hidden transition-[max-width,opacity,margin] duration-150 ease-out ${
            selected > 0 ? "max-w-[120px] opacity-100 mr-4" : "max-w-0 opacity-0 mr-0"
          }`}
        >
            <span className="theme-accent flex items-center gap-1.5 shrink-0 whitespace-nowrap">
              <span className="w-2 h-2 rounded-full bg-[var(--accent-color)]" />
              <span>{selected}</span> {t("selected")}
            </span>
          </div>

        <div
          className={`flex items-center gap-4 min-w-0 transition-transform duration-150 ease-out ${
            selected > 0 ? "translate-x-0.5" : "translate-x-0"
          }`}
        >
          <span className="theme-muted shrink-0">
          {store.searchQuery ? (
            <>
              <span className="text-[var(--panel-fg)]">{filtered}</span> / {total} {t("accounts")}
            </>
          ) : (
            <>
              <span className="text-[var(--panel-fg)]">{total}</span> {t(total !== 1 ? "accounts" : "account")}
            </>
          )}
          </span>
          {showPresence && (
            <span className="theme-muted inline-flex items-center gap-3 shrink-0">
              <span className="inline-flex items-center gap-1">
                <span className="w-2 h-2 rounded-full bg-sky-500/80 animate-pulse" />
                <span className="text-sky-400/90">{onlineCount}</span> {t("online")}
              </span>
              <span className="inline-flex items-center gap-1">
                <span className="w-2 h-2 rounded-full bg-emerald-500/80 animate-pulse" />
                <span className="text-emerald-400/90">{inGameCount}</span> {t("in game")}
              </span>
            </span>
          )}
          {launchedCount > 0 && (
            <span className="theme-muted inline-flex items-center gap-1 shrink-0">
              <span className="w-2 h-2 rounded-full bg-amber-500/90" />
              <span className="text-amber-300/90">{launchedCount}</span> {t("launched")}
            </span>
          )}
          {bottingActive && (
            <span className="theme-muted inline-flex items-center gap-1 shrink-0">
              <span className="w-2 h-2 rounded-full bg-fuchsia-400 animate-pulse" />
              <span className="text-fuchsia-300/90">{t("botting")}</span>
              <span className="text-fuchsia-200/90">{t("next")} {bottingLabel}</span>
            </span>
          )}
          {afkActive && (
            <span className="theme-muted inline-flex items-center gap-1 shrink-0">
              <span className="w-2 h-2 rounded-full bg-cyan-400 animate-pulse" />
              <span className="text-cyan-300/90">{t("afk")}</span>
              <span className="text-cyan-200/90">{t("next")} {afkLabel}</span>
            </span>
          )}
          {store.launchProgress?.mode === "multi" && (
            <span className="theme-muted inline-flex items-center gap-1 shrink-0">
              <span className="w-2 h-2 rounded-full bg-[var(--accent-color)] animate-pulse" />
              <span className="text-[var(--panel-fg)]">
                {t("Joining {{current}}/{{total}}", {
                  current: store.launchProgress.current,
                  total: store.launchProgress.total,
                })}
              </span>
              <button
                onClick={() => void store.cancelLaunch()}
                className="ml-1 hover:text-[var(--panel-fg)] hover:underline underline-offset-2"
              >
                {t("Stop")}
              </button>
            </span>
          )}
          {scheduledClose && (
            <span className="theme-muted inline-flex items-center gap-1 shrink-0">
              <span className="w-2 h-2 rounded-full bg-amber-400 animate-pulse" />
              <span className="text-amber-200/90">
                {t("Closing {{count}} in {{time}}", { count: scheduledClose.userIds.length, time: closeLabel })}
              </span>
              <button
                onClick={() => void store.cancelScheduledClose()}
                className="ml-1 text-amber-300/90 hover:text-amber-100 hover:underline underline-offset-2"
              >
                {t("Cancel")}
              </button>
            </span>
          )}
          {browserDownloading && (
            <span className="theme-muted inline-flex items-center gap-2 shrink-0">
              <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
              <span className="text-emerald-300/90">
                {browserDownload?.stage === "downloading" && browserDownload.percent !== null
                  ? t("Downloading browser ({{percent}}%)", { percent: browserDownload.percent })
                  : t("Preparing browser...")}
              </span>
              <span className="h-1 w-24 overflow-hidden rounded-full bg-zinc-800">
                <span
                  className="block h-full rounded-full bg-emerald-500/70 transition-all duration-300"
                  style={{
                    width:
                      browserDownload?.stage === "downloading" && browserDownload.percent !== null
                        ? `${browserDownload.percent}%`
                        : "100%",
                  }}
                />
              </span>
            </span>
          )}
        </div>
      </div>
      <div className="theme-muted flex items-center gap-3 shrink-0 text-[12px]">
        <span className="shrink-0 font-medium">{t("Legend:")}</span>
        <span className="inline-flex items-center gap-1 shrink-0">
          <span className="w-2.5 h-2.5 rounded-full bg-red-500" style={{ boxShadow: "0 0 0 1px var(--app-bg)" }} />
          {t("invalid")}
        </span>
        <span className="inline-flex items-center gap-1 shrink-0">
          <span className="w-2.5 h-2.5 rounded-full bg-amber-400" style={{ boxShadow: "0 0 0 1px var(--app-bg)" }} />
          {t("aged")}
        </span>
        <span className="inline-flex items-center gap-1 shrink-0">
          <span className="w-2.5 h-2.5 rounded-full bg-amber-500" style={{ boxShadow: "0 0 0 1px var(--app-bg)" }} />
          {t("launched")}
        </span>
        <span className="inline-flex items-center gap-1 shrink-0">
          <span className="w-2.5 h-2.5 rounded-full bg-sky-500" style={{ boxShadow: "0 0 0 1px var(--app-bg)" }} />
          {t("online")}
        </span>
        <span className="inline-flex items-center gap-1 shrink-0">
          <span className="w-2.5 h-2.5 rounded-full bg-emerald-500" style={{ boxShadow: "0 0 0 1px var(--app-bg)" }} />
          {t("in game")}
        </span>
        <span className="inline-flex items-center gap-1 shrink-0">
          <span className="w-2.5 h-2.5 rounded-full bg-violet-500" style={{ boxShadow: "0 0 0 1px var(--app-bg)" }} />
          {t("studio")}
        </span>
      </div>
    </div>
  );
}
