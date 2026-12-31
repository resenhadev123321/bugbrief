import type { BugSession, DiscordExport } from "../types";

export function downloadTextFile(filename: string, content: string, mime = "text/markdown;charset=utf-8"): void {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function createGitHubIssueViaApi(
  repo: string,
  token: string,
  title: string,
  body: string
): Promise<{ html_url: string; number: number }> {
  const res = await fetch(`https://api.github.com/repos/${repo}/issues`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${token}`,
      Accept: "application/vnd.github+json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ title, body, labels: ["bug"] }),
  });

  const data = await res.json();
  if (!res.ok) {
    throw new Error(data.message || `GitHub API retornou status ${res.status}`);
  }
  return { html_url: data.html_url, number: data.number };
}

export async function sendDiscordWebhook(
  webhookUrl: string,
  discord: DiscordExport,
  screenshotDataUrl?: string
): Promise<void> {
  const needsMultipart = Boolean(discord.attachment_content || screenshotDataUrl);

  if (!needsMultipart) {
    const res = await fetch(webhookUrl, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ content: discord.content }),
    });
    if (!res.ok) {
      throw new Error(`Discord webhook retornou status ${res.status}`);
    }
    return;
  }

  const form = new FormData();
  form.append("payload_json", JSON.stringify({ content: discord.content }));

  let fileIndex = 0;
  if (discord.attachment_content && discord.attachment_filename) {
    const mdBlob = new Blob([discord.attachment_content], {
      type: "text/markdown;charset=utf-8",
    });
    form.append(`files[${fileIndex++}]`, mdBlob, discord.attachment_filename);
  }

  if (screenshotDataUrl && screenshotDataUrl.startsWith("data:image/")) {
    const imgBlob = await (await fetch(screenshotDataUrl)).blob();
    form.append(`files[${fileIndex++}]`, imgBlob, "bugbrief-screenshot.png");
  }

  const res = await fetch(webhookUrl, {
    method: "POST",
    body: form,
  });
  if (!res.ok) {
    throw new Error(`Discord webhook retornou status ${res.status}`);
  }
}

export async function syncToBugBriefServer(
  serverUrl: string,
  apiToken: string,
  session: BugSession,
  videoFile?: File | null
): Promise<{ viewer_url: string; share_token?: string }> {
  if (session.visibility === "local") {
    throw new Error(
      "Sessão marcada como 'Somente local'. Altere para 'Privado' ou 'Público' antes de enviar."
    );
  }

  const base = serverUrl.replace(/\/+$/, "");
  const res = await fetch(`${base}/api/reports`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${apiToken}`,
    },
    body: JSON.stringify({
      session,
      visibility: session.visibility,
      allowed_emails: session.access_policy.allowed_emails,
    }),
  });

  const data = await res.json();
  if (!res.ok) {
    throw new Error(data.error || `Servidor retornou status ${res.status}`);
  }

  // Upload attached video if provided
  if (videoFile) {
    const form = new FormData();
    form.append("file", videoFile, videoFile.name);
    const up = await fetch(`${base}/api/reports/${data.id}/media`, {
      method: "POST",
      headers: { Authorization: `Bearer ${apiToken}` },
      body: form,
    });
    if (!up.ok) {
      throw new Error(`Relatório criado, mas falha ao enviar vídeo (status ${up.status}).`);
    }
  }

  // Upload included screenshot data URLs if any
  for (const att of session.attachments) {
    if (att.included && att.kind === "screenshot" && att.content_preview?.startsWith("data:image/")) {
      const blob = await (await fetch(att.content_preview)).blob();
      const form = new FormData();
      form.append("file", blob, att.name || "screenshot.png");
      await fetch(`${base}/api/reports/${data.id}/media`, {
        method: "POST",
        headers: { Authorization: `Bearer ${apiToken}` },
        body: form,
      });
    }
  }

  return { viewer_url: data.viewer_url, share_token: data.share_token };
}
