import type { ScriptUiElement } from "../../scripting/types";
import { Select } from "../ui/Select";
import { Toggle } from "../ui/Toggle";
import { buttonClass } from "./styles";

export function ScriptControls({
  elements,
  onEvent,
  onStateChange,
}: {
  elements: ScriptUiElement[];
  onEvent: (payload: Record<string, unknown>) => void;
  onStateChange: (next: ScriptUiElement[]) => void;
}) {
  function updateElementValue(id: string, value: string | number | boolean) {
    const next = elements.map((element) =>
      element.id === id
        ? {
            ...element,
            value,
          }
        : element
    );
    onStateChange(next);
  }

  return (
    <div className="space-y-2.5">
      {elements.map((element) => {
        const widthStyle = element.width ? { width: element.width } : undefined;
        const toneClass =
          element.tone === "success"
            ? "text-emerald-300"
            : element.tone === "warn"
              ? "text-amber-300"
              : element.tone === "error"
                ? "text-red-300"
                : element.tone === "accent"
                  ? "text-[var(--accent-color)]"
                  : "text-[var(--panel-fg)]";

        if (element.type === "divider") {
          return <div key={element.id} className="h-px bg-[var(--border-color)]" />;
        }

        if (element.type === "badge") {
          return (
            <div
              key={element.id}
              className={`text-[12px] ${toneClass}`}
            >
              {element.text || element.label || element.id}
            </div>
          );
        }

        if (element.type === "button") {
          return (
            <button
              key={element.id}
              disabled={element.disabled}
              style={widthStyle}
              onClick={() => {
                onEvent({
                  id: element.id,
                  action: "click",
                });
              }}
              className={buttonClass}
            >
              {element.text || element.label || element.id}
            </button>
          );
        }

        if (element.type === "text") {
          return (
            <label key={element.id} className="block text-[12px] text-[var(--panel-fg)]">
              {element.label || element.id}
              <input
                value={typeof element.value === "string" ? element.value : ""}
                disabled={element.disabled}
                onChange={(event) => {
                  const value = event.target.value;
                  updateElementValue(element.id, value);
                  onEvent({
                    id: element.id,
                    action: "change",
                    value,
                  });
                }}
                style={widthStyle}
                placeholder={element.placeholder}
                className="mt-1 w-full theme-input rounded-md px-2 py-1 text-[12px]"
              />
            </label>
          );
        }

        if (element.type === "textarea") {
          return (
            <label key={element.id} className="block text-[12px] text-[var(--panel-fg)]">
              {element.label || element.id}
              <textarea
                value={typeof element.value === "string" ? element.value : ""}
                disabled={element.disabled}
                rows={element.rows || 3}
                onChange={(event) => {
                  const value = event.target.value;
                  updateElementValue(element.id, value);
                  onEvent({
                    id: element.id,
                    action: "change",
                    value,
                  });
                }}
                style={widthStyle}
                placeholder={element.placeholder}
                className="mt-1 w-full theme-input rounded-md px-2 py-1 text-[12px] resize-y"
              />
            </label>
          );
        }

        if (element.type === "number") {
          const current =
            typeof element.value === "number"
              ? element.value
              : Number.parseFloat(String(element.value || "0"));
          return (
            <label key={element.id} className="block text-[12px] text-[var(--panel-fg)]">
              {element.label || element.id}
              <input
                type="number"
                value={Number.isFinite(current) ? current : 0}
                disabled={element.disabled}
                min={element.min}
                max={element.max}
                step={element.step || 1}
                onChange={(event) => {
                  const value = Number.parseFloat(event.target.value || "0");
                  updateElementValue(element.id, Number.isFinite(value) ? value : 0);
                  onEvent({
                    id: element.id,
                    action: "change",
                    value: Number.isFinite(value) ? value : 0,
                  });
                }}
                style={widthStyle}
                className="mt-1 w-full theme-input rounded-md px-2 py-1 text-[12px]"
              />
            </label>
          );
        }

        if (element.type === "toggle") {
          const checked = Boolean(element.value);
          return (
            <Toggle
              key={element.id}
              checked={checked}
              disabled={element.disabled}
              onChange={(value) => {
                updateElementValue(element.id, value);
                onEvent({
                  id: element.id,
                  action: "change",
                  value,
                });
              }}
              label={element.label || element.text || element.id}
            />
          );
        }

        if (element.type === "select") {
          const value = String(element.value || "");
          return (
            <div key={element.id} className="block text-[12px] text-[var(--panel-fg)]">
              {element.label || element.id}
              <span className="mt-1 block" style={widthStyle}>
                <Select
                  value={value}
                  disabled={element.disabled}
                  options={element.options || []}
                  onChange={(next) => {
                    updateElementValue(element.id, next);
                    onEvent({
                      id: element.id,
                      action: "change",
                      value: next,
                    });
                  }}
                />
              </span>
            </div>
          );
        }

        return null;
      })}
    </div>
  );
}
