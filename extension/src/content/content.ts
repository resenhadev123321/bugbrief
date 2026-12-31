/**
 * ISOLATED-world content script:
 * - Captures environment metadata (browser, OS, viewport, URL, language, meta app-version)
 * - Captures DOM clicks, safe inputs (never password/email values), SPA navigations
 * - Receives page hook events via window.postMessage, applies 1st-layer redaction, and relays to sw.ts
 */

import { isSensitiveField, redactTextLite, redactUrlLite } from "../lib/redact-lite";
import type { Environment } from "../types";

(() => {
  const FLAG = "__BUGBRIEF_CONTENT_ACTIVE__";
  const w = window as unknown as Record<string, unknown>;
  if (w[FLAG]) return;
  w[FLAG] = true;

  const CHANNEL = "BUGBRIEF_PAGE_EVENT_V1";

  function detectBrowser(ua: string): string {
    const edge = ua.match(/Edg\/([\d.]+)/);
    if (edge) return `Edge ${edge[1]}`;
    const chrome = ua.match(/Chrome\/([\d.]+)/);
    if (chrome) return `Chrome ${chrome[1]}`;
    const firefox = ua.match(/Firefox\/([\d.]+)/);
    if (firefox) return `Firefox ${firefox[1]}`;
    const safari = ua.match(/Version\/([\d.]+).*Safari/);
    if (safari) return `Safari ${safari[1]}`;
    return "Navegador desconhecido";
  }

  function detectOS(ua: string): string {
    if (ua.includes("Windows NT")) return "Windows";
    if (ua.includes("Mac OS X")) return "macOS";
    if (ua.includes("Android")) return "Android";
    if (ua.includes("iPhone") || ua.includes("iPad")) return "iOS";
    if (ua.includes("Linux")) return "Linux";
    return navigator.platform || "Desconhecido";
  }

  function captureEnvironment(): Environment {
    const ua = navigator.userAgent;
    const metaVersion = document
      .querySelector('meta[name="app-version"], meta[name="version"]')
      ?.getAttribute("content") || undefined;
    const metaCommit = document
      .querySelector('meta[name="commit-sha"], meta[name="git-commit"]')
      ?.getAttribute("content") || undefined;

    return {
      browser: detectBrowser(ua),
      os: detectOS(ua),
      viewport: `${window.innerWidth}x${window.innerHeight}`,
      url: redactUrlLite(location.href),
      user_agent: ua,
      language: navigator.language,
      app_version: metaVersion,
      commit_hash: metaCommit,
    };
  }

  function buildSelector(el: Element): string {
    const tag = el.tagName.toLowerCase();
    if (el.id) return `${tag}#${el.id}`;
    const testId = el.getAttribute("data-testid") || el.getAttribute("name");
    if (testId) return `${tag}[name="${testId}"]`;
    const cls = (el.className && typeof el.className === "string"
      ? el.className.trim().split(/\s+/).slice(0, 2).join(".")
      : "");
    return cls ? `${tag}.${cls}` : tag;
  }

  function extractLabel(el: HTMLElement): string {
    const aria = el.getAttribute("aria-label")?.trim();
    if (aria) return aria.slice(0, 60);
    const placeholder = el.getAttribute("placeholder")?.trim();
    if (placeholder) return placeholder.slice(0, 60);
    if (el.id) {
      const lbl = document.querySelector(`label[for="${CSS.escape(el.id)}"]`);
      if (lbl?.textContent?.trim()) return lbl.textContent.trim().slice(0, 60);
    }
    const text = (el.innerText || el.textContent || "").trim().replace(/\s+/g, " ");
    return text.slice(0, 60);
  }

  function sendToBackground(msg: Record<string, unknown>): void {
    try {
      chrome.runtime.sendMessage(msg).catch(() => {});
    } catch {
      // Extension context may be invalidated on reload
    }
  }

  // Send initial environment snapshot right after injection
  sendToBackground({
    type: "BB_ENV_SNAPSHOT",
    environment: captureEnvironment(),
  });

  // 1. Capture clicks
  document.addEventListener(
    "click",
    (ev) => {
      const target = ev.target as HTMLElement | null;
      if (!target) return;
      const interactive =
        (target.closest("button, a, [role='button'], input[type='submit'], input[type='button']") as HTMLElement | null) ||
        target;
      const label = redactTextLite(extractLabel(interactive));
      const selector = buildSelector(interactive);
      sendToBackground({
        type: "BB_STEP",
        step: {
          id: `st-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
          timestamp: new Date().toISOString(),
          kind: "click",
          summary: label
            ? `Clicou em "${label}" (\`${selector}\`)`
            : `Clicou em \`${selector}\``,
          target: selector,
          url: redactUrlLite(location.href),
          included: true,
        },
      });
    },
    true
  );

  // 2. Capture relevant inputs (NEVER persist password/email/sensitive values!)
  document.addEventListener(
    "change",
    (ev) => {
      const target = ev.target as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement | null;
      if (!target || !("value" in target)) return;
      const inputType = target instanceof HTMLInputElement ? target.type : target.tagName.toLowerCase();
      const label = extractLabel(target);
      const selector = buildSelector(target);
      const fieldMeta = {
        type: inputType,
        name: target.getAttribute("name") || undefined,
        id: target.id || undefined,
        autocomplete: target.getAttribute("autocomplete") || undefined,
        label: label || undefined,
      };

      const fieldName = redactTextLite(label || fieldMeta.name || fieldMeta.id || selector);
      const sensitive = isSensitiveField(fieldMeta);
      const summary = sensitive
        ? `Preencheu campo sensível "${fieldName}" (valor omitido)`
        : target.value.trim()
          ? `Preencheu "${fieldName}" com "${redactTextLite(target.value.trim()).slice(0, 48)}"`
          : `Alterou campo "${fieldName}"`;

      sendToBackground({
        type: "BB_STEP",
        step: {
          id: `st-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
          timestamp: new Date().toISOString(),
          kind: "input",
          summary,
          target: selector,
          url: redactUrlLite(location.href),
          included: true,
        },
      });
    },
    true
  );

  // 3. SPA route changes
  const emitNav = () => {
    const safeUrl = redactUrlLite(location.href);
    sendToBackground({
      type: "BB_STEP",
      step: {
        id: `st-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
        timestamp: new Date().toISOString(),
        kind: "navigate",
        summary: `Navegou para \`${safeUrl}\``,
        url: safeUrl,
        included: true,
      },
    });
  };
  window.addEventListener("popstate", emitNav);
  window.addEventListener("hashchange", emitNav);

  // 4. Bridge events from MAIN-world page hook
  window.addEventListener("message", (ev) => {
    if (ev.source !== window || !ev.data || ev.data.channel !== CHANNEL) return;
    const { kind, timestamp, payload } = ev.data as {
      kind: string;
      timestamp: string;
      payload: Record<string, unknown>;
    };

    if (kind === "app_meta") {
      sendToBackground({
        type: "BB_ENV_SNAPSHOT",
        environment: {
          app_version: typeof payload.appVersion === "string" ? payload.appVersion : undefined,
          commit_hash: typeof payload.commitHash === "string" ? payload.commitHash : undefined,
        },
      });
      return;
    }

    if (kind === "navigate") {
      emitNav();
      return;
    }

    if (kind === "network") {
      const safeUrl = redactUrlLite(String(payload.url || ""));
      const method = String(payload.method || "GET");
      const status = typeof payload.status === "number" ? payload.status : undefined;
      const durationMs = typeof payload.duration_ms === "number" ? payload.duration_ms : undefined;
      sendToBackground({
        type: "BB_LOG",
        log: {
          id: `log-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
          timestamp,
          kind: "network",
          level: "error",
          message: redactTextLite(String(payload.message || "Falha de rede")),
          network: {
            method,
            url: safeUrl,
            status,
            duration_ms: durationMs,
            headers: {},
          },
          included: true,
        },
      });
      return;
    }

    if (kind === "console" || kind === "exception" || kind === "unhandled_rejection") {
      sendToBackground({
        type: "BB_LOG",
        log: {
          id: `log-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
          timestamp,
          kind,
          level: payload.level === "warn" ? "warn" : "error",
          message: redactTextLite(String(payload.message || "")),
          stack: typeof payload.stack === "string" ? redactTextLite(payload.stack) : undefined,
          included: true,
        },
      });
    }
  });
})();
