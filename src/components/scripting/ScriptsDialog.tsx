import { Suspense, lazy, useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { useConfirm } from "../../hooks/usePrompt";
import { useTr } from "../../i18n/text";
import { saveScriptFile } from "../../scripting/files";
import { createFromTemplate, createScript, duplicateScript, freeName, type ScriptTemplate } from "../../scripting/scripts";
import { sanitizeScriptSourceForSave } from "../../scripting/security";
import type { ManagedScript } from "../../scripting/types";
import { useScriptHost } from "../../scripting/useScriptHost";
import { useStore } from "../../store";
import { DropdownMenu, MenuItems, type MenuItem } from "../ui/Menu";
import { Modal, ModalTitle } from "../ui/Modal";
import { AnchoredPopover } from "../ui/Popover";
import { ScriptAccess } from "./ScriptAccess";
import { ScriptList } from "./ScriptList";
import { ScriptPanel } from "./ScriptPanel";
import { buttonClass, primaryButtonClass, quietButtonClass } from "./styles";

const CodeEditor = lazy(() => import("./CodeEditor"));

const PANEL_KEY = "script-panel-position";
const DRAFTS_KEY = "script-drafts";
const WIDE_ENOUGH = "(min-width: 960px)";

const TEMPLATE_NAMES: Record<ScriptTemplate, string> = {
  blank: "New script",
  monitor: "Window monitor",
  discord: "Discord bridge",
  hub: "Hub link",
};

type Draft = Pick<ManagedScript, "name" | "source">;

function storedDrafts(): Record<string, Draft> {
  try {
    return JSON.parse(localStorage.getItem(DRAFTS_KEY) ?? "{}");
  } catch {
    return {};
  }
}

function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => setMatches(media.matches);
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  return matches;
}

