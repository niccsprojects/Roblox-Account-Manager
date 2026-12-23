import { SCRIPT_SECURITY_LIMITS } from "./security";

export function asRecord(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return {};
  }
  return value as Record<string, unknown>;
}

export function safeMessage(value: unknown): string {
  if (value instanceof Error) {
    return value.stack || value.message || String(value);
  }
  if (typeof value === "string") {
    return value;
  }
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

export function wsStateLabel(state: number): string {
  if (state === WebSocket.CONNECTING) return "CONNECTING";
  if (state === WebSocket.OPEN) return "OPEN";
  if (state === WebSocket.CLOSING) return "CLOSING";
  if (state === WebSocket.CLOSED) return "CLOSED";
  return String(state);
}

export function normalizeLimitedString(value: unknown, maxChars: number): string | undefined {
  if (typeof value !== "string") {
    return undefined;
  }
  const text = value.trim();
  if (!text) {
    return undefined;
  }
  return text.length > maxChars ? text.slice(0, maxChars) : text;
}

export function normalizeUiId(value: unknown): string | null {
  const text = typeof value === "string" ? value.trim() : "";
  if (!/^[A-Za-z0-9._:-]{1,64}$/.test(text)) {
    return null;
  }
  return text;
}

export function clampFiniteNumber(value: unknown, min: number, max: number): number | undefined {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return undefined;
  }
  return Math.min(max, Math.max(min, value));
}

export function truncateTextByBytes(input: string, maxBytes: number): { text: string; truncated: boolean } {
  const bytes = new TextEncoder().encode(input);
  if (bytes.length <= maxBytes) {
    return { text: input, truncated: false };
  }
  const sliced = bytes.slice(0, maxBytes);
  const decoded = new TextDecoder().decode(sliced);
  return { text: decoded, truncated: true };
}

export async function wsMessageToPayload(
  data: unknown
): Promise<{ text: string | null; json: unknown | null; truncated: boolean }> {
  const maxBytes = SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes;

  if (typeof data === "string") {
    const normalized = truncateTextByBytes(data, maxBytes);
    if (normalized.text.trim().length === 0) {
      return { text: normalized.text, json: null, truncated: normalized.truncated };
    }
    if (normalized.truncated) {
      return { text: normalized.text, json: null, truncated: true };
    }
    try {
      return { text: normalized.text, json: JSON.parse(normalized.text), truncated: false };
    } catch {
      return { text: normalized.text, json: null, truncated: false };
    }
  }

  if (data instanceof Blob) {
    const blob = data.size > maxBytes ? data.slice(0, maxBytes) : data;
    const text = await blob.text();
    const truncated = data.size > maxBytes;
    if (text.trim().length === 0) {
      return { text, json: null, truncated };
    }
    if (truncated) {
      return { text, json: null, truncated: true };
    }
    try {
      return { text, json: JSON.parse(text), truncated: false };
    } catch {
      return { text, json: null, truncated: false };
    }
  }

  if (data instanceof ArrayBuffer) {
    const bytes = new Uint8Array(data);
    const limited = bytes.length > maxBytes ? bytes.slice(0, maxBytes) : bytes;
    const text = new TextDecoder().decode(limited);
    const truncated = bytes.length > maxBytes;
    if (text.trim().length === 0) {
      return { text, json: null, truncated };
    }
    if (truncated) {
      return { text, json: null, truncated: true };
    }
    try {
      return { text, json: JSON.parse(text), truncated: false };
    } catch {
      return { text, json: null, truncated: false };
    }
  }

  return {
    text: null,
    json: null,
    truncated: false,
  };
}
