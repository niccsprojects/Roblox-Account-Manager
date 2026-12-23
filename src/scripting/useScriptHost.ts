import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useConfirm, usePrompt } from "../hooks/usePrompt";
import { useTr } from "../i18n/text";
import { useStore } from "../store";
import { handleHostRequest, type ScriptHostAccess, type WorkerRuntime } from "./host/requests";
import { buildId, ensureScriptSourceSize, normalizeScript } from "./scripts";
import {
  SCRIPT_SECURITY_LIMITS,
  getScriptSecuritySignature,
  sanitizeScriptSourceForSave,
  truncateForLog,
} from "./security";
import type {
  ManagedScript,
  ScriptLogEntry,
  ScriptLogLevel,
  ScriptRuntimeState,
  ScriptUiElement,
  ScriptWindowSnapshot,
  WorkerIncomingMessage,
} from "./types";
import { safeMessage } from "./values";
import { createScriptWorker } from "./workerSource";

const MAX_LOG_ENTRIES = 800;

const IDLE_RUNTIME: ScriptRuntimeState = {
  status: "idle",
  startedAtMs: null,
  stoppedAtMs: null,
  lastError: null,
  errorLine: null,
  uiElements: [],
};

const NO_LOGS: ScriptLogEntry[] = [];

function byName(a: ManagedScript, b: ManagedScript): number {
  return a.name.localeCompare(b.name);
}

function useWindowSnapshot(): ScriptWindowSnapshot {
  const store = useStore();
  return useMemo(
    () => ({
      ts: Date.now(),
      placeId: store.placeId,
      jobId: store.jobId,
      launchData: store.launchData,
      selectedUserIds: [...store.selectedIds],
      accounts: store.accounts.map((account) => ({
        userId: account.UserID,
        username: account.Username,
        alias: account.Alias,
        group: account.Group,
        valid: account.Valid,
        lastUse: account.LastUse,
        lastAttemptedRefresh: account.LastAttemptedRefresh,
      })),
      presenceByUserId: Object.fromEntries(
        [...store.presenceByUserId.entries()].map(([key, value]) => [String(key), value])
      ),
      launchedUserIds: [...store.launchedByProgram],
      botting: store.bottingStatus,
      generator: store.generatorStatus,
      settings: store.settings,
    }),
    [
      store.placeId,
      store.jobId,
      store.launchData,
      store.selectedIds,
      store.accounts,
      store.presenceByUserId,
      store.launchedByProgram,
      store.bottingStatus,
      store.generatorStatus,
      store.settings,
    ]
  );
}

