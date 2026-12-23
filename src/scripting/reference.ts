import { SCRIPT_INVOKE_COMMANDS } from "./commands";

export interface ReferenceEntry {
  name: string;
  usage: string;
  description: string;
}

export const SCRIPT_FUNCTIONS: ReferenceEntry[] = [
  { name: "ram.info", usage: 'ram.info("Hello")', description: "Write a line to the output" },
  { name: "ram.warn", usage: 'ram.warn("Careful")', description: "Write a warning to the output" },
  { name: "ram.error", usage: 'ram.error("Failed")', description: "Write an error to the output" },
  { name: "ram.debug", usage: "ram.debug(value)", description: "Write a detail to the output" },
  { name: "ram.sleep", usage: "await ram.sleep(1000)", description: "Wait, in milliseconds" },
  { name: "ram.now", usage: "ram.now()", description: "Current time in milliseconds" },
  { name: "ram.randomId", usage: "ram.randomId()", description: "Create a random ID" },
  { name: "ram.on", usage: 'ram.on("window:update", (snapshot) => {})', description: "Run code when accounts or the selection change" },
  { name: "ram.invoke", usage: 'await ram.invoke("get_presence", { userIds: [1] })', description: "Run a RAM command" },
  { name: "ram.window.snapshot", usage: "await ram.window.snapshot()", description: "Accounts, selection, status and settings" },
  { name: "ram.window.accounts", usage: "await ram.window.accounts()", description: "All accounts without their logins" },
  { name: "ram.window.selected", usage: "await ram.window.selected()", description: "IDs of the selected accounts" },
  { name: "ram.http.get", usage: 'await ram.http.get("https://example.com")', description: "Load a web address" },
  { name: "ram.http.post", usage: 'await ram.http.post("https://example.com", { a: 1 })', description: "Send data to a web address" },
  { name: "ram.http.request", usage: 'await ram.http.request({ url: "http://127.0.0.1:3847", allowPrivateNetwork: true })', description: "Web request with all options, also to this PC" },
  { name: "ram.ws.connect", usage: 'await ram.ws.connect({ url: "wss://example.com" })', description: "Open a live connection" },
  { name: "ram.ws.send", usage: "await ram.ws.send(connectionId, data)", description: "Send data over a live connection" },
  { name: "ram.ws.on", usage: "ram.ws.on((event) => {})", description: "Run code on open, message, error and close" },
  { name: "ram.ws.close", usage: "await ram.ws.close(connectionId)", description: "Close a live connection" },
  { name: "ram.ws.list", usage: "await ram.ws.list()", description: "All open live connections" },
  { name: "ram.ui.set", usage: 'await ram.ui.set([{ id: "go", type: "button", text: "Go" }])', description: "Show your own controls next to the script" },
  { name: "ram.ui.patch", usage: 'await ram.ui.patch("go", { disabled: true })', description: "Change one of your controls" },
  { name: "ram.ui.on", usage: "ram.ui.on((event) => {})", description: "Run code when a control is used" },
  { name: "ram.ui.clear", usage: "await ram.ui.clear()", description: "Remove your controls" },
  { name: "ram.modal.alert", usage: 'await ram.modal.alert({ message: "Done" })', description: "Show a message" },
  { name: "ram.modal.confirm", usage: 'await ram.modal.confirm({ message: "Continue?" })', description: "Ask yes or no" },
  { name: "ram.modal.prompt", usage: 'await ram.modal.prompt({ message: "Name" })', description: "Ask for a text" },
  { name: "ram.modal.json", usage: 'await ram.modal.json({ title: "Data", data })', description: "Show data in a window" },
  { name: "ram.settings.get", usage: 'await ram.settings.get("key", "default")', description: "Read a saved value of this script" },
  { name: "ram.settings.set", usage: 'await ram.settings.set("key", "value")', description: "Save a value for this script" },
  { name: "ram.settings.all", usage: "await ram.settings.all()", description: "All saved values of this script" },
];

export const SCRIPT_COMMANDS: readonly string[] = SCRIPT_INVOKE_COMMANDS;
