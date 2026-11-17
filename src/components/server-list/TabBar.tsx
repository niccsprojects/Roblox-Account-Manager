import type { TabId } from "./types";
import { SlidingTabBar, type TabItem } from "../ui/SlidingTabBar";
import { Server, Gamepad2, Star, Clock } from "lucide-react";

export interface TabBarProps {
  activeTab: TabId;
  onTabChange: (id: TabId) => void;
}

export function TabBar({
  activeTab,
  onTabChange,
}: TabBarProps) {
  const tabs: TabItem<TabId>[] = [
    {
      id: "servers",
      label: "Servers",
      icon: <Server size={14} strokeWidth={1.5} />,
    },
    {
      id: "games",
      label: "Games",
      icon: <Gamepad2 size={14} strokeWidth={1.5} />,
    },
    {
      id: "favorites",
      label: "Favorites",
      icon: <Star size={14} strokeWidth={1.5} />,
    },
    {
      id: "recent",
      label: "Recent",
      icon: <Clock size={14} strokeWidth={1.5} />,
    },
  ];

  return <SlidingTabBar tabs={tabs} activeTab={activeTab} onTabChange={onTabChange} />;
}
