import { SCRIPT_SECURITY_LIMITS } from "./security";
import type { ScriptUiElement } from "./types";
import { asRecord, clampFiniteNumber, normalizeLimitedString, normalizeUiId } from "./values";

export function normalizeUiElements(input: unknown): ScriptUiElement[] {
  if (!Array.isArray(input)) {
    return [];
  }

  const elements: ScriptUiElement[] = [];
  const seenIds = new Set<string>();
  const maxElements = SCRIPT_SECURITY_LIMITS.maxUiElements;

  for (const entry of input) {
    if (elements.length >= maxElements) {
      break;
    }

    const row = asRecord(entry);
    const id = normalizeUiId(row.id);
    const type = String(row.type || "").trim().toLowerCase();
    if (!id || !type || seenIds.has(id)) {
      continue;
    }
    seenIds.add(id);

    const normalized: ScriptUiElement = {
      id,
      type:
        type === "button" ||
        type === "text" ||
        type === "number" ||
        type === "toggle" ||
        type === "select" ||
        type === "textarea" ||
        type === "badge" ||
        type === "divider"
          ? type
          : "text",
      label: normalizeLimitedString(row.label, SCRIPT_SECURITY_LIMITS.maxUiTextChars),
      text: normalizeLimitedString(row.text, SCRIPT_SECURITY_LIMITS.maxUiTextChars),
      value:
        typeof row.value === "string"
          ? normalizeLimitedString(row.value, SCRIPT_SECURITY_LIMITS.maxUiTextChars)
          : typeof row.value === "number" && Number.isFinite(row.value)
            ? row.value
            : typeof row.value === "boolean"
              ? row.value
              : undefined,
      placeholder: normalizeLimitedString(row.placeholder, SCRIPT_SECURITY_LIMITS.maxUiTextChars),
      min: clampFiniteNumber(row.min, -1_000_000_000, 1_000_000_000),
      max: clampFiniteNumber(row.max, -1_000_000_000, 1_000_000_000),
      step: clampFiniteNumber(row.step, 0.000001, 1_000_000),
      rows: clampFiniteNumber(row.rows, 1, 24),
      width: clampFiniteNumber(row.width, 80, 1400),
      disabled: Boolean(row.disabled),
      tone:
        row.tone === "success" ||
        row.tone === "warn" ||
        row.tone === "error" ||
        row.tone === "accent"
          ? row.tone
          : "default",
      options: Array.isArray(row.options)
        ? row.options
            .slice(0, SCRIPT_SECURITY_LIMITS.maxUiOptionsPerElement)
            .map((option) => {
              const valueRow = asRecord(option);
              const label = normalizeLimitedString(
                valueRow.label ?? valueRow.value,
                SCRIPT_SECURITY_LIMITS.maxUiTextChars
              );
              const value = normalizeLimitedString(
                valueRow.value ?? valueRow.label,
                SCRIPT_SECURITY_LIMITS.maxUiTextChars
              );
              if (!label || !value) {
                return null;
              }
              return { label, value };
            })
            .filter((option): option is { label: string; value: string } => option !== null)
        : undefined,
    };

    elements.push(normalized);
  }

  return elements;
}

export function applyUiPatch(elements: ScriptUiElement[], id: string, patch: unknown): ScriptUiElement[] {
  const delta = asRecord(patch);
  return elements.map((item) => {
    if (item.id !== id) {
      return item;
    }
    const next = { ...item };
    const label = normalizeLimitedString(delta.label, SCRIPT_SECURITY_LIMITS.maxUiTextChars);
    const text = normalizeLimitedString(delta.text, SCRIPT_SECURITY_LIMITS.maxUiTextChars);
    const placeholder = normalizeLimitedString(
      delta.placeholder,
      SCRIPT_SECURITY_LIMITS.maxUiTextChars
    );

    if (label !== undefined) next.label = label;
    if (text !== undefined) next.text = text;
    if (
      typeof delta.value === "string" ||
      typeof delta.value === "number" ||
      typeof delta.value === "boolean"
    ) {
      next.value =
        typeof delta.value === "string"
          ? normalizeLimitedString(delta.value, SCRIPT_SECURITY_LIMITS.maxUiTextChars)
          : delta.value;
    }
    if (placeholder !== undefined) next.placeholder = placeholder;

    const min = clampFiniteNumber(delta.min, -1_000_000_000, 1_000_000_000);
    const max = clampFiniteNumber(delta.max, -1_000_000_000, 1_000_000_000);
    const step = clampFiniteNumber(delta.step, 0.000001, 1_000_000);
    const rows = clampFiniteNumber(delta.rows, 1, 24);
    const width = clampFiniteNumber(delta.width, 80, 1400);

    if (min !== undefined) next.min = min;
    if (max !== undefined) next.max = max;
    if (step !== undefined) next.step = step;
    if (rows !== undefined) next.rows = rows;
    if (width !== undefined) next.width = width;

    if (typeof delta.disabled === "boolean") next.disabled = delta.disabled;
    if (
      delta.tone === "default" ||
      delta.tone === "success" ||
      delta.tone === "warn" ||
      delta.tone === "error" ||
      delta.tone === "accent"
    ) {
      next.tone = delta.tone;
    }
    if (Array.isArray(delta.options)) {
      next.options = normalizeUiElements([{ id: "x", type: "select", options: delta.options }])[0]?.options;
    }
    return next;
  });
}
