import { describe, expect, test } from "bun:test";
import { handleHostRequest, type ScriptHostAccess, type WorkerRuntime } from "./host/requests";
import { allPermissions, createFromTemplate, createScript, duplicateScript, freeName } from "./scripts";
import type { ManagedScript, ScriptPermissions } from "./types";

const REQUESTS: [string, keyof ScriptPermissions, boolean][] = [
  ["invoke", "allowInvoke", true],
  ["http.request", "allowHttp", true],
  ["ws.connect", "allowWebSocket", true],
  ["ws.send", "allowWebSocket", true],
  ["ws.close", "allowWebSocket", true],
  ["ws.list", "allowWebSocket", false],
  ["window.snapshot", "allowWindow", false],
  ["window.accounts", "allowWindow", false],
  ["window.selected", "allowWindow", false],
  ["settings.get", "allowSettings", false],
  ["settings.set", "allowSettings", true],
  ["settings.all", "allowSettings", false],
  ["modal.alert", "allowModal", false],
  ["modal.confirm", "allowModal", false],
  ["modal.prompt", "allowModal", false],
  ["modal.json", "allowModal", false],
  ["ui.set", "allowUi", false],
  ["ui.patch", "allowUi", false],
  ["ui.clear", "allowUi", false],
];

function request(script: ManagedScript, action: string, payload: unknown = {}, runtimeId = "runtime") {
  const runtime = {
    runtimeId,
    pending: new Map([["request", { action, startedAtMs: 0, abortControllers: new Set<AbortController>() }]]),
    sockets: new Map(),
  } as unknown as WorkerRuntime;
  const host = {
    workers: new Map([[script.id, runtime]]),
    findScript: () => script,
    snapshot: () => ({ accounts: ["account"] }),
  } as unknown as ScriptHostAccess;
  return handleHostRequest(host, script.id, "runtime", "request", action, payload);
}

function scriptWith(trusted: boolean, denied?: keyof ScriptPermissions): ManagedScript {
  const permissions = allPermissions();
  if (denied) permissions[denied] = false;
  return createScript("Test", "", "", { trusted, permissions });
}

describe("script access", () => {
  for (const [action, permission, needsTrust] of REQUESTS) {
    test(`${action} needs ${permission}`, async () => {
      await expect(request(scriptWith(true, permission), action)).rejects.toThrow(/permission|not allowed|denied/i);
    });
    if (needsTrust) {
      test(`${action} needs trust`, async () => {
        await expect(request(scriptWith(false), action)).rejects.toThrow(/trust/i);
      });
    }
  }

  test("an allowed request is answered", async () => {
    expect(await request(scriptWith(false), "window.accounts")).toEqual(["account"]);
  });

  test("a restarted script gets no answer to an old request", async () => {
    await expect(request(scriptWith(true), "window.accounts", {}, "newer")).rejects.toThrow("not active");
  });

  test("commands outside the list are refused", async () => {
    await expect(request(scriptWith(true), "invoke", { command: "get_account_cookie" })).rejects.toThrow("not allowed");
  });

  test("unknown actions are refused", async () => {
    await expect(request(scriptWith(true), "constructor")).rejects.toThrow("Unknown action");
  });
});

describe("new scripts", () => {
  test("only the hub template starts trusted", () => {
    expect(createFromTemplate("hub", "Hub").trusted).toBe(true);
    for (const template of ["blank", "monitor", "discord"] as const) {
      expect(createFromTemplate(template, "Script").trusted).toBe(false);
    }
  });

  test("a copy is neither trusted nor started with RAM", () => {
    const original = createFromTemplate("hub", "Hub");
    const copy = duplicateScript(original, "Hub 2");
    expect(copy.id).not.toBe(original.id);
    expect([copy.trusted, copy.autoStart]).toEqual([false, false]);
  });

  test("a taken name gets the next number", () => {
    expect(freeName("Hub", [])).toBe("Hub");
    expect(freeName("Hub", ["Hub", "Hub 2"])).toBe("Hub 3");
  });
});
