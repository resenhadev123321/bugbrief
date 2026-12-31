import {
  createGitHubIssueViaApi,
  downloadTextFile,
  sendDiscordWebhook,
  syncToBugBriefServer,
} from "../lib/export";
import { renderSafeMarkdownPreview } from "../lib/preview";
import {
  getLatestSession,
  getSession,
  getSettings,
  saveSession,
  saveSettings,
} from "../lib/storage";
import { BugBriefWasm } from "../lib/wasm";
import type { BugSession, DiscordExport, Visibility } from "../types";

let wasm!: BugBriefWasm;
let session!: BugSession;
let manualMarkdownOverride: string | null = null;
let latestDiscord: DiscordExport | null = null;

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

function showToast(message: string, isError = false): void {
  const toast = el<HTMLDivElement>("toast");
  toast.textContent = message;
  toast.style.color = isError ? "#ff8a8a" : "#71fa4c";
}

function getEffectiveMarkdown(): string {
  return manualMarkdownOverride ?? wasm.renderMarkdown(session);
}

function rerenderOutputs(): void {
  const md = getEffectiveMarkdown();
  const previewBox = el<HTMLDivElement>("preview-box");
  previewBox.innerHTML = renderSafeMarkdownPreview(md);

  const mdEditor = el<HTMLTextAreaElement>("md-editor");
  if (manualMarkdownOverride === null) {
    mdEditor.value = md;
  }

  latestDiscord = wasm.renderDiscord(session);
  const counter = el<HTMLSpanElement>("discord-counter");
  counter.textContent = `${latestDiscord.char_count} / 2000${latestDiscord.truncated ? " (truncado + .md)" : ""}`;
  el<HTMLButtonElement>("btn-discord-md").classList.toggle("hidden", !latestDiscord.truncated);
}

function renderLists(): void {
  el("steps-count").textContent = String(session.steps.length);
  const stepsList = el("steps-list");
  stepsList.textContent = "";
  if (session.steps.length === 0) {
    stepsList.textContent = "Nenhum passo capturado.";
  } else {
    session.steps.forEach((step) => {
      const row = document.createElement("label");
      row.className = "item-row";
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = step.included;
      cb.addEventListener("change", () => {
        step.included = cb.checked;
        manualMarkdownOverride = null;
        persistAndRender();
      });
      const span = document.createElement("span");
      span.textContent = step.summary;
      row.append(cb, span);
      stepsList.appendChild(row);
    });
  }

  el("logs-count").textContent = String(session.logs.length);
  const logsList = el("logs-list");
  logsList.textContent = "";
  if (session.logs.length === 0) {
    logsList.textContent = "Nenhum erro ou log capturado.";
  } else {
    session.logs.forEach((log) => {
      const row = document.createElement("label");
      row.className = "item-row";
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = log.included;
      cb.addEventListener("change", () => {
        log.included = cb.checked;
        manualMarkdownOverride = null;
        persistAndRender();
      });
      const code = document.createElement("code");
      const net = log.network ? `${log.network.method} ${log.network.url} -> ${log.network.status ?? "ERR"} ` : "";
      code.textContent = `[${log.level.toUpperCase()}] [${log.kind}] ${net}${log.message}`;
      row.append(cb, code);
      logsList.appendChild(row);
    });
  }

  const evList = el("evidence-list");
  evList.textContent = "";
  if (session.attachments.length === 0) {
    evList.textContent = "Nenhum screenshot capturado nesta sessão.";
  } else {
    session.attachments.forEach((att) => {
      const card = document.createElement("div");
      card.className = "evidence-card";
      if (att.content_preview?.startsWith("data:image/")) {
        const img = document.createElement("img");
        img.src = att.content_preview;
        img.alt = att.name;
        card.appendChild(img);
      }
      const row = document.createElement("div");
      row.style.display = "flex";
      row.style.justifyContent = "space-between";
      row.style.alignItems = "center";
      row.style.gap = "6px";

      const lbl = document.createElement("label");
      lbl.style.margin = "0";
      lbl.style.display = "flex";
      lbl.style.alignItems = "center";
      lbl.style.gap = "5px";
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.style.width = "auto";
      cb.checked = att.included;
      cb.addEventListener("change", () => {
        att.included = cb.checked;
        manualMarkdownOverride = null;
        persistAndRender();
      });
      lbl.append(cb, document.createTextNode(att.name));
      row.appendChild(lbl);

      if (att.content_preview?.startsWith("data:image/")) {
        const dl = document.createElement("a");
        dl.href = att.content_preview;
        dl.download = att.name;
        dl.textContent = "Baixar";
        dl.style.color = "#71fa4c";
        dl.style.fontSize = "12px";
        row.appendChild(dl);
      }

      card.appendChild(row);
      evList.appendChild(card);
    });
  }
}

async function persistAndRender(): Promise<void> {
  session.updated_at = new Date().toISOString();
  await saveSession(session);
  rerenderOutputs();
}

