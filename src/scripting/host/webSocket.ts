import { buildId } from "../scripts";
import { SCRIPT_SECURITY_LIMITS, normalizeWebSocketUrl, utf8ByteLength } from "../security";
import { wsMessageToPayload, wsStateLabel } from "../values";
import type { HostRequestHandlers } from "./requests";

const WS_CLOSE_REASON_MAX_CHARS = 123;

export const webSocketRequests: HostRequestHandlers = {
  "ws.connect": async (host, request) => {
    const { scriptId, data } = request;
    request.allow("allowWebSocket", "ws.connect", true);
    const runtime = request.active();
    if (runtime.sockets.size >= SCRIPT_SECURITY_LIMITS.maxWebSocketConnections) {
      throw new Error(
        `WebSocket limit reached (${SCRIPT_SECURITY_LIMITS.maxWebSocketConnections})`
      );
    }

    const allowPrivateNetwork = data.allowPrivateNetwork === true;
    const url = normalizeWebSocketUrl(String(data.url || ""), allowPrivateNetwork);
    const requestedId = String(data.connectionId || "").trim();
    const connectionId = requestedId || buildId("ws");
    if (!/^[A-Za-z0-9._:-]{1,96}$/.test(connectionId)) {
      throw new Error("WebSocket connectionId contains unsupported characters");
    }
    if (connectionId.length > SCRIPT_SECURITY_LIMITS.maxWebSocketConnectionIdChars) {
      throw new Error("WebSocket connectionId is too long");
    }

    if (runtime.sockets.has(connectionId)) {
      throw new Error(`WebSocket connection already exists: ${connectionId}`);
    }

    const protocolsInput = data.protocols;
    let protocols: string[] | undefined;
    if (Array.isArray(protocolsInput)) {
      protocols = protocolsInput
        .map((entry) => String(entry || "").trim())
        .filter((entry) => entry.length > 0);
    } else if (typeof protocolsInput === "string" && protocolsInput.trim().length > 0) {
      protocols = [protocolsInput.trim()];
    }

    if (protocols && protocols.length > SCRIPT_SECURITY_LIMITS.maxWebSocketProtocols) {
      throw new Error("Too many WebSocket protocols");
    }
    if (
      protocols &&
      protocols.some((entry) => entry.length > SCRIPT_SECURITY_LIMITS.maxWebSocketProtocolChars)
    ) {
      throw new Error("WebSocket protocol value is too long");
    }

    request.allow("allowWebSocket", "ws.connect", true);
    const socket = protocols && protocols.length > 0 ? new WebSocket(url, protocols) : new WebSocket(url);
    runtime.sockets.set(connectionId, socket);

    const runtimeFingerprint = runtime.runtimeId;
    const runtimeStillActive = () => {
      const current = host.workers.get(scriptId);
      return current?.runtimeId === runtimeFingerprint;
    };

    socket.onopen = () => {
      if (!runtimeStillActive()) {
        return;
      }
      host.appendLog(scriptId, "info", "host", `WS open ${connectionId} -> ${url}`);
      host.postEvent(scriptId, "ws", {
        event: "open",
        connectionId,
        url,
        state: wsStateLabel(socket.readyState),
      });
    };

    socket.onerror = () => {
      if (!runtimeStillActive()) {
        return;
      }
      host.appendLog(scriptId, "warn", "host", `WS error ${connectionId}`);
      host.postEvent(scriptId, "ws", {
        event: "error",
        connectionId,
        url,
        state: wsStateLabel(socket.readyState),
      });
    };

    socket.onclose = (event) => {
      const current = host.workers.get(scriptId);
      if (current?.runtimeId === runtimeFingerprint) {
        current.sockets.delete(connectionId);
      }

      if (!runtimeStillActive()) {
        return;
      }

      host.appendLog(
        scriptId,
        "info",
        "host",
        `WS close ${connectionId} (code=${event.code}${event.reason ? `, reason=${event.reason}` : ""})`
      );
      host.postEvent(scriptId, "ws", {
        event: "close",
        connectionId,
        url,
        code: event.code,
        reason: event.reason,
        wasClean: event.wasClean,
        state: wsStateLabel(socket.readyState),
      });
    };

    socket.onmessage = async (event) => {
      if (!runtimeStillActive()) {
        return;
      }
      const payloadData = await wsMessageToPayload(event.data);
      if (payloadData.truncated) {
        host.appendLog(
          scriptId,
          "warn",
          "host",
          `WS message on ${connectionId} exceeded ${SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes} bytes and was truncated`
        );
      }
      const dataType =
        typeof event.data === "string"
          ? "text"
          : event.data instanceof Blob
            ? "blob"
            : event.data instanceof ArrayBuffer
              ? "arrayBuffer"
              : typeof event.data;
      host.postEvent(scriptId, "ws", {
        event: "message",
        connectionId,
        url,
        dataType,
        text: payloadData.text,
        json: payloadData.json,
        truncated: payloadData.truncated,
        state: wsStateLabel(socket.readyState),
      });
    };

    return {
      connectionId,
      url,
      state: wsStateLabel(socket.readyState),
    };
  },
  "ws.send": async (_host, request) => {
    const { data } = request;
    request.allow("allowWebSocket", "ws.send", true);
    const runtime = request.active();

    const connectionId = String(data.connectionId || "").trim();
    if (!connectionId) {
      throw new Error("Missing WebSocket connectionId");
    }

    const socket = runtime.sockets.get(connectionId);
    if (!socket) {
      throw new Error(`WebSocket connection not found: ${connectionId}`);
    }

    if (socket.readyState === WebSocket.CONNECTING) {
      await new Promise<void>((resolve, reject) => {
        const timeout = window.setTimeout(() => {
          cleanup();
          reject(new Error(`WebSocket ${connectionId} did not open in time`));
        }, 5000);

        const onOpen = () => {
          cleanup();
          resolve();
        };

        const onClose = () => {
          cleanup();
          reject(new Error(`WebSocket ${connectionId} closed before open`));
        };

        const onError = () => {
          cleanup();
          reject(new Error(`WebSocket ${connectionId} failed while connecting`));
        };

        const cleanup = () => {
          window.clearTimeout(timeout);
          socket.removeEventListener("open", onOpen);
          socket.removeEventListener("close", onClose);
          socket.removeEventListener("error", onError);
        };

        socket.addEventListener("open", onOpen, { once: true });
        socket.addEventListener("close", onClose, { once: true });
        socket.addEventListener("error", onError, { once: true });
      });
    }

    request.allow("allowWebSocket", "ws.send", true);
    if (socket.readyState !== WebSocket.OPEN) {
      throw new Error(`WebSocket ${connectionId} is ${wsStateLabel(socket.readyState)}`);
    }

    const frame = data.data;
    if (typeof frame === "string") {
      if (utf8ByteLength(frame) > SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes) {
        throw new Error(
          `WebSocket payload exceeds ${SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes} bytes`
        );
      }
      socket.send(frame);
    } else if (frame instanceof ArrayBuffer) {
      if (frame.byteLength > SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes) {
        throw new Error(
          `WebSocket payload exceeds ${SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes} bytes`
        );
      }
      socket.send(frame);
    } else if (ArrayBuffer.isView(frame)) {
      if (frame.byteLength > SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes) {
        throw new Error(
          `WebSocket payload exceeds ${SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes} bytes`
        );
      }
      socket.send(frame);
    } else {
      let encoded = "";
      try {
        encoded = JSON.stringify(frame ?? null);
      } catch {
        throw new Error("WebSocket payload is not serializable");
      }
      if (utf8ByteLength(encoded) > SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes) {
        throw new Error(
          `WebSocket payload exceeds ${SCRIPT_SECURITY_LIMITS.maxWebSocketMessageBytes} bytes`
        );
      }
      socket.send(encoded);
    }

    return {
      connectionId,
      state: wsStateLabel(socket.readyState),
    };
  },
  "ws.close": async (_host, request) => {
    const { data } = request;
    request.allow("allowWebSocket", "ws.close", true);
    const runtime = request.active();

    const connectionId = String(data.connectionId || "").trim();
    const code = typeof data.code === "number" && Number.isInteger(data.code) ? data.code : undefined;
    const reason = typeof data.reason === "string" ? data.reason : undefined;

    if (reason && reason.length > WS_CLOSE_REASON_MAX_CHARS) {
      throw new Error(`WebSocket close reason exceeds ${WS_CLOSE_REASON_MAX_CHARS} characters`);
    }
    if (code !== undefined && (code < 1000 || code > 4999)) {
      throw new Error("WebSocket close code must be between 1000 and 4999");
    }

    if (connectionId) {
      const socket = runtime.sockets.get(connectionId);
      if (!socket) {
        throw new Error(`WebSocket connection not found: ${connectionId}`);
      }
      socket.close(code, reason);
      return true;
    }

    for (const socket of runtime.sockets.values()) {
      socket.close(code, reason);
    }
    return true;
  },
  "ws.list": async (_host, request) => {
    request.allow("allowWebSocket", "ws.list", false);
    const runtime = request.active();
    return [...runtime.sockets.entries()].map(([connectionId, socket]) => ({
      connectionId,
      url: socket.url,
      state: wsStateLabel(socket.readyState),
    }));
  },
};
