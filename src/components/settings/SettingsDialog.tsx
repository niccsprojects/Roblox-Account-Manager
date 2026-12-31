import { useState, useEffect, useRef, useCallback, type ReactNode } from "react";
import { useSettings } from "../../hooks/useSettings";
import { TabContent } from "./TabContent";
import { useTr } from "../../i18n/text";
import { ENABLE_WEBSERVER } from "../../featureFlags";
import { IS_MAC } from "../../utils/platform";
import { Settings as SettingsIcon, Code, Gauge, Server, Eye, UserPlus, ShieldCheck, Package, MoreHorizontal, Keyboard, X } from "lucide-react";
import { Modal, ModalTitle } from "../ui/Modal";
import { TabsRoot, TabStrip } from "../ui/SlidingTabBar";

interface SettingsDialogProps {
  open: boolean;
  onClose: () => void;
  onSettingsChanged?: () => void;
  onRequestEncryptionSetup?: () => void;
}

export type TabId =
  | "general"
  | "developer"
  | "webserver"
  | "watcher"
  | "hotkeys"
  | "generator"
  | "isolation"
  | "versions"
  | "optimization"
  | "miscellaneous";

export const TAB_ORDER: TabId[] = ENABLE_WEBSERVER
  ? ["general", "developer", "webserver", "watcher", "hotkeys", "generator", "isolation", "versions", "optimization", "miscellaneous"]
  : ["general", "developer", "watcher", "hotkeys", "generator", "isolation", "versions", "optimization", "miscellaneous"];

export interface TabDef {
  id: TabId;
  label: string;
  icon: ReactNode;
  hidden?: boolean;
}

export function SettingsDialog({
  open,
  onClose,
  onSettingsChanged,
  onRequestEncryptionSetup,
}: SettingsDialogProps) {
  const t = useTr();
  const closeAndNotify = useCallback(() => {
    onClose();
    onSettingsChanged?.();
  }, [onClose, onSettingsChanged]);
  const [activeTab, setActiveTab] = useState<TabId>("general");
  const s = useSettings();
  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      s.load();
    }
  }, [open]);

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTo({ top: 0, behavior: "smooth" });
    }
  }, [activeTab]);

  const devMode = s.getBool("Developer", "DevMode");
  const wsEnabled = s.getBool("Developer", "EnableWebServer");

  const tabs: TabDef[] = [
    {
      id: "general",
      label: "General",
      icon: <SettingsIcon size={15} strokeWidth={1.5} />,
    },
    {
      id: "developer",
      label: "Developer",
      icon: <Code size={15} strokeWidth={1.5} />,
    },
    {
      id: "webserver",
      label: "WebServer",
      icon: <Server size={15} strokeWidth={1.5} />,
      hidden: !ENABLE_WEBSERVER || (!devMode && !wsEnabled),
    },
    {
      id: "watcher",
      label: "Watcher",
      icon: <Eye size={15} strokeWidth={1.5} />,
    },
    {
      id: "hotkeys",
      label: "Hotkeys",
      icon: <Keyboard size={15} strokeWidth={1.5} />,
    },
    {
      id: "generator",
      label: "Generator",
      icon: <UserPlus size={15} strokeWidth={1.5} />,
    },
    {
      id: "isolation",
      label: "Isolation",
      icon: <ShieldCheck size={15} strokeWidth={1.5} />,
    },
    {
      id: "versions",
      label: "Versions",
      icon: <Package size={15} strokeWidth={1.5} />,
      hidden: IS_MAC,
    },
    {
      id: "optimization",
      label: "Optimization",
      icon: <Gauge size={15} strokeWidth={1.5} />,
    },
    {
      id: "miscellaneous",
      label: "Misc",
      icon: <MoreHorizontal size={15} strokeWidth={1.5} />,
    },
  ];

  const visibleTabs = tabs.filter((t) => !t.hidden);

  useEffect(() => {
    if (!open || visibleTabs.length === 0) return;
    if (!visibleTabs.some((tab) => tab.id === activeTab)) {
      setActiveTab(visibleTabs[0].id);
    }
  }, [open, activeTab, visibleTabs]);


  return (
    <Modal
      open={open}
      onClose={closeAndNotify}
      className="theme-modal-scope theme-panel theme-border bg-zinc-900 border border-zinc-800/80 rounded-2xl shadow-2xl w-[520px] h-[85vh] max-h-[760px] flex flex-col overflow-hidden"
    >
      <div className="flex items-center justify-between px-5 pt-4 pb-3 shrink-0">
        <ModalTitle className="text-[15px] font-semibold text-zinc-100 tracking-tight">{t("Settings")}</ModalTitle>
        <div className="flex items-center gap-2">
          {s.saving && (
            <span className="text-[10px] text-zinc-600 animate-pulse">{t("saving...")}</span>
          )}
          <button
            aria-label={t("Close")}
            onClick={closeAndNotify}
            className="p-1 rounded-md text-zinc-600 hover:text-zinc-400 hover:bg-zinc-800 transition-colors"
          >
            <X size={16} strokeWidth={2} />
          </button>
        </div>
      </div>

      <TabsRoot value={activeTab} onValueChange={setActiveTab}>
        <TabStrip tabs={visibleTabs} className="flex-wrap" />

        <div className="h-px bg-zinc-800/60 mx-5 mt-2.5" />

        <div ref={scrollRef} className="flex-1 overflow-y-auto px-5 py-3 min-h-0">
          <TabContent
            s={s}
            loaded={s.loaded}
            onRequestEncryptionSetup={onRequestEncryptionSetup}
          />
        </div>
      </TabsRoot>

      <div className="h-px bg-zinc-800/60 mx-5" />
      <div className="flex items-center justify-between px-5 py-3 shrink-0">
        <span className="text-[10px] text-zinc-600">
          {t("Changes are saved automatically")}
        </span>
        <button
          onClick={closeAndNotify}
          className="px-4 py-1.5 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700/60 rounded-lg text-[12px] text-zinc-300 font-medium transition-colors"
        >
          {t("Done")}
        </button>
      </div>
    </Modal>
  );
}
