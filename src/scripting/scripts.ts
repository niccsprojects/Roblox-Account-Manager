import { SCRIPT_SECURITY_LIMITS, utf8ByteLength } from "./security";
import { DEFAULT_SCRIPT_SOURCE, DISCORD_BRIDGE_TEMPLATE, HUB_LINK_TEMPLATE } from "./templates";
import type { ManagedScript, ScriptPermissions } from "./types";

export type ScriptTemplate = "blank" | "monitor" | "discord" | "hub";

export function buildId(prefix: string): string {
  const rand = Math.random().toString(36).slice(2, 10);
  return `${prefix}-${Date.now()}-${rand}`;
}

export function defaultPermissions(): ScriptPermissions {
  return {
    allowInvoke: false,
    allowHttp: false,
    allowWebSocket: false,
    allowWindow: false,
    allowModal: false,
    allowSettings: false,
    allowUi: false,
  };
}

export function allPermissions(): ScriptPermissions {
  return {
    allowInvoke: true,
    allowHttp: true,
    allowWebSocket: true,
    allowWindow: true,
    allowModal: true,
    allowSettings: true,
    allowUi: true,
  };
}

export function trimToLength(value: string, maxChars: number): string {
  const trimmed = value.trim();
  if (trimmed.length <= maxChars) {
    return trimmed;
  }
  return trimmed.slice(0, maxChars);
}

export function coerceScriptSource(source: unknown): string {
  return typeof source === "string" ? source : String(source || "");
}

export function ensureScriptSourceSize(source: string): void {
  const bytes = utf8ByteLength(source);
  if (bytes > SCRIPT_SECURITY_LIMITS.maxScriptSourceBytes) {
    throw new Error(
      `Script source exceeds ${SCRIPT_SECURITY_LIMITS.maxScriptSourceBytes} bytes and was blocked`
    );
  }
}

export function normalizeScript(input: ManagedScript): ManagedScript {
  const id = trimToLength(String(input.id || ""), SCRIPT_SECURITY_LIMITS.maxScriptIdChars);
  const normalizedName = trimToLength(
    String(input.name || "Unnamed Script"),
    SCRIPT_SECURITY_LIMITS.maxScriptNameChars
  );
  const source = coerceScriptSource(input.source);
  return {
    id,
    name: normalizedName || "Unnamed Script",
    description: trimToLength(
      String(input.description || ""),
      SCRIPT_SECURITY_LIMITS.maxScriptDescriptionChars
    ),
    language: String(input.language || "javascript"),
    source,
    enabled: Boolean(input.enabled),
    trusted: Boolean(input.trusted),
    autoStart: Boolean(input.autoStart),
    permissions: {
      ...defaultPermissions(),
      ...(input.permissions || {}),
    },
    createdAtMs: Number(input.createdAtMs || Date.now()),
    updatedAtMs: Number(input.updatedAtMs || Date.now()),
  };
}

export function createScript(
  name: string,
  description: string,
  source: string,
  overrides?: Partial<Pick<ManagedScript, "trusted" | "autoStart" | "permissions">>
): ManagedScript {
  const ts = Date.now();
  const normalizedName = trimToLength(name, SCRIPT_SECURITY_LIMITS.maxScriptNameChars) || "New Script";
  const normalizedDescription = trimToLength(
    description,
    SCRIPT_SECURITY_LIMITS.maxScriptDescriptionChars
  );
  return {
    id: buildId("script"),
    name: normalizedName,
    description: normalizedDescription,
    language: "javascript",
    source,
    enabled: true,
    trusted: overrides?.trusted ?? false,
    autoStart: overrides?.autoStart ?? false,
    permissions: overrides?.permissions ?? defaultPermissions(),
    createdAtMs: ts,
    updatedAtMs: ts,
  };
}

export function createFromTemplate(template: ScriptTemplate, name: string): ManagedScript {
  switch (template) {
    case "hub":
      return createScript(name, "Link this RAM to a remote hub for web and Discord control.", HUB_LINK_TEMPLATE, {
        trusted: true,
        autoStart: true,
        permissions: allPermissions(),
      });
    case "discord":
      return createScript(name, "Send account presence to a local Discord bot bridge.", DISCORD_BRIDGE_TEMPLATE);
    case "monitor":
      return createScript(name, "Watch app state, react to UI actions, and call commands.", DEFAULT_SCRIPT_SOURCE);
    default:
      return createScript(name, "", 'ram.info("Hello from script");\n');
  }
}

export function duplicateScript(script: ManagedScript, name: string): ManagedScript {
  const now = Date.now();
  return { ...script, id: buildId("script"), name, trusted: false, autoStart: false, createdAtMs: now, updatedAtMs: now };
}

export function freeName(name: string, taken: string[]): string {
  if (!taken.includes(name)) return name;
  let number = 2;
  while (taken.includes(`${name} ${number}`)) number += 1;
  return `${name} ${number}`;
}
