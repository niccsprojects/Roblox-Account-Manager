import { invoke } from "@tauri-apps/api/core";
import { ALLOWED_INVOKE_COMMANDS } from "../commands";
import { SCRIPT_SECURITY_LIMITS, buildScriptSettingsSection, truncateForLog, utf8ByteLength } from "../security";
import { applyUiPatch, normalizeUiElements } from "../uiElements";
import { asRecord, normalizeUiId, safeMessage } from "../values";
import type { HostRequestHandlers } from "./requests";

function normalizeSettingsKey(input: unknown): string {
  const key = typeof input === "string" ? input.trim() : "";
  if (!key) {
    throw new Error("Missing settings key");
  }
  if (!/^[A-Za-z0-9._-]+$/.test(key)) {
    throw new Error("Settings key contains unsupported characters");
  }
  if (key.length > SCRIPT_SECURITY_LIMITS.maxSettingsKeyChars) {
    throw new Error("Settings key is too long");
  }
  return key;
}

export const appRequests: HostRequestHandlers = {
  invoke: async (_host, request) => {
    const { data } = request;
    request.allow("allowInvoke", "invoke", true);
    const command = String(data.command || "").trim();
    if (!command) {
      throw new Error("Missing invoke command");
    }
    if (!ALLOWED_INVOKE_COMMANDS.has(command)) {
      throw new Error(`Invoke command is not allowed: ${command}`);
    }
    const args = asRecord(data.args);
    request.active();
    const result = await invoke(command, args);
    request.active();
    return result;
  },
  "window.snapshot": async (host, request) => {
    request.allow("allowWindow", "window.snapshot", false);
    return host.snapshot();
  },
  "window.accounts": async (host, request) => {
    request.allow("allowWindow", "window.accounts", false);
    return host.snapshot().accounts;
  },
  "window.selected": async (host, request) => {
    request.allow("allowWindow", "window.selected", false);
    return host.snapshot().selectedUserIds;
  },
  "settings.get": async (_host, request) => {
    const { data } = request;
    const script = request.allow("allowSettings", "settings.get", false);
    const key = normalizeSettingsKey(data.key);
    const section = buildScriptSettingsSection(script.id);
    request.active();
    const value = await invoke<string | null>("get_setting", {
      section,
      key,
    });
    request.active();
    return value === null ? data.defaultValue ?? null : value;
  },
  "settings.set": async (_host, request) => {
    const { data } = request;
    const script = request.allow("allowSettings", "settings.set", true);
    const key = normalizeSettingsKey(data.key);
    const value = String(data.value ?? "");
    if (utf8ByteLength(value) > SCRIPT_SECURITY_LIMITS.maxSettingsValueChars) {
      throw new Error(`Settings value exceeds ${SCRIPT_SECURITY_LIMITS.maxSettingsValueChars} bytes`);
    }
    const section = buildScriptSettingsSection(script.id);
    request.active();
    await invoke("update_setting", {
      section,
      key,
      value,
    });
    request.active();
    return true;
  },
  "settings.all": async (_host, request) => {
    const script = request.allow("allowSettings", "settings.all", false);
    const section = buildScriptSettingsSection(script.id);
    request.active();
    const all = await invoke<Record<string, Record<string, string>>>("get_all_settings");
    request.active();
    return all[section] || {};
  },
  "modal.alert": async (host, request) => {
    const { data, payload } = request;
    const script = request.allow("allowModal", "modal.alert", false);
    const title = truncateForLog(typeof data.title === "string" ? data.title : script.name, 240);
    const message = truncateForLog(
      typeof data.message === "string" ? data.message : safeMessage(payload),
      2000
    );
    return host.confirm(`${title}\n\n${message}`, false);
  },
  "modal.confirm": async (host, request) => {
    const { data } = request;
    const script = request.allow("allowModal", "modal.confirm", false);
    const title = truncateForLog(typeof data.title === "string" ? data.title : script.name, 240);
    const message = truncateForLog(
      typeof data.message === "string" ? data.message : "Continue?",
      2000
    );
    return host.confirm(`${title}\n\n${message}`, false);
  },
  "modal.prompt": async (host, request) => {
    const { data } = request;
    request.allow("allowModal", "modal.prompt", false);
    const message = truncateForLog(
      typeof data.message === "string" ? data.message : "Input",
      2000
    );
    const defaultValue = truncateForLog(
      typeof data.defaultValue === "string" ? data.defaultValue : "",
      2000
    );
    return host.prompt(message, defaultValue);
  },
  "modal.json": async (host, request) => {
    const { data, payload } = request;
    const script = request.allow("allowModal", "modal.json", false);
    const title = truncateForLog(
      typeof data.title === "string" ? data.title : `${script.name} Data`,
      240
    );
    const json = truncateForLog(JSON.stringify(data.data ?? payload, null, 2), 12_000);
    host.showModal(title, json);
    return true;
  },
  "ui.set": async (host, request) => {
    const { scriptId, data } = request;
    request.allow("allowUi", "ui.set", false);
    const elements = normalizeUiElements(data.elements);
    host.updateUi(scriptId, () => elements);
    return true;
  },
  "ui.patch": async (host, request) => {
    const { scriptId, data } = request;
    request.allow("allowUi", "ui.patch", false);
    const id = normalizeUiId(data.id);
    if (!id) throw new Error("Missing or invalid UI element id");

    const patchBytes = utf8ByteLength(safeMessage(data.patch));
    if (patchBytes > SCRIPT_SECURITY_LIMITS.maxUiPatchBytes) {
      throw new Error(`UI patch exceeds ${SCRIPT_SECURITY_LIMITS.maxUiPatchBytes} bytes`);
    }

    host.updateUi(scriptId, (elements) => applyUiPatch(elements, id, data.patch));
    return true;
  },
  "ui.clear": async (host, request) => {
    const { scriptId } = request;
    request.allow("allowUi", "ui.clear", false);
    host.updateUi(scriptId, () => []);
    return true;
  },
};
