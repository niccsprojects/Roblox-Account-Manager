import { cloneElement, isValidElement, type ReactElement, type ReactNode } from "react";
import {
  Tooltip as SdkTooltip,
  TooltipContent,
  TooltipTrigger,
} from "@ui-sdk/react/tooltip";

type TriggerProps = { children?: ReactNode; disabled?: boolean; "aria-label"?: string };

function hasText(node: ReactNode): boolean {
  if (typeof node === "string" || typeof node === "number") return true;
  if (Array.isArray(node)) return node.some(hasText);
  return isValidElement<TriggerProps>(node) && hasText(node.props.children);
}

function asTrigger(children: ReactNode, content: ReactNode): ReactElement | null {
  if (!isValidElement<TriggerProps>(children) || typeof children.type !== "string") return null;
  const { props, type } = children;
  if (props.disabled !== undefined) return null;
  const unnamed = type === "button" && !props["aria-label"] && !hasText(props.children);
  return unnamed && typeof content === "string"
    ? cloneElement(children, { "aria-label": content })
    : children;
}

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
  const trigger = asTrigger(children, content);
  return (
    <SdkTooltip delay={delayMs}>
      {trigger ? (
        <TooltipTrigger render={trigger} />
      ) : (
        <TooltipTrigger render={<span className="inline-flex" />}>{children}</TooltipTrigger>
      )}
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
