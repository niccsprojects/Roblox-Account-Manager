import { assertScriptPermission } from "../security";
import type { ManagedScript, ScriptLogLevel, ScriptPermissions, ScriptUiElement, ScriptWindowSnapshot } from "../types";
import { asRecord } from "../values";
import { appRequests } from "./app";
import { httpRequests } from "./http";
import { webSocketRequests } from "./webSocket";

export interface WorkerRuntime {
  worker: Worker;
  runtimeId: string;
  pending: Map<string, { action: string; startedAtMs: number; abortControllers: Set<AbortController> }>;
  sockets: Map<string, WebSocket>;
}

export interface ScriptHostAccess {
  workers: Map<string, WorkerRuntime>;
  findScript: (scriptId: string) => ManagedScript;
  snapshot: () => ScriptWindowSnapshot;
  appendLog: (scriptId: string, level: ScriptLogLevel, source: "script" | "host", message: string, detail?: string) => void;
  postEvent: (scriptId: string, event: string, payload: unknown) => void;
  updateUi: (scriptId: string, update: (elements: ScriptUiElement[]) => ScriptUiElement[]) => void;
  confirm: (message: string, destructive?: boolean) => Promise<boolean>;
  prompt: (message: string, defaultValue?: string) => Promise<string | null>;
  showModal: (title: string, content: string) => void;
}

export interface HostRequest {
  scriptId: string;
  payload: unknown;
  data: Record<string, unknown>;
  active: () => WorkerRuntime;
  allow: (permission: keyof ScriptPermissions, action: string, trustRequired: boolean) => ManagedScript;
  onAbort: (controller: AbortController) => void;
  releaseAbort: (controller: AbortController) => void;
}

export type HostRequestHandlers = Record<string, (host: ScriptHostAccess, request: HostRequest) => Promise<unknown>>;

const HANDLERS = new Map(Object.entries({ ...appRequests, ...httpRequests, ...webSocketRequests }));

export async function handleHostRequest(
  host: ScriptHostAccess,
  scriptId: string,
  runtimeId: string,
  requestId: string,
  action: string,
  payload: unknown
): Promise<unknown> {
  const active = () => {
    const runtime = host.workers.get(scriptId);
    if (!runtime || runtime.runtimeId !== runtimeId) {
      throw new Error("Script runtime is not active");
    }
    if (!runtime.pending.has(requestId)) {
      throw new Error("Script request was cancelled");
    }
    return runtime;
  };

  const handler = HANDLERS.get(action);
  if (!handler) {
    throw new Error(`Unknown action: ${action}`);
  }
  return handler(host, {
    scriptId,
    payload,
    data: asRecord(payload),
    active,
    allow: (permission, requested, trustRequired) => {
      active();
      const script = host.findScript(scriptId);
      assertScriptPermission(script, permission, requested, trustRequired);
      return script;
    },
    onAbort: (controller) => {
      active().pending.get(requestId)?.abortControllers.add(controller);
    },
    releaseAbort: (controller) => {
      const runtime = host.workers.get(scriptId);
      if (runtime?.runtimeId === runtimeId) {
        runtime.pending.get(requestId)?.abortControllers.delete(controller);
      }
    },
  });
}