export function useScriptHost() {
  const store = useStore();
  const t = useTr();
  const prompt = usePrompt();
  const confirm = useConfirm();
  const snapshot = useWindowSnapshot();

  const [scripts, setScripts] = useState<ManagedScript[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [logs, setLogs] = useState<Record<string, ScriptLogEntry[]>>({});
  const [runtimes, setRuntimes] = useState<Record<string, ScriptRuntimeState>>({});

  const scriptsRef = useRef<ManagedScript[]>([]);
  const workersRef = useRef<Map<string, WorkerRuntime>>(new Map());
  const snapshotRef = useRef(snapshot);
  const signaturesRef = useRef<Record<string, string>>({});
  const autoStartDoneRef = useRef(false);
  const writesRef = useRef<Promise<unknown>>(Promise.resolve());

  function replaceScripts(update: (previous: ManagedScript[]) => ManagedScript[]) {
    scriptsRef.current = update(scriptsRef.current);
    setScripts(scriptsRef.current);
  }

  function appendLog(
    scriptId: string,
    level: ScriptLogLevel,
    source: "script" | "host",
    message: string,
    detail?: string
  ) {
    const entry: ScriptLogEntry = {
      id: buildId("log"),
      at: Date.now(),
      level,
      source,
      message: truncateForLog(message),
      detail: detail && truncateForLog(detail),
    };
    setLogs((previous) => ({
      ...previous,
      [scriptId]: [...(previous[scriptId] || NO_LOGS), entry].slice(-MAX_LOG_ENTRIES),
    }));
  }

  function updateRuntime(
    scriptId: string,
    update: (runtime: ScriptRuntimeState) => Partial<ScriptRuntimeState>
  ) {
    setRuntimes((previous) => {
      const runtime = previous[scriptId] || IDLE_RUNTIME;
      return { ...previous, [scriptId]: { ...runtime, ...update(runtime) } };
    });
  }

  function updateUi(scriptId: string, update: (elements: ScriptUiElement[]) => ScriptUiElement[]) {
    updateRuntime(scriptId, (runtime) => ({ uiElements: update(runtime.uiElements) }));
  }

  function postEvent(scriptId: string, event: string, payload: unknown) {
    workersRef.current.get(scriptId)?.worker.postMessage({ type: "host-event", event, payload });
  }

  const hostRef = useRef<ScriptHostAccess | null>(null);
  hostRef.current = {
    workers: workersRef.current,
    findScript: (scriptId) => {
      const script = scriptsRef.current.find((item) => item.id === scriptId);
      if (!script) {
        throw new Error("Script does not exist");
      }
      return script;
    },
    snapshot: () => snapshotRef.current,
    appendLog,
    postEvent,
    updateUi,
    confirm,
    prompt,
    showModal: store.showModal,
  };

  function endWorker(scriptId: string): boolean {
    const runtime = workersRef.current.get(scriptId);
    if (!runtime) return false;

    for (const pending of runtime.pending.values()) {
      pending.abortControllers.forEach((controller) => controller.abort());
    }
    runtime.pending.clear();
    for (const socket of runtime.sockets.values()) {
      try {
        socket.close(1000, "script stopped");
      } catch {
      }
    }
    runtime.sockets.clear();
    runtime.worker.postMessage({ type: "stop" });
    runtime.worker.terminate();
    workersRef.current.delete(scriptId);
    updateRuntime(scriptId, () => ({ status: "stopped", stoppedAtMs: Date.now(), uiElements: [] }));
    return true;
  }

  function stop(scriptId: string) {
    if (endWorker(scriptId)) {
      appendLog(scriptId, "info", "host", t("Stopped"));
    }
  }

  function fail(scriptId: string, summary: string, line: number | null, detail?: string) {
    endWorker(scriptId);
    appendLog(
      scriptId,
      "error",
      "host",
      line ? t("Line {{line}}: {{error}}", { line, error: summary }) : summary,
      detail
    );
    updateRuntime(scriptId, () => ({
      status: "error",
      stoppedAtMs: Date.now(),
      lastError: summary,
      errorLine: line,
    }));
  }

  function answerRequest(scriptId: string, runtime: WorkerRuntime, message: Record<string, unknown>) {
    const requestId = String(message.requestId || "");
    const action = String(message.action || "");
    if (!requestId || !action) return;

    const respond = (response: { ok: true; result: unknown } | { ok: false; error: string }) =>
      runtime.worker.postMessage({ type: "host-response", requestId, ...response });
    const isWaiting = () =>
      workersRef.current.get(scriptId)?.runtimeId === runtime.runtimeId && runtime.pending.has(requestId);

    if (runtime.pending.has(requestId)) {
      respond({ ok: false, error: `Duplicate host request id: ${requestId}` });
      return;
    }
    if (runtime.pending.size >= SCRIPT_SECURITY_LIMITS.maxPendingHostRequests) {
      respond({
        ok: false,
        error: `Too many pending host requests (max ${SCRIPT_SECURITY_LIMITS.maxPendingHostRequests})`,
      });
      return;
    }

    runtime.pending.set(requestId, { action, startedAtMs: Date.now(), abortControllers: new Set() });
    handleHostRequest(hostRef.current!, scriptId, runtime.runtimeId, requestId, action, message.payload)
      .then((result) => {
        if (isWaiting()) respond({ ok: true, result });
      })
      .catch((error) => {
        if (!isWaiting()) return;
        const text = safeMessage(error);
        const summary = error instanceof Error ? error.message : text;
        appendLog(scriptId, "warn", "host", `${action}: ${summary}`, text);
        respond({ ok: false, error: text });
      })
      .finally(() => {
        if (workersRef.current.get(scriptId)?.runtimeId === runtime.runtimeId) {
          runtime.pending.delete(requestId);
        }
      });
  }

  function handleWorkerMessage(scriptId: string, runtime: WorkerRuntime, raw: unknown) {
    if (workersRef.current.get(scriptId) !== runtime) return;
    const message = raw as WorkerIncomingMessage;

    if (message.type === "host-log") {
      appendLog(scriptId, message.level || "info", "script", String(message.message || ""));
    } else if (message.type === "script-finished") {
      endWorker(scriptId);
      appendLog(scriptId, "info", "host", t("Finished"));
    } else if (message.type === "script-error") {
      const detail = String(message.error || "Unknown script error");
      const line = typeof message.line === "number" ? message.line : null;
      fail(scriptId, String(message.summary || detail), line, detail);
    } else if (message.type === "host-request") {
      answerRequest(scriptId, runtime, raw as Record<string, unknown>);
    }
  }

  function run(scriptId: string) {
    const script = scriptsRef.current.find((item) => item.id === scriptId);
    if (!script?.enabled) return;

    endWorker(scriptId);
    const code = sanitizeScriptSourceForSave(script.source);
    try {
      ensureScriptSourceSize(code);
    } catch (error) {
      fail(scriptId, error instanceof Error ? error.message : String(error), null);
      return;
    }

    const worker = createScriptWorker();
    const runtime: WorkerRuntime = {
      worker,
      runtimeId: buildId("runtime"),
      pending: new Map(),
      sockets: new Map(),
    };
    workersRef.current.set(scriptId, runtime);
    worker.onmessage = (event) => handleWorkerMessage(scriptId, runtime, event.data);
    worker.onerror = (event) => {
      if (workersRef.current.get(scriptId) === runtime) {
        fail(scriptId, event.message || "Worker crashed", null);
      }
    };

    appendLog(scriptId, "info", "host", t("Started"));
    updateRuntime(scriptId, () => ({
      ...IDLE_RUNTIME,
      status: "running",
      startedAtMs: Date.now(),
    }));
    worker.postMessage({
      type: "start",
      code,
      metadata: {
        id: script.id,
        name: script.name,
        trusted: script.trusted,
        permissions: script.permissions,
      },
    });
    postEvent(scriptId, "window:update", snapshotRef.current);
  }

  function afterOtherWrites<T>(write: () => Promise<T>): Promise<T> {
    const result = writesRef.current.then(write);
    writesRef.current = result.catch(() => undefined);
    return result;
  }

  async function writeScript(script: ManagedScript): Promise<ManagedScript | null> {
    try {
      const prepared = normalizeScript({
        ...script,
        language: "javascript",
        source: sanitizeScriptSourceForSave(script.source),
        updatedAtMs: Date.now(),
      });
      if (!prepared.id) {
        throw new Error("Script id is required");
      }
      ensureScriptSourceSize(prepared.source);
      const saved = normalizeScript(await invoke<ManagedScript>("save_script", { script: prepared }));
      if (scriptsRef.current.some((item) => item.id === saved.id && item.source !== saved.source)) {
        updateRuntime(saved.id, () => ({ errorLine: null }));
      }
      replaceScripts((previous) =>
        [...previous.filter((item) => item.id !== saved.id), saved].sort(byName)
      );
      return saved;
    } catch (error) {
      store.setError(String(error));
      return null;
    }
  }

  function save(script: ManagedScript): Promise<ManagedScript | null> {
    return afterOtherWrites(() => writeScript(script));
  }

  function update(
    scriptId: string,
    change: (script: ManagedScript) => Partial<ManagedScript>
  ): Promise<ManagedScript | null> {
    return afterOtherWrites(async () => {
      const script = scriptsRef.current.find((item) => item.id === scriptId);
      return script ? writeScript({ ...script, ...change(script) }) : null;
    });
  }

  function remove(scriptId: string): Promise<boolean> {
    return afterOtherWrites(() => erase(scriptId));
  }

  async function erase(scriptId: string): Promise<boolean> {
    endWorker(scriptId);
    try {
      await invoke<boolean>("delete_script", { scriptId });
    } catch (error) {
      store.setError(String(error));
      return false;
    }
    replaceScripts((previous) => previous.filter((item) => item.id !== scriptId));
    setLogs(({ [scriptId]: _logs, ...rest }) => rest);
    setRuntimes(({ [scriptId]: _runtime, ...rest }) => rest);
    return true;
  }

  useEffect(() => {
    invoke<ManagedScript[]>("get_scripts")
      .then((fetched) => replaceScripts(() => fetched.map(normalizeScript).sort(byName)))
      .catch((error) => store.setError(String(error)))
      .finally(() => setLoaded(true));
    return () => {
      for (const id of [...workersRef.current.keys()]) {
        endWorker(id);
      }
    };
  }, []);

  useEffect(() => {
    snapshotRef.current = snapshot;
    for (const id of workersRef.current.keys()) {
      postEvent(id, "window:update", snapshot);
    }
  }, [snapshot]);

  useEffect(() => {
    if (!loaded || autoStartDoneRef.current) return;
    autoStartDoneRef.current = true;
    for (const script of scriptsRef.current) {
      if (script.enabled && script.autoStart) {
        run(script.id);
      }
    }
  }, [loaded, scripts]);

  useEffect(() => {
    const signatures: Record<string, string> = {};
    for (const script of scripts) {
      const signature = getScriptSecuritySignature(script);
      const previous = signaturesRef.current[script.id];
      signatures[script.id] = signature;
      if (previous && previous !== signature && endWorker(script.id)) {
        appendLog(script.id, "warn", "host", t("Stopped because its access changed"));
      }
    }
    signaturesRef.current = signatures;
  }, [scripts]);

  return {
    scripts,
    loaded,
    runtimeOf: (scriptId: string) => runtimes[scriptId] || IDLE_RUNTIME,
    logsOf: (scriptId: string) => logs[scriptId] || NO_LOGS,
    clearLogs: (scriptId: string) => setLogs((previous) => ({ ...previous, [scriptId]: NO_LOGS })),
    run,
    stop,
    save,
    update,
    remove,
    updateUi,
    sendUiEvent: (scriptId: string, payload: Record<string, unknown>) => postEvent(scriptId, "ui", payload),
  };
}

export type ScriptHost = ReturnType<typeof useScriptHost>;
