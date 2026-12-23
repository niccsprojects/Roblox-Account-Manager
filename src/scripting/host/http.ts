import { ALLOWED_HTTP_METHODS } from "../commands";
import { SCRIPT_SECURITY_LIMITS, normalizeScriptHttpUrl, utf8ByteLength } from "../security";
import { asRecord } from "../values";
import type { HostRequestHandlers } from "./requests";

async function readResponseTextLimited(response: Response, maxBytes: number): Promise<string> {
  const declaredLength = Number(response.headers.get("content-length") || "");
  if (Number.isFinite(declaredLength) && declaredLength > maxBytes) {
    throw new Error(`HTTP response exceeds ${maxBytes} bytes`);
  }

  if (!response.body) {
    return "";
  }

  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let total = 0;
  let text = "";

  while (true) {
    const chunk = await reader.read();
    if (chunk.done) {
      break;
    }
    if (!chunk.value) {
      continue;
    }
    total += chunk.value.byteLength;
    if (total > maxBytes) {
      try {
        await reader.cancel();
      } catch {
      }
      throw new Error(`HTTP response exceeds ${maxBytes} bytes`);
    }
    text += decoder.decode(chunk.value, { stream: true });
  }

  text += decoder.decode();
  return text;
}

export const httpRequests: HostRequestHandlers = {
  "http.request": async (_host, request) => {
    const { data } = request;
    request.allow("allowHttp", "http.request", true);
    const allowPrivateNetwork = data.allowPrivateNetwork === true;
    const url = normalizeScriptHttpUrl(String(data.url || ""), allowPrivateNetwork);

    const method = String(data.method || "GET").toUpperCase();
    if (!ALLOWED_HTTP_METHODS.has(method)) {
      throw new Error(`HTTP method is not allowed: ${method}`);
    }

    const timeoutRaw = Number(data.timeoutMs ?? 10_000);
    const timeoutMs = Number.isFinite(timeoutRaw)
      ? Math.min(
          SCRIPT_SECURITY_LIMITS.maxHttpTimeoutMs,
          Math.max(500, Math.floor(timeoutRaw))
        )
      : 10_000;

    const headersRaw = asRecord(data.headers);
    const headerEntries = Object.entries(headersRaw);
    if (headerEntries.length > SCRIPT_SECURITY_LIMITS.maxHttpHeaders) {
      throw new Error("Too many HTTP headers");
    }

    const headers = new Headers();
    for (const [keyRaw, valueRaw] of headerEntries) {
      const key = String(keyRaw || "").trim();
      if (!key) {
        continue;
      }
      if (key.length > SCRIPT_SECURITY_LIMITS.maxHttpHeaderNameChars) {
        throw new Error(`HTTP header name is too long: ${key}`);
      }
      const value = String(valueRaw ?? "");
      if (value.length > SCRIPT_SECURITY_LIMITS.maxHttpHeaderValueChars) {
        throw new Error(`HTTP header value is too long for: ${key}`);
      }
      headers.set(key, value);
    }

    let body: BodyInit | undefined;
    if (data.body !== undefined && data.body !== null) {
      if (method === "GET" || method === "HEAD") {
        throw new Error(`HTTP ${method} requests cannot include a body`);
      }

      if (typeof data.body === "string") {
        if (utf8ByteLength(data.body) > SCRIPT_SECURITY_LIMITS.maxHttpBodyBytes) {
          throw new Error(`HTTP body exceeds ${SCRIPT_SECURITY_LIMITS.maxHttpBodyBytes} bytes`);
        }
        body = data.body;
      } else {
        let jsonBody = "";
        try {
          jsonBody = JSON.stringify(data.body);
        } catch {
          throw new Error("HTTP body is not JSON serializable");
        }
        if (utf8ByteLength(jsonBody) > SCRIPT_SECURITY_LIMITS.maxHttpBodyBytes) {
          throw new Error(`HTTP body exceeds ${SCRIPT_SECURITY_LIMITS.maxHttpBodyBytes} bytes`);
        }
        body = jsonBody;
        if (!headers.has("content-type")) {
          headers.set("content-type", "application/json");
        }
      }
    }

    const controller = new AbortController();
    let timedOut = false;
    request.onAbort(controller);
    const timer = window.setTimeout(() => {
      timedOut = true;
      controller.abort();
    }, timeoutMs);

    try {
      request.allow("allowHttp", "http.request", true);
      const response = await fetch(url, {
        method,
        headers,
        body,
        signal: controller.signal,
      });

      request.active();
      const text = await readResponseTextLimited(response, SCRIPT_SECURITY_LIMITS.maxHttpResponseBytes);
      request.active();

      let json: unknown = null;
      if (text.trim().length > 0) {
        try {
          json = JSON.parse(text);
        } catch {
          json = null;
        }
      }

      return {
        ok: response.ok,
        status: response.status,
        statusText: response.statusText,
        url: response.url,
        headers: Object.fromEntries(response.headers.entries()),
        text,
        json,
      };
    } catch (error) {
      if (timedOut) {
        throw new Error("HTTP request timed out");
      }
      if (error instanceof DOMException && error.name === "AbortError") {
        throw new Error("Script request was cancelled");
      }
      throw error;
    } finally {
      window.clearTimeout(timer);
      request.releaseAbort(controller);
    }
  },
};
