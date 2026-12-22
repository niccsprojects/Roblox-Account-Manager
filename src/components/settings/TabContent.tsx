import type { UseSettingsReturn } from "../../hooks/useSettings";
import { TAB_ORDER } from "./SettingsDialog";
import { GeneralTab } from "./GeneralTab";
import { DeveloperTab } from "./DeveloperTab";
import { OptimizationTab } from "./OptimizationTab";
import { WebServerTab } from "./WebServerTab";
import { WatcherTab } from "./WatcherTab";
import { HotkeysTab } from "./HotkeysTab";
import { GeneratorTab } from "./GeneratorTab";
import { IsolationTab } from "./IsolationTab";
import { VersionsTab } from "./VersionsTab";
import { MiscellaneousTab } from "./MiscellaneousTab";
import { useTr } from "../../i18n/text";
import { TabPanel } from "../ui/SlidingTabBar";

export function TabContent({
  s,
  loaded,
  onRequestEncryptionSetup,
}: {
  s: UseSettingsReturn;
  loaded: boolean;
  onRequestEncryptionSetup?: () => void;
}) {
  const t = useTr();

  if (!loaded) {
    return (
      <div className="flex items-center justify-center py-20">
        <div className="text-sm text-zinc-600">{t("Loading settings...")}</div>
      </div>
    );
  }

  return (
    <div className="grid" style={{ gridTemplate: "1fr / 1fr" }}>
      {TAB_ORDER.map((tab) => (
        <TabPanel key={tab} value={tab} keepMounted style={{ gridArea: "1 / 1" }}>
          {tab === "general" && <GeneralTab s={s} />}
          {tab === "developer" && <DeveloperTab s={s} />}
          {tab === "webserver" && <WebServerTab s={s} />}
          {tab === "watcher" && <WatcherTab s={s} />}
          {tab === "hotkeys" && <HotkeysTab s={s} />}
          {tab === "generator" && <GeneratorTab s={s} />}
          {tab === "isolation" && <IsolationTab s={s} />}
          {tab === "versions" && <VersionsTab s={s} />}
          {tab === "optimization" && <OptimizationTab s={s} />}
          {tab === "miscellaneous" && (
            <MiscellaneousTab s={s} onRequestEncryptionSetup={onRequestEncryptionSetup} />
          )}
        </TabPanel>
      ))}
    </div>
  );
}
