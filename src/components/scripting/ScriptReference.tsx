import { useState } from "react";
import { useTr } from "../../i18n/text";
import { SCRIPT_COMMANDS, SCRIPT_FUNCTIONS } from "../../scripting/reference";
import { useStore } from "../../store";
import { fieldClass } from "./styles";

export function ScriptReference() {
  const t = useTr();
  const store = useStore();
  const [query, setQuery] = useState("");
  const needle = query.trim().toLowerCase();
  const functions = SCRIPT_FUNCTIONS.filter(
    (entry) => entry.name.toLowerCase().includes(needle) || t(entry.description).toLowerCase().includes(needle)
  );
  const commands = SCRIPT_COMMANDS.filter((command) => command.includes(needle));

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    store.addToast(t("Copied"));
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="px-3 pb-2">
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("Search functions and commands")}
          aria-label={t("Search functions and commands")}
          className={`${fieldClass} w-full`}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-1.5 pb-2">
        {functions.map((entry) => (
          <button
            key={entry.name}
            type="button"
            title={t("Click to copy")}
            onClick={() => void copy(entry.usage)}
            className="block w-full rounded-md px-1.5 py-1 text-left hover:bg-[var(--row-hover)]"
          >
            <span className="block truncate font-mono text-[11.5px] text-[var(--panel-fg)]">{entry.usage}</span>
            <span className="theme-muted block text-[11.5px]">{t(entry.description)}</span>
          </button>
        ))}
        {commands.length > 0 && (
          <h4 className="px-1.5 pt-2 pb-1 text-[12px] font-medium text-[var(--panel-fg)]">{t("Commands for ram.invoke")}</h4>
        )}
        {commands.map((command) => (
          <button
            key={command}
            type="button"
            title={t("Click to copy")}
            onClick={() => void copy(command)}
            className="theme-muted block w-full truncate rounded-md px-1.5 py-0.5 text-left font-mono text-[11.5px] hover:bg-[var(--row-hover)] hover:!text-[var(--panel-fg)]"
          >
            {command}
          </button>
        ))}
        {functions.length + commands.length === 0 && (
          <p className="theme-muted px-1.5 text-[12px]">{t("No matches")}</p>
        )}
      </div>
    </div>
  );
}
