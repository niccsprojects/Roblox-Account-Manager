import type { ReactNode } from "react";
import {
  Tooltip as SdkTooltip,
  TooltipContent,
  TooltipTrigger,
} from "@ui-sdk/react/tooltip";

export function Tooltip({
  content,
  children,
  side = "top",
  maxWidth = 280,
  delayMs = 600,
}: {
  content: ReactNode;
  children: ReactNode;
  side?: "top" | "bottom";
  maxWidth?: number;
  delayMs?: number;
}) {
  return (
    <SdkTooltip delay={delayMs}>
      <TooltipTrigger render={<span className="inline-flex" />}>{children}</TooltipTrigger>
      <TooltipContent
        side={side}
        sideOffset={8}
        collisionPadding={12}
        className="pointer-events-none theme-panel border theme-border rounded-lg px-2.5 py-2 shadow-2xl text-[11px] text-[var(--panel-fg)] w-max origin-(--transform-origin)"
        style={{ maxWidth }}
      >
        {content}
      </TooltipContent>
    </SdkTooltip>
  );
}
