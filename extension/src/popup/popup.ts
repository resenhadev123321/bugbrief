import { getLatestSession, getSettings, saveSettings } from "../lib/storage";

const statusPill = document.getElementById("status-pill")!;
const viewIdle = document.getElementById("view-idle")!;
const viewActive = document.getElementById("view-active")!;
const autoShot = document.getElementById("auto-shot") as HTMLInputElement;
const btnStart = document.getElementById("btn-start")!;
const btnLastReview = document.getElementById("btn-last-review")!;
const btnPause = document.getElementById("btn-pause")!;
const btnResume = document.getElementById("btn-resume")!;
const btnShot = document.getElementById("btn-shot")!;
const btnStop = document.getElementById("btn-stop")!;
const btnDiscard = document.getElementById("btn-discard")!;
const msg = document.getElementById("msg")!;

async function refresh(): Promise<void> {
  const settings = await getSettings();
  autoShot.checked = settings.autoScreenshotOnError;

  const resp = await chrome.runtime.sendMessage({ type: "BB_GET_STATUS" });
  const status: "idle" | "recording" | "paused" = resp?.state?.status || "idle";

  statusPill.className = "pill";
  if (status === "recording") {
    statusPill.textContent = "Gravando";
    statusPill.classList.add("rec");
  } else if (status === "paused") {
    statusPill.textContent = "Pausado";
    statusPill.classList.add("paused");
  } else {
    statusPill.textContent = "Pronto";
  }

  const isActive = status !== "idle";
  viewIdle.classList.toggle("hidden", isActive);
  viewActive.classList.toggle("hidden", !isActive);

  if (isActive && resp.counts) {
    document.getElementById("m-steps")!.textContent = String(resp.counts.steps);
    document.getElementById("m-logs")!.textContent = String(resp.counts.logs);
    document.getElementById("m-shots")!.textContent = String(resp.counts.attachments);
    btnPause.classList.toggle("hidden", status === "paused");
    btnResume.classList.toggle("hidden", status !== "paused");
  } else {
    const latest = await getLatestSession();
    btnLastReview.classList.toggle("hidden", !latest);
  }
}

btnStart.addEventListener("click", async () => {
  msg.textContent = "";
  await saveSettings({ autoScreenshotOnError: autoShot.checked });
  const resp = await chrome.runtime.sendMessage({
    type: "BB_START",
    autoScreenshotOnError: autoShot.checked,
  });
  if (!resp?.ok) {
    msg.textContent = resp?.error || "Erro ao iniciar gravação.";
    return;
  }
  window.close(); // Fecha popup imediatamente para o usuário reproduzir o bug sem atrito
});

btnPause.addEventListener("click", async () => {
  await chrome.runtime.sendMessage({ type: "BB_PAUSE" });
  await refresh();
});

btnResume.addEventListener("click", async () => {
  await chrome.runtime.sendMessage({ type: "BB_RESUME" });
  await refresh();
});

btnShot.addEventListener("click", async () => {
  msg.textContent = "";
  const resp = await chrome.runtime.sendMessage({ type: "BB_SCREENSHOT" });
  msg.textContent = resp?.ok ? "Screenshot anexado!" : (resp?.error || "Falha no screenshot.");
  msg.style.color = resp?.ok ? "#86efac" : "#fca5a5";
  await refresh();
});

btnStop.addEventListener("click", async () => {
  const resp = await chrome.runtime.sendMessage({ type: "BB_STOP_AND_REVIEW" });
  if (!resp?.ok) {
    msg.textContent = resp?.error || "Erro ao finalizar gravação.";
    return;
  }
  window.close();
});

btnDiscard.addEventListener("click", async () => {
  await chrome.runtime.sendMessage({ type: "BB_DISCARD" });
  await refresh();
});

btnLastReview.addEventListener("click", async () => {
  const latest = await getLatestSession();
  if (!latest) return;
  const url = chrome.runtime.getURL(`review.html?session=${encodeURIComponent(latest.id)}`);
  await chrome.tabs.create({ url });
  window.close();
});

refresh();