function bindInputs(): void {
  const bindText = (id: string, setter: (v: string) => void) => {
    const input = el<HTMLInputElement | HTMLTextAreaElement>(id);
    input.addEventListener("input", () => {
      setter(input.value);
      manualMarkdownOverride = null;
      persistAndRender();
    });
  };

  bindText("f-title", (v) => (session.title = v));
  bindText("f-desc", (v) => (session.description = v));
  bindText("f-expected", (v) => (session.expected_result = v));
  bindText("f-actual", (v) => (session.actual_result = v));
  bindText("f-app-version", (v) => (session.environment.app_version = v || undefined));
  bindText("f-commit", (v) => (session.environment.commit_hash = v || undefined));

  const bindToggle = (id: string, key: keyof BugSession["sections"]) => {
    const cb = el<HTMLInputElement>(id);
    cb.checked = session.sections[key];
    cb.addEventListener("change", () => {
      session.sections[key] = cb.checked;
      manualMarkdownOverride = null;
      persistAndRender();
    });
  };

  bindToggle("t-desc", "description");
  bindToggle("t-ea", "expected_actual");
  bindToggle("t-steps", "steps");
  bindToggle("t-env", "environment");
  bindToggle("t-logs", "logs");
  bindToggle("t-ev", "evidence");

  // Preview / Markdown tabs
  const tabPreview = el("tab-preview");
  const tabMarkdown = el("tab-markdown");
  const previewBox = el("preview-box");
  const mdEditor = el<HTMLTextAreaElement>("md-editor");

  tabPreview.addEventListener("click", () => {
    tabPreview.classList.add("active");
    tabMarkdown.classList.remove("active");
    previewBox.classList.remove("hidden");
    mdEditor.classList.add("hidden");
    rerenderOutputs();
  });

  tabMarkdown.addEventListener("click", () => {
    tabMarkdown.classList.add("active");
    tabPreview.classList.remove("active");
    mdEditor.classList.remove("hidden");
    previewBox.classList.add("hidden");
  });

  mdEditor.addEventListener("input", () => {
    manualMarkdownOverride = mdEditor.value;
    previewBox.innerHTML = renderSafeMarkdownPreview(mdEditor.value);
  });

  // Visibility selector
  const visSelect = el<HTMLSelectElement>("f-visibility");
  visSelect.value = session.visibility;
  el("allowed-wrap").classList.toggle("hidden", session.visibility !== "private");
  visSelect.addEventListener("change", () => {
    session.visibility = visSelect.value as Visibility;
    el("allowed-wrap").classList.toggle("hidden", session.visibility !== "private");
    persistAndRender();
  });

  const allowedInput = el<HTMLInputElement>("f-allowed");
  allowedInput.value = session.access_policy.allowed_emails.join(", ");
  allowedInput.addEventListener("input", () => {
    session.access_policy.allowed_emails = allowedInput.value
      .split(",")
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean);
    persistAndRender();
  });
}

async function openGitHubIssueUrl(): Promise<void> {
  const repo = el<HTMLInputElement>("cfg-repo").value.trim();
  if (!repo) {
    showToast("Informe o repositório GitHub (ex.: owner/repo).", true);
    el<HTMLInputElement>("cfg-repo").focus();
    return;
  }
  await saveSettings({ defaultRepo: repo });
  try {
    const exported = wasm.renderGitHub(session, repo);
    if (exported.url_truncated) {
      await navigator.clipboard.writeText(exported.body).catch(() => {});
      showToast("Corpo longo demais para URL: Markdown completo copiado para o clipboard e nova issue aberta!");
    } else {
      showToast("Abrindo nova issue no GitHub...");
    }
    await chrome.tabs.create({ url: exported.issue_url });
  } catch (err) {
    showToast(String(err), true);
  }
}

