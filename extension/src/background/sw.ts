import { redactUrlLite } from "../lib/redact-lite";
import {
  deleteSession,
  getRecorderState,
  getSession,
  getSettings,
  saveSession,
  setRecorderState,
} from "../lib/storage";
import type { BugSession, Environment, LogEntry, Step } from "../types";

function nowIso(): string {
  return new Date().toISOString();
}

function newSession(id: string, url?: string, appVersionOverride?: string): BugSession {
  const now = nowIso();
  return {
    id,
    created_at: now,
    updated_at: now,
    status: "recording",
    title: "",
    description: "",
    expected_result: "",
    actual_result: "",
    environment: {
      url: url ? redactUrlLite(url) : undefined,
      app_version: appVersionOverride || undefined,
    },
    steps: [],
    logs: [],
    attachments: [],
    sections: {
      description: true,
      expected_actual: true,
      steps: true,
      environment: true,
      logs: true,
      evidence: true,
    },
    visibility: "local",
    access_policy: { allowed_emails: [] },
  };
}

async function updateBadge(status: "idle" | "recording" | "paused"): Promise<void> {
  if (status === "recording") {
    await chrome.action.setBadgeText({ text: "REC" });
    await chrome.action.setBadgeBackgroundColor({ color: "#dc2626" });
  } else if (status === "paused") {
    await chrome.action.setBadgeText({ text: "PAUS" });
    await chrome.action.setBadgeBackgroundColor({ color: "#d97706" });
  } else {
    await chrome.action.setBadgeText({ text: "" });
  }
}

async function injectCaptureScripts(tabId: number): Promise<void> {
  await chrome.scripting.executeScript({
    target: { tabId },
    files: ["hook.js"],
    world: "MAIN",
  });
  await chrome.scripting.executeScript({
    target: { tabId },
    files: ["content.js"],
    world: "ISOLATED",
  });
}

async function captureScreenshotForSession(session: BugSession, windowId?: number): Promise<boolean> {
  try {
    const dataUrl = await chrome.tabs.captureVisibleTab(windowId ?? chrome.windows.WINDOW_ID_CURRENT, {
      format: "png",
    });
    const now = nowIso();
    session.attachments.push({
      id: `shot-${Date.now().toString(36)}`,
      name: `screenshot-${session.attachments.length + 1}.png`,
      kind: "screenshot",
      mime_type: "image/png",
      size_bytes: Math.round((dataUrl.length * 3) / 4),
      content_preview: dataUrl,
      captured_at: now,
      included: true,
    });
    session.updated_at = now;
    await saveSession(session);
    return true;
  } catch {
    return false;
  }
}

