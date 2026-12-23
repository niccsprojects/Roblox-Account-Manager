import { useState } from "react";
import { useTr } from "../../i18n/text";
import type { ScriptTemplate } from "../../scripting/scripts";
import type { ManagedScript, ScriptRuntimeState } from "../../scripting/types";
import { ContextMenuPopup, DropdownMenu, MenuDivider, MenuEntry, MenuItems, type MenuItem } from "../ui/Menu";
import { buttonClass, fieldClass } from "./styles";

const SEARCH_FROM = 8;

const TEMPLATES: { id: ScriptTemplate; label: string }[] = [
  { id: "monitor", label: "Window monitor" },
  { id: "discord", label: "Discord bridge" },
  { id: "hub", label: "Hub link" },
];

function StatusText({ runtime }: { runtime: ScriptRuntimeState }) {
  const t = useTr();
  if (runtime.status === "running") return <span className="text-emerald-400">{t("Running")}</span>;
  if (runtime.status === "error") {
    return (
      <span className="text-red-300">
        {runtime.errorLine ? t("Error on line {{line}}", { line: runtime.errorLine }) : t("Error")}
      </span>
    );
  }
  return <span className="theme-muted">{t("Off")}</span>;
}

export function ScriptList({
  scripts,
  loaded,
  selectedId,
  runtimeOf,
  isUnsaved,
  menuFor,
  onSelect,
  onCreate,
}: {
  scripts: ManagedScript[];
  loaded: boolean;
  selectedId: string | null;
  runtimeOf: (scriptId: string) => ScriptRuntimeState;
  isUnsaved: (script: ManagedScript) => boolean;
  menuFor: (script: ManagedScript) => MenuItem[];
  onSelect: (scriptId: string) => void;
  onCreate: (template: ScriptTemplate) => void;
}) {
  const t = useTr();
  const [query, setQuery] = useState("");
  const [menu, setMenu] = useState<{ scriptId: string; x: number; y: number } | null>(null);
  const needle = query.trim().toLowerCase();
  const visible = scripts.filter((script) => script.name.toLowerCase().includes(needle));
  const menuScript = scripts.find((script) => script.id === menu?.scriptId);

  return (
    <nav aria-label={t("Scripts")} className="theme-border flex w-[196px] shrink-0 flex-col border-r">
      {(scripts.length >= SEARCH_FROM || query) && (
        <div className="p-2 pb-0">
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("Search")}
            aria-label={t("Search scripts")}
            className={`${fieldClass} w-full`}
          />
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto p-2">
        {visible.map((script) => (
          <button
            key={script.id}
            type="button"
            aria-current={script.id === selectedId}
            onClick={() => onSelect(script.id)}
            onContextMenu={(event) => {
              event.preventDefault();
              onSelect(script.id);
              setMenu({ scriptId: script.id, x: event.clientX, y: event.clientY });
            }}
            className={`block w-full rounded-lg border px-2.5 py-2 text-left transition-colors ${
              script.id === selectedId
                ? "border-[var(--accent-color)] bg-[var(--row-hover)]"
                : "border-transparent hover:bg-[var(--row-hover)]"
            }`}
          >
            <span className="block truncate text-[12.5px] font-medium text-[var(--panel-fg)]">{script.name}</span>
            <span className="block truncate text-[11.5px]">
              <StatusText runtime={runtimeOf(script.id)} />
              {isUnsaved(script) && <span className="theme-muted">, {t("unsaved")}</span>}
            </span>
          </button>
        ))}
        {visible.length === 0 && (
          <p className="theme-muted px-2.5 py-2 text-[12px]">
            {!loaded ? t("Loading scripts...") : needle ? t("No script matches your search") : t("No scripts yet")}
          </p>
        )}
      </div>
      <div className="p-2 pt-0">
        <DropdownMenu
          side="top"
          align="start"
          className="w-[179px] py-1.5"
          triggerClassName={`${buttonClass} w-full`}
          trigger={t("New script")}
        >
          <MenuEntry onSelect={() => onCreate("blank")} className="px-3 py-1.5 text-[12px] text-[var(--panel-fg)]">
            {t("Empty script")}
          </MenuEntry>
          <MenuDivider />
          {TEMPLATES.map((template) => (
            <MenuEntry
              key={template.id}
              onSelect={() => onCreate(template.id)}
              className="px-3 py-1.5 text-[12px] text-[var(--panel-fg)]"
            >
              {t(template.label)}
            </MenuEntry>
          ))}
        </DropdownMenu>
      </div>
      <ContextMenuPopup position={menuScript ? menu : null} onClose={() => setMenu(null)} className="min-w-[180px] py-1.5">
        <MenuItems items={menuScript ? menuFor(menuScript) : []} />
      </ContextMenuPopup>
    </nav>
  );
}
