import { memo, useEffect, useRef, useState } from "react";
import { useTr } from "../../i18n/text";
import type { ScriptLogEntry } from "../../scripting/types";
import { buttonClass, quietButtonClass } from "./styles";

const LEVEL_CLASS = {
  error: "text-red-300",
  warn: "text-amber-300",
  info: "text-[var(--panel-fg)]",
  debug: "theme-muted",
};

const TIME = new Intl.DateTimeFormat([], {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",
});

const LogRow = memo(function LogRow({ log }: { log: ScriptLogEntry }) {
  return (
    <div title={log.detail} className="flex gap-2.5">
      <span className="theme-muted shrink-0 select-none">{TIME.format(log.at)}</span>
      <span className={`min-w-0 break-words whitespace-pre-wrap ${LEVEL_CLASS[log.level]}`}>{log.message}</span>
    </div>
  );
});

export function ScriptOutput({ logs, onClear }: { logs: ScriptLogEntry[]; onClear: () => void }) {
  const t = useTr();
  const [problemsOnly, setProblemsOnly] = useState(false);
  const [following, setFollowing] = useState(true);
  const listRef = useRef<HTMLDivElement>(null);
  const lastTopRef = useRef(0);
  const visible = problemsOnly ? logs.filter((log) => log.level === "error" || log.level === "warn") : logs;

  useEffect(() => {
    if (following) listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
  }, [visible.length, visible[visible.length - 1]?.id, following]);

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div
        ref={listRef}
        role="log"
        aria-label={t("Output")}
        tabIndex={0}
        onScroll={(event) => {
          const { scrollHeight, scrollTop, clientHeight } = event.currentTarget;
          const atEnd = scrollHeight - scrollTop - clientHeight < 28;
          const movedUp = scrollTop < lastTopRef.current;
          lastTopRef.current = scrollTop;
          if (atEnd || movedUp) setFollowing(atEnd);
        }}
        style={{ overflowAnchor: following ? "none" : "auto" }}
        className="min-h-0 flex-1 overflow-y-auto px-3 pb-2 font-mono text-[11.5px] leading-[1.7] -outline-offset-1 outline-[var(--accent-color)] select-text focus-visible:outline-1"
      >
        {visible.length === 0 && (
          <p className="theme-muted font-sans text-[12px]">
            {problemsOnly ? t("No problems") : t("Nothing yet. Output appears here when the script runs.")}
          </p>
        )}
        {visible.map((log) => (
          <LogRow key={log.id} log={log} />
        ))}
      </div>
      {!following && visible.length > 0 && (
        <button type="button" onClick={() => setFollowing(true)} className={`${buttonClass} absolute right-3 bottom-10`}>
          {t("Jump to latest")}
        </button>
      )}
      <div className="flex shrink-0 justify-end px-1.5 pb-1">
        <button
          type="button"
          aria-pressed={problemsOnly}
          onClick={() => setProblemsOnly((only) => !only)}
          className={`${quietButtonClass} ${problemsOnly ? "!text-[var(--panel-fg)]" : ""}`}
        >
          {t("Problems only")}
        </button>
        <button type="button" onClick={onClear} disabled={logs.length === 0} className={quietButtonClass}>
          {t("Clear")}
        </button>
      </div>
    </div>
  );
}
