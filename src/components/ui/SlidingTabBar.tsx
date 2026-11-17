import type { ReactNode } from "react";
import { Tabs, TabsIndicator, TabsList, TabsPanel, TabsTab } from "@ui-sdk/react/tabs";
import { useTr } from "../../i18n/text";

export interface TabItem<T extends string> {
  id: T;
  label: string;
  icon?: ReactNode;
}

export function TabsRoot<T extends string>({
  value,
  onValueChange,
  children,
}: {
  value: T;
  onValueChange: (id: T) => void;
  children: ReactNode;
}) {
  return (
    <Tabs
      value={value}
      onValueChange={(next) => {
        if (next) onValueChange(next as T);
      }}
      className="contents"
    >
      {children}
    </Tabs>
  );
}

export function TabStrip<T extends string>({ tabs, className = "" }: { tabs: TabItem<T>[]; className?: string }) {
  const t = useTr();
  return (
    <TabsList className={`relative flex gap-1 px-5 pb-0 shrink-0 ${className}`}>
      <TabsIndicator className="absolute rounded-lg bg-zinc-800 shadow-sm" />
      {tabs.map((tab) => (
        <TabsTab
          key={tab.id}
          value={tab.id}
          className={({ selected }) =>
            `group relative z-[1] flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-[12px] font-medium transition-colors duration-200 ${
              selected ? "text-zinc-100" : "text-zinc-500 hover:text-zinc-300"
            }`
          }
        >
          {tab.icon && (
            <span className="transition-colors duration-200 group-data-selected:text-[rgb(56,189,248)]">{tab.icon}</span>
          )}
          {t(tab.label)}
        </TabsTab>
      ))}
    </TabsList>
  );
}

export function SlidingTabBar<T extends string>({
  tabs,
  activeTab,
  onTabChange,
}: {
  tabs: TabItem<T>[];
  activeTab: T;
  onTabChange: (id: T) => void;
}) {
  return (
    <TabsRoot value={activeTab} onValueChange={onTabChange}>
      <TabStrip tabs={tabs} />
    </TabsRoot>
  );
}

export { TabsPanel as TabPanel };
