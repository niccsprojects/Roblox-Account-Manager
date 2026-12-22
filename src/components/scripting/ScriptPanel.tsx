import { useState } from "react";
import { useTr } from "../../i18n/text";
import type { ScriptHost } from "../../scripting/useScriptHost";
import type { ManagedScript } from "../../scripting/types";
import { TabPanel, TabsRoot } from "../ui/SlidingTabBar";
import { TabsList, TabsTab } from "@ui-sdk/react/tabs";
import { Toggle } from "../ui/Toggle";
import { ScriptControls } from "./ScriptControls";
import { ScriptOutput } from "./ScriptOutput";
import { ScriptReference } from "./ScriptReference";

type PanelTab = "output" | "controls" | "reference";

export function ScriptPanel({
  host,
  script,
  beside,
  onAutoStartChange,
}: {
  host: ScriptHost;
  script: ManagedScript;
  beside: boolean;
  onAutoStartChange: (autoStart: boolean) => void;
}) {
  const t = useTr();
  const [tab, setTab] = useState<PanelTab>("output");
  const runtime = host.runtimeOf(script.id);
  const elements = runtime.uiElements;
  const active = beside && tab === "controls" ? "output" : tab;

  const controls = (
    <div className={beside ? "" : "max-w-[420px]"}>
      <Toggle
        checked={script.enabled && script.autoStart}
        onChange={onAutoStartChange}
        label="Start together with RAM"
      />
      {elements.length > 0 ? (
        <div className="px-1 pt-1.5">
          <ScriptControls
            elements={elements}
            onEvent={(payload) => host.sendUiEvent(script.id, payload)}
            onStateChange={(next) => host.updateUi(script.id, () => next)}
          />
        </div>
      ) : (
        !beside && (
          <p className="theme-muted px-1 pt-1.5 text-[12px]">
            {t("Controls that the script creates with ram.ui.set appear here while it runs.")}
          </p>
        )
      )}
    </div>
  );

  const tabs: [PanelTab, string][] = beside
    ? [["output", "Output"], ["reference", "Reference"]]
    : [["output", "Output"], ["controls", "Controls"], ["reference", "Reference"]];

  return (
    <section
      aria-label={t("Panel")}
      className={`theme-border flex min-h-0 flex-col ${beside ? "w-[min(36%,380px)] shrink-0 border-l" : "h-[34%] min-h-[170px] shrink-0 border-t"}`}
    >
      {beside && (
        <div className="theme-border max-h-[55%] shrink-0 overflow-y-auto border-b px-2 py-1.5">{controls}</div>
      )}
      <TabsRoot value={active} onValueChange={(next: PanelTab) => setTab(next)}>
        <TabsList className="flex shrink-0 gap-1 px-1.5 py-1.5">
          {tabs.map(([id, label]) => (
            <TabsTab
              key={id}
              value={id}
              className={({ selected }) =>
                `rounded-md px-1.5 py-0.5 text-[12px] font-medium transition-colors ${
                  selected ? "text-[var(--panel-fg)]" : "theme-muted hover:!text-[var(--panel-fg)]"
                }`
              }
            >
              {t(label)}
              {id === "controls" && elements.length > 0 && ` (${elements.length})`}
            </TabsTab>
          ))}
        </TabsList>
        <TabPanel value="output" className="flex min-h-0 flex-1 flex-col outline-none">
          <ScriptOutput key={script.id} logs={host.logsOf(script.id)} onClear={() => host.clearLogs(script.id)} />
        </TabPanel>
        {!beside && (
          <TabPanel value="controls" className="min-h-0 flex-1 overflow-y-auto px-2 pb-2 outline-none">
            {controls}
          </TabPanel>
        )}
        <TabPanel value="reference" className="flex min-h-0 flex-1 flex-col outline-none">
          <ScriptReference />
        </TabPanel>
      </TabsRoot>
    </section>
  );
}