// Track full-page URL navigations on the recorded tab using minimal `tabs` permission
chrome.tabs.onUpdated.addListener(async (tabId, changeInfo, tab) => {
  const state = await getRecorderState();
  if (state.status !== "recording" || state.recordingTabId !== tabId || !state.activeSessionId) {
    return;
  }
  if (changeInfo.url) {
    const session = await getSession(state.activeSessionId);
    if (!session) return;
    const safeUrl = redactUrlLite(changeInfo.url);
    session.steps.push({
      id: `nav-${Date.now().toString(36)}`,
      timestamp: nowIso(),
      kind: "navigate",
      summary: `Navegou para \`${safeUrl}\``,
      url: safeUrl,
      included: true,
    });
    session.environment.url = safeUrl;
    session.updated_at = nowIso();
    await saveSession(session);
  }
  if (changeInfo.status === "complete" && tab.url && !tab.url.startsWith("chrome://")) {
    // Attempt silent re-injection if same-origin / still permitted
    injectCaptureScripts(tabId).catch(() => {});
  }
});

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  (async () => {
    const state = await getRecorderState();
    const settings = await getSettings();

    switch (message.type) {
      case "BB_START": {
        const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
        if (!tab?.id || !tab.url || tab.url.startsWith("chrome://") || tab.url.startsWith("chrome-extension://")) {
          sendResponse({
            ok: false,
            error: "Abra uma página web (http/https) antes de iniciar a gravação.",
          });
          return;
        }
        const sessionId = `sess-${Date.now().toString(36)}`;
        const session = newSession(sessionId, tab.url, settings.appVersionOverride);
        session.steps.push({
          id: "st-init",
          timestamp: nowIso(),
          kind: "navigate",
          summary: `Iniciou gravação em \`${redactUrlLite(tab.url)}\``,
          url: redactUrlLite(tab.url),
          included: true,
        });
        await saveSession(session);
        await setRecorderState({
          activeSessionId: sessionId,
          recordingTabId: tab.id,
          status: "recording",
          autoScreenshotOnError: Boolean(message.autoScreenshotOnError),
        });
        await updateBadge("recording");

        try {
          await injectCaptureScripts(tab.id);
        } catch (err) {
          sendResponse({
            ok: false,
            error: `Não foi possível injetar captura nesta aba: ${String(err)}`,
          });
          return;
        }
        sendResponse({ ok: true, sessionId });
        return;
      }

      case "BB_PAUSE": {
        if (!state.activeSessionId) {
          sendResponse({ ok: false, error: "Nenhuma gravação ativa." });
          return;
        }
        await setRecorderState({ ...state, status: "paused" });
        const session = await getSession(state.activeSessionId);
        if (session) {
          session.status = "paused";
          session.updated_at = nowIso();
          await saveSession(session);
        }
        await updateBadge("paused");
        sendResponse({ ok: true });
        return;
      }

      case "BB_RESUME": {
        if (!state.activeSessionId) {
          sendResponse({ ok: false, error: "Nenhuma gravação pausada." });
          return;
        }
        await setRecorderState({ ...state, status: "recording" });
        const session = await getSession(state.activeSessionId);
        if (session) {
          session.status = "recording";
          session.updated_at = nowIso();
          await saveSession(session);
        }
        await updateBadge("recording");
        sendResponse({ ok: true });
        return;
      }

      case "BB_DISCARD": {
        if (state.activeSessionId) {
          await deleteSession(state.activeSessionId);
        }
        await setRecorderState({
          activeSessionId: null,
          recordingTabId: null,
          status: "idle",
          autoScreenshotOnError: state.autoScreenshotOnError,
        });
        await updateBadge("idle");
        sendResponse({ ok: true });
        return;
      }

      case "BB_SCREENSHOT": {
        if (!state.activeSessionId) {
          sendResponse({ ok: false, error: "Inicie uma gravação antes de capturar screenshot." });
          return;
        }
        const session = await getSession(state.activeSessionId);
        if (!session) {
          sendResponse({ ok: false, error: "Sessão não encontrada." });
          return;
        }
        const ok = await captureScreenshotForSession(session);
        sendResponse({ ok, error: ok ? undefined : "Não foi possível capturar screenshot da aba visível." });
        return;
      }

      case "BB_STOP_AND_REVIEW": {
        const sessionId = state.activeSessionId;
        if (!sessionId) {
          sendResponse({ ok: false, error: "Nenhuma sessão ativa." });
          return;
        }
        const session = await getSession(sessionId);
        if (session) {
          session.status = "stopped";
          session.updated_at = nowIso();
          await saveSession(session);
        }
        await setRecorderState({
          activeSessionId: null,
          recordingTabId: null,
          status: "idle",
          autoScreenshotOnError: state.autoScreenshotOnError,
        });
        await updateBadge("idle");
        const reviewUrl = chrome.runtime.getURL(`review.html?session=${encodeURIComponent(sessionId)}`);
        await chrome.tabs.create({ url: reviewUrl });
        sendResponse({ ok: true, sessionId, reviewUrl });
        return;
      }

      case "BB_ENV_SNAPSHOT": {
        if (state.status !== "recording" || !state.activeSessionId) return;
        if (sender.tab?.id && state.recordingTabId && sender.tab.id !== state.recordingTabId) return;
        const session = await getSession(state.activeSessionId);
        if (!session) return;
        const env = message.environment as Partial<Environment>;
        session.environment = {
          ...session.environment,
          ...Object.fromEntries(Object.entries(env).filter(([, v]) => Boolean(v))),
        };
        session.updated_at = nowIso();
        await saveSession(session);
        return;
      }

      case "BB_STEP": {
        if (state.status !== "recording" || !state.activeSessionId) return;
        if (sender.tab?.id && state.recordingTabId && sender.tab.id !== state.recordingTabId) return;
        const session = await getSession(state.activeSessionId);
        if (!session) return;
        session.steps.push(message.step as Step);
        if (session.steps.length > 200) {
          session.steps = session.steps.slice(-200);
        }
        session.updated_at = nowIso();
        await saveSession(session);
        return;
      }

      case "BB_LOG": {
        if (state.status !== "recording" || !state.activeSessionId) return;
        if (sender.tab?.id && state.recordingTabId && sender.tab.id !== state.recordingTabId) return;
        const session = await getSession(state.activeSessionId);
        if (!session) return;
        const log = message.log as LogEntry;
        session.logs.push(log);
        const maxLogs = settings.maxLogs || 50;
        if (session.logs.length > maxLogs) {
          session.logs = session.logs.slice(-maxLogs);
        }
        session.updated_at = nowIso();
        await saveSession(session);

        // Optional automatic screenshot on error (best-effort; never breaks recording)
        if (state.autoScreenshotOnError && log.level === "error" && session.attachments.length < 3) {
          await captureScreenshotForSession(session, sender.tab?.windowId);
        }
        return;
      }

      case "BB_GET_STATUS": {
        const session = state.activeSessionId ? await getSession(state.activeSessionId) : null;
        sendResponse({
          ok: true,
          state,
          counts: session
            ? {
                steps: session.steps.length,
                logs: session.logs.length,
                attachments: session.attachments.length,
              }
            : null,
        });
        return;
      }
    }
  })();

  return true; // keep async sendResponse channel open
});
