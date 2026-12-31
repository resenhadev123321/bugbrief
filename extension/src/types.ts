export type SessionStatus = "recording" | "paused" | "stopped";
export type Visibility = "local" | "private" | "public";
export type StepKind = "click" | "navigate" | "input" | "note" | "error";
export type LogKind =
  | "console"
  | "exception"
  | "unhandled_rejection"
  | "network"
  | "attached_log";
export type LogLevel = "debug" | "info" | "warn" | "error";
export type AttachmentKind = "screenshot" | "video" | "log_file" | "file";

export interface AccessPolicy {
  allowed_emails: string[];
  share_token?: string;
}

export interface Environment {
  browser?: string;
  os?: string;
  viewport?: string;
  url?: string;
  user_agent?: string;
  language?: string;
  app_version?: string;
  commit_hash?: string;
  runtime?: string;
}

export interface Step {
  id: string;
  timestamp: string;
  kind: StepKind;
  summary: string;
  target?: string;
  url?: string;
  included: boolean;
}

export interface NetworkInfo {
  method: string;
  url: string;
  status?: number;
  duration_ms?: number;
  headers?: Record<string, string>;
}

export interface LogEntry {
  id: string;
  timestamp: string;
  kind: LogKind;
  level: LogLevel;
  message: string;
  stack?: string;
  network?: NetworkInfo;
  included: boolean;
}

export interface Attachment {
  id: string;
  name: string;
  kind: AttachmentKind;
  mime_type: string;
  size_bytes?: number;
  local_path?: string;
  remote_url?: string;
  content_preview?: string;
  captured_at?: string;
  included: boolean;
}

export interface SectionToggles {
  description: boolean;
  expected_actual: boolean;
  steps: boolean;
  environment: boolean;
  logs: boolean;
  evidence: boolean;
}

export interface BugSession {
  id: string;
  created_at: string;
  updated_at: string;
  status: SessionStatus;
  title: string;
  description: string;
  expected_result: string;
  actual_result: string;
  environment: Environment;
  steps: Step[];
  logs: LogEntry[];
  attachments: Attachment[];
  sections: SectionToggles;
  visibility: Visibility;
  access_policy: AccessPolicy;
  remote_report_url?: string;
}

export interface RawStepInput {
  id: string;
  timestamp: string;
  kind: StepKind;
  label?: string;
  selector?: string;
  url?: string;
  input_type?: string;
  input_name?: string;
  input_id?: string;
  autocomplete?: string;
  value?: string;
  text?: string;
}

export interface GitHubExport {
  repo: string;
  title: string;
  body: string;
  issue_url: string;
  url_truncated: boolean;
}

export interface DiscordExport {
  content: string;
  char_count: number;
  truncated: boolean;
  attachment_filename?: string;
  attachment_content?: string;
}

export interface ExtensionSettings {
  defaultRepo: string;
  githubToken: string;
  discordWebhookUrl: string;
  serverUrl: string;
  serverToken: string;
  appVersionOverride: string;
  maxLogs: number;
  autoScreenshotOnError: boolean;
}

export interface RecorderState {
  activeSessionId: string | null;
  recordingTabId: number | null;
  status: "idle" | "recording" | "paused";
  autoScreenshotOnError: boolean;
}
