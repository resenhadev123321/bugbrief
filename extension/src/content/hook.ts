/**
 * MAIN-world lightweight page hook injected via `chrome.scripting.executeScript({ world: "MAIN" })`.
 * Captures `fetch`, `XMLHttpRequest`, `console.error/warn`, `window.onerror`, `unhandledrejection`,
 * SPA history navigations, and optional `x-app-version` / `x-commit-sha` response headers without
 * requiring the intrusive `chrome.debugger` permission.
 */

(() => {
  const GLOBAL_KEY = "__BUGBRIEF_HOOK_STATE__";
  const w = window as unknown as Record<string, unknown>;
  if (w[GLOBAL_KEY]) {
    // Already installed on this document; simply ensure enabled
    (w[GLOBAL_KEY] as { enabled: boolean }).enabled = true;
    return;
  }

  const state = { enabled: true };
  w[GLOBAL_KEY] = state;

  const CHANNEL = "BUGBRIEF_PAGE_EVENT_V1";

  function emit(kind: string, payload: Record<string, unknown>): void {
    if (!state.enabled) return;
    try {
      window.postMessage(
        {
          channel: CHANNEL,
          kind,
          timestamp: new Date().toISOString(),
          payload,
        },
        "*"
      );
    } catch {
      // Never disturb host page execution
    }
  }

  function safeStringify(args: unknown[]): string {
    return args
      .map((arg) => {
        if (typeof arg === "string") return arg;
        if (arg instanceof Error) return `${arg.name}: ${arg.message}`;
        try {
          return JSON.stringify(arg);
        } catch {
          return String(arg);
        }
      })
      .join(" ")
      .slice(0, 1500);
  }

  // 1. Hook console.error & console.warn
  const origError = console.error.bind(console);
  console.error = (...args: unknown[]) => {
    const errArg = args.find((a) => a instanceof Error) as Error | undefined;
    emit("console", {
      level: "error",
      message: safeStringify(args),
      stack: errArg?.stack,
    });
    return origError(...args);
  };

  const origWarn = console.warn.bind(console);
  console.warn = (...args: unknown[]) => {
    emit("console", {
      level: "warn",
      message: safeStringify(args),
    });
    return origWarn(...args);
  };

  // 2. Hook window.onerror & unhandledrejection
  window.addEventListener("error", (ev) => {
    emit("exception", {
      message: ev.message || "Uncaught error",
      stack: ev.error?.stack || `${ev.filename}:${ev.lineno}:${ev.colno}`,
    });
  });

  window.addEventListener("unhandledrejection", (ev) => {
    const reason = ev.reason;
    const message =
      reason instanceof Error
        ? `${reason.name}: ${reason.message}`
        : safeStringify([reason]);
    emit("unhandled_rejection", {
      message: message || "Unhandled Promise rejection",
      stack: reason instanceof Error ? reason.stack : undefined,
    });
  });

  // 3. Hook fetch
  const origFetch = window.fetch.bind(window);
  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const start = performance.now();
    const method = (
      init?.method ||
      (input instanceof Request ? input.method : "GET")
    ).toUpperCase();
    const url =
      typeof input === "string"
        ? input
        : input instanceof URL
          ? input.href
          : input.url;

    try {
      const response = await origFetch(input, init);
      const durationMs = Math.round(performance.now() - start);

      // Opportunistically capture app version / commit headers
      const appVersion = response.headers.get("x-app-version");
      const commitHash =
        response.headers.get("x-commit-sha") ||
        response.headers.get("x-git-commit");
      if (appVersion || commitHash) {
        emit("app_meta", { appVersion, commitHash });
      }

      if (!response.ok) {
        emit("network", {
          method,
          url,
          status: response.status,
          duration_ms: durationMs,
          message: response.statusText || `HTTP ${response.status}`,
        });
      }
      return response;
    } catch (err) {
      const durationMs = Math.round(performance.now() - start);
      emit("network", {
        method,
        url,
        status: undefined,
        duration_ms: durationMs,
        message: err instanceof Error ? err.message : "Network request failed",
      });
      throw err;
    }
  };

  // 4. Hook XMLHttpRequest
  const origOpen = XMLHttpRequest.prototype.open;
  const origSend = XMLHttpRequest.prototype.send;

  XMLHttpRequest.prototype.open = function (
    method: string,
    url: string | URL,
    async?: boolean,
    username?: string | null,
    password?: string | null
  ) {
    (this as unknown as Record<string, unknown>).__bb_meta = {
      method: method.toUpperCase(),
      url: String(url),
    };
    return origOpen.call(
      this,
      method,
      url,
      async ?? true,
      username ?? null,
      password ?? null
    );
  };

  XMLHttpRequest.prototype.send = function (body?: Document | XMLHttpRequestBodyInit | null) {
    const start = performance.now();
    const meta = (this as unknown as Record<string, unknown>).__bb_meta as
      | { method: string; url: string }
      | undefined;

    this.addEventListener("loadend", () => {
      if (!meta) return;
      const durationMs = Math.round(performance.now() - start);
      if (this.status === 0 || this.status >= 400) {
        emit("network", {
          method: meta.method,
          url: meta.url,
          status: this.status || undefined,
          duration_ms: durationMs,
          message: this.statusText || (this.status === 0 ? "XHR network error" : `HTTP ${this.status}`),
        });
      }
    });
    return origSend.call(this, body ?? null);
  };

  // 5. Hook SPA pushState / replaceState
  const origPush = history.pushState.bind(history);
  history.pushState = (...args) => {
    const res = origPush(...args);
    emit("navigate", { url: location.href });
    return res;
  };
  const origReplace = history.replaceState.bind(history);
  history.replaceState = (...args) => {
    const res = origReplace(...args);
    emit("navigate", { url: location.href });
    return res;
  };
})();