async function init(): Promise<void> {
  wasm = await BugBriefWasm.loadInExtension();
  const params = new URLSearchParams(location.search);
  const requestedId = params.get("session");
  const loaded = requestedId ? await getSession(requestedId) : await getLatestSession();

  if (!loaded) {
    el("session-badge").textContent = "Sem sessão";
    showToast("Nenhuma sessão gravada encontrada. Inicie uma gravação pelo ícone do BugBrief.", true);
    return;
  }

  // Run full Rust/WASM redaction pass on load
  session = wasm.redactSession(loaded);
  el("session-badge").textContent = session.id;

  el<HTMLInputElement>("f-title").value = session.title;
  el<HTMLTextAreaElement>("f-desc").value = session.description;
  el<HTMLTextAreaElement>("f-expected").value = session.expected_result;
  el<HTMLTextAreaElement>("f-actual").value = session.actual_result;
  el<HTMLInputElement>("f-app-version").value = session.environment.app_version || "";
  el<HTMLInputElement>("f-commit").value = session.environment.commit_hash || "";

  const settings = await getSettings();
  el<HTMLInputElement>("cfg-repo").value = settings.defaultRepo;
  el<HTMLInputElement>("cfg-gh-token").value = settings.githubToken;
  el<HTMLInputElement>("cfg-discord-webhook").value = settings.discordWebhookUrl;
  el<HTMLInputElement>("cfg-server-url").value = settings.serverUrl;
  el<HTMLInputElement>("cfg-server-token").value = settings.serverToken;

  bindInputs();
  renderLists();
  rerenderOutputs();

  // Export buttons
  el("btn-copy-md").addEventListener("click", async () => {
    await navigator.clipboard.writeText(getEffectiveMarkdown());
    showToast("Markdown copiado para a área de transferência!");
  });

  el("btn-download-json").addEventListener("click", () => {
    const clean = wasm.redactSession(session);
    downloadTextFile(`${clean.id}.json`, JSON.stringify(clean, null, 2), "application/json;charset=utf-8");
    showToast("JSON da sessão baixado (compatível com `bugbrief export --from-json`).");
  });

  el("btn-github-url").addEventListener("click", openGitHubIssueUrl);
  el("btn-gh-open").addEventListener("click", openGitHubIssueUrl);

  el("btn-gh-api").addEventListener("click", async () => {
    const repo = el<HTMLInputElement>("cfg-repo").value.trim();
    const token = el<HTMLInputElement>("cfg-gh-token").value.trim();
    if (!repo || !token) {
      showToast("Informe repositório e token GitHub para criar via API REST.", true);
      return;
    }
    await saveSettings({ defaultRepo: repo, githubToken: token });
    try {
      const gh = wasm.renderGitHub(session, repo);
      const created = await createGitHubIssueViaApi(gh.repo, token, gh.title, gh.body);
      showToast(`Issue #${created.number} criada: ${created.html_url}`);
      await chrome.tabs.create({ url: created.html_url });
    } catch (err) {
      showToast(`Erro na API GitHub: ${String(err)}`, true);
    }
  });

  el("btn-discord-copy").addEventListener("click", async () => {
    const d = latestDiscord || wasm.renderDiscord(session);
    await navigator.clipboard.writeText(d.content);
    showToast(
      d.truncated
        ? `Mensagem Discord copiada (${d.char_count}/2000 chars). Clique em "Baixar anexo .md" para o relatório completo.`
        : `Mensagem Discord copiada (${d.char_count}/2000 chars)!`
    );
  });

  el("btn-discord-md").addEventListener("click", () => {
    const d = latestDiscord || wasm.renderDiscord(session);
    if (d.attachment_filename && d.attachment_content) {
      downloadTextFile(d.attachment_filename, d.attachment_content);
      showToast(`Anexo ${d.attachment_filename} baixado.`);
    }
  });

  el("btn-discord-send").addEventListener("click", async () => {
    const webhook = el<HTMLInputElement>("cfg-discord-webhook").value.trim();
    if (!webhook) {
      showToast("Informe a URL do Webhook do Discord.", true);
      return;
    }
    await saveSettings({ discordWebhookUrl: webhook });
    try {
      const d = latestDiscord || wasm.renderDiscord(session);
      const firstShot = session.attachments.find(
        (a) => a.included && a.kind === "screenshot" && a.content_preview?.startsWith("data:image/")
      )?.content_preview;
      await sendDiscordWebhook(webhook, d, firstShot);
      showToast(
        d.truncated
          ? `Enviado para o Discord (${d.char_count} chars + anexo ${d.attachment_filename})!`
          : `Enviado para o Discord (${d.char_count} chars)!`
      );
    } catch (err) {
      showToast(`Erro ao enviar webhook Discord: ${String(err)}`, true);
    }
  });

  el("btn-server-sync").addEventListener("click", async () => {
    const serverUrl = el<HTMLInputElement>("cfg-server-url").value.trim();
    const token = el<HTMLInputElement>("cfg-server-token").value.trim();
    if (!serverUrl || !token) {
      showToast("Informe a URL do servidor BugBrief e o Bearer token da sua conta.", true);
      return;
    }
    await saveSettings({ serverUrl, serverToken: token });
    const videoInput = el<HTMLInputElement>("f-video");
    const videoFile = videoInput.files?.[0] || null;
    try {
      showToast("Enviando relatório e mídias para o servidor BugBrief (Neon)...");
      const clean = wasm.redactSession(session);
      const res = await syncToBugBriefServer(serverUrl, token, clean, videoFile);
      const finalUrl = res.share_token ? `${res.viewer_url}?invite=${res.share_token}` : res.viewer_url;
      session.remote_report_url = res.viewer_url;
      await persistAndRender();
      showToast(`Sincronizado com sucesso!\nLink: ${finalUrl}`);
    } catch (err) {
      showToast(`Erro ao sincronizar: ${String(err)}`, true);
    }
  });
}

init();
