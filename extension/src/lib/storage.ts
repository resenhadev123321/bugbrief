import type { BugSession, ExtensionSettings, RecorderState } from "../types";

const KEY_STATE = "bugbrief_recorder_state";
const KEY_SETTINGS = "bugbrief_settings";
const KEY_SESSIONS = "bugbrief_sessions";

export const DEFAULT_SETTINGS: ExtensionSettings = {
  defaultRepo: "",
  githubToken: "",
  discordWebhookUrl: "",
  serverUrl: "http://localhost:8787",
  serverToken: "",
  appVersionOverride: "",
  maxLogs: 50,
  autoScreenshotOnError: false,
};

export const DEFAULT_RECORDER_STATE: RecorderState = {
  activeSessionId: null,
  recordingTabId: null,
  status: "idle",
  autoScreenshotOnError: false,
};

export async function getRecorderState(): Promise<RecorderState> {
  const res = await chrome.storage.local.get(KEY_STATE);
  return { ...DEFAULT_RECORDER_STATE, ...(res[KEY_STATE] || {}) };
}

export async function setRecorderState(state: RecorderState): Promise<void> {
  await chrome.storage.local.set({ [KEY_STATE]: state });
}

export async function getSettings(): Promise<ExtensionSettings> {
  const res = await chrome.storage.local.get(KEY_SETTINGS);
  return { ...DEFAULT_SETTINGS, ...(res[KEY_SETTINGS] || {}) };
}

export async function saveSettings(
  partial: Partial<ExtensionSettings>
): Promise<ExtensionSettings> {
  const current = await getSettings();
  const next = { ...current, ...partial };
  await chrome.storage.local.set({ [KEY_SETTINGS]: next });
  return next;
}

export async function getAllSessions(): Promise<Record<string, BugSession>> {
  const res = await chrome.storage.local.get(KEY_SESSIONS);
  return (res[KEY_SESSIONS] as Record<string, BugSession>) || {};
}

export async function getSession(id: string): Promise<BugSession | null> {
  const all = await getAllSessions();
  return all[id] || null;
}

export async function saveSession(session: BugSession): Promise<void> {
  const all = await getAllSessions();
  all[session.id] = session;
  // Keep latest 15 sessions locally so chrome.storage.local never overflows
  const sortedIds = Object.values(all)
    .sort((a, b) => b.updated_at.localeCompare(a.updated_at))
    .map((s) => s.id);
  for (const staleId of sortedIds.slice(15)) {
    delete all[staleId];
  }
  await chrome.storage.local.set({ [KEY_SESSIONS]: all });
}

export async function deleteSession(id: string): Promise<void> {
  const all = await getAllSessions();
  delete all[id];
  await chrome.storage.local.set({ [KEY_SESSIONS]: all });
}

export async function getLatestSession(): Promise<BugSession | null> {
  const all = await getAllSessions();
  const items = Object.values(all).sort((a, b) =>
    b.updated_at.localeCompare(a.updated_at)
  );
  return items[0] || null;
}