export function ScriptsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useTr();
  const store = useStore();
  const confirm = useConfirm();
  const host = useScriptHost();
  const wide = useMediaQuery(WIDE_ENOUGH);

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [drafts, setDrafts] = useState(storedDrafts);
  const [panelBeside, setPanelBeside] = useState(() => localStorage.getItem(PANEL_KEY) !== "below");
  const [accessOpen, setAccessOpen] = useState(false);
  const accessRef = useRef<HTMLButtonElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);

  const script = host.scripts.find((item) => item.id === selectedId) ?? host.scripts[0] ?? null;
  const draft = script && (drafts[script.id] ?? script);
  const runtime = script && host.runtimeOf(script.id);
  const running = runtime?.status === "running";
  const beside = wide && panelBeside;

  useEffect(() => setSelectedId(script?.id ?? null), [script?.id]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      try {
        localStorage.setItem(DRAFTS_KEY, JSON.stringify(drafts));
      } catch {
      }
    }, 300);
    return () => window.clearTimeout(timer);
  }, [drafts]);

  function isUnsaved(item: ManagedScript): boolean {
    const changed = drafts[item.id];
    return Boolean(changed) && (changed.name !== item.name || changed.source !== item.source);
  }

  function changeDraft(change: Partial<Draft>) {
    if (!script) return;
    const { id, name, source } = script;
    setDrafts((previous) => ({ ...previous, [id]: { ...(previous[id] ?? { name, source }), ...change } }));
  }

  function forgetDraft(scriptId: string) {
    setDrafts(({ [scriptId]: _draft, ...rest }) => rest);
  }

  async function saveDraft(item: ManagedScript): Promise<ManagedScript | null> {
    if (!isUnsaved(item)) return item;
    const submitted = drafts[item.id];
    const saved = await host.update(item.id, () => submitted);
    if (saved) {
      setDrafts((previous) => {
        if (previous[item.id] !== submitted) return previous;
        const { [item.id]: _draft, ...rest } = previous;
        return rest;
      });
    }
    return saved;
  }

  async function saveAndRun(item: ManagedScript) {
    const saved = await saveDraft(item);
    if (saved && (saved.enabled || (await host.update(saved.id, () => ({ enabled: true, autoStart: false }))))) {
      host.run(saved.id);
    }
  }

  async function add(created: ManagedScript) {
    const saved = await host.save(created);
    if (saved) setSelectedId(saved.id);
  }

  function nameFor(name: string): string {
    return freeName(name, host.scripts.map((item) => item.name));
  }

  async function importFile(file: File) {
    try {
      const source = sanitizeScriptSourceForSave(await file.text());
      await add(createScript(nameFor(file.name.replace(/\.[^.]+$/, "") || t("New script")), "", source));
    } catch (error) {
      store.setError(String(error));
    }
  }

  async function deleteScript(item: ManagedScript) {
    if (!(await confirm(t('Delete the script "{{name}}"?', { name: item.name }), true))) return;
    if (await host.remove(item.id)) forgetDraft(item.id);
  }

  function menuFor(item: ManagedScript): MenuItem[] {
    const isRunning = host.runtimeOf(item.id).status === "running";
    return [
      isRunning
        ? { label: "Stop", action: () => host.stop(item.id) }
        : { label: "Run", action: () => void saveAndRun(item) },
      { separator: true, label: "" },
      {
        label: "Duplicate",
        action: () => void add(duplicateScript({ ...item, ...drafts[item.id] }, nameFor(item.name))),
      },
      {
        label: "Export",
        action: () => {
          const { name, source } = drafts[item.id] ?? item;
          void saveScriptFile(name, source).then((done) => done && store.addToast(t("Script exported")));
        },
      },
      { label: "Delete", className: "text-red-400", action: () => void deleteScript(item) },
    ];
  }

  return (
    <Modal
      open={open}
      onClose={onClose}
      className="theme-modal-scope theme-panel theme-border flex h-[820px] max-h-[calc(100vh-20px)] w-[1280px] max-w-[calc(100vw-20px)] flex-col overflow-hidden rounded-2xl border shadow-2xl"
    >
      <header className="theme-border flex shrink-0 items-center gap-2 border-b py-2.5 pr-3 pl-4 max-[1540px]:pr-[136px]">
        <ModalTitle className="mr-auto text-[14px] font-semibold text-[var(--panel-fg)]">{t("Scripts")}</ModalTitle>
        <button type="button" onClick={() => fileRef.current?.click()} className={buttonClass}>
          {t("Import")}
        </button>
        <input
          ref={fileRef}
          type="file"
          accept=".js,.txt,.ram-script"
          className="hidden"
          onChange={(event) => {
            const file = event.target.files?.[0];
            event.target.value = "";
            if (file) void importFile(file);
          }}
        />
        <button type="button" aria-label={t("Close")} onClick={onClose} className="theme-muted rounded-md p-1 hover:!text-[var(--panel-fg)]">
          <X size={16} strokeWidth={2} />
        </button>
      </header>

      <div className="flex min-h-0 flex-1">
        <ScriptList
          scripts={host.scripts}
          loaded={host.loaded}
          selectedId={script?.id ?? null}
          runtimeOf={host.runtimeOf}
          isUnsaved={isUnsaved}
          menuFor={menuFor}
          onSelect={setSelectedId}
          onCreate={(template) => void add(createFromTemplate(template, nameFor(t(TEMPLATE_NAMES[template]))))}
        />

        {!script || !draft ? (
          <p className="theme-muted m-auto px-6 text-center text-[13px]">
            {host.loaded ? t("Create a script or import one to get started") : t("Loading scripts...")}
          </p>
        ) : (
          <div className="flex min-w-0 flex-1 flex-col">
            <div className="theme-border flex shrink-0 items-center gap-1.5 border-b px-3 py-2">
              <input
                value={draft.name}
                aria-label={t("Script name")}
                onChange={(event) => changeDraft({ name: event.target.value })}
                className="min-w-0 flex-1 rounded-md border border-transparent bg-transparent px-1 py-0.5 text-[13.5px] font-semibold text-[var(--panel-fg)] outline-none hover:border-[var(--border-color)] focus:border-[var(--accent-color)]"
              />
              <button
                ref={accessRef}
                type="button"
                aria-expanded={accessOpen}
                onClick={() => setAccessOpen((shown) => !shown)}
                className={quietButtonClass}
              >
                {t("Access")}
              </button>
              {wide && (
                <button
                  type="button"
                  onClick={() => {
                    localStorage.setItem(PANEL_KEY, panelBeside ? "below" : "beside");
                    setPanelBeside(!panelBeside);
                  }}
                  className={quietButtonClass}
                >
                  {panelBeside ? t("Panel below") : t("Panel beside")}
                </button>
              )}
              <DropdownMenu triggerClassName={quietButtonClass} trigger={t("More")} className="min-w-[160px] py-1.5">
                <MenuItems items={menuFor(script).slice(2)} />
              </DropdownMenu>
              <button
                type="button"
                disabled={!isUnsaved(script)}
                onClick={() => void saveDraft(script)}
                className={buttonClass}
              >
                {t("Save")}
              </button>
              {running && (
                <button type="button" onClick={() => void saveAndRun(script)} className={buttonClass}>
                  {t("Restart")}
                </button>
              )}
              <button
                type="button"
                onClick={() => (running ? host.stop(script.id) : void saveAndRun(script))}
                className={`${primaryButtonClass} min-w-[58px]`}
              >
                {running ? t("Stop") : t("Run")}
              </button>
            </div>

            <div className={`flex min-h-0 flex-1 ${beside ? "" : "flex-col"}`}>
              <div className="min-h-0 min-w-0 flex-1">
                {open && (
                  <Suspense fallback={null}>
                    <CodeEditor
                      scriptId={script.id}
                      value={draft.source}
                      errorLine={isUnsaved(script) ? null : runtime?.errorLine ?? null}
                      label={t("Code")}
                      hint={t("Press Escape, then Tab to leave the editor")}
                      onChange={(source) => changeDraft({ source })}
                      onSave={() => void saveDraft(script)}
                    />
                  </Suspense>
                )}
              </div>
              <ScriptPanel
                host={host}
                script={script}
                beside={beside}
                onAutoStartChange={(autoStart) =>
                  void host.update(script.id, ({ enabled }) => ({ autoStart, enabled: enabled || autoStart }))
                }
              />
            </div>

            <AnchoredPopover
              open={accessOpen}
              onClose={() => setAccessOpen(false)}
              anchorRef={accessRef}
              className="theme-modal-scope theme-panel theme-border max-h-(--available-height) overflow-y-auto rounded-xl border shadow-2xl outline-none"
            >
              <ScriptAccess script={script} onChange={(change) => void host.update(script.id, change)} />
            </AnchoredPopover>
          </div>
        )}
      </div>
    </Modal>
  );
}
