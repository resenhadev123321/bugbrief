//! Modern BugBrief Web UI — Black (`#0c0e10`) & Neon Green (`#71fa4c`) design system.
//!
//! Serves:
//! - `/app` (and `/`) — PC AppImage, Android APK & PWA dashboard (offline local + Neon sync)
//! - `/explorar` — public searchable gallery of `visibility = 'public'` bug reports
//! - `/r/:id` — report & video viewer with community comments (video timestamps + solutions)

use crate::i18n::{I18N_CSS, I18N_SCRIPT};
use crate::icons::COOLICONS_SPRITE;

pub fn logo_192_png() -> &'static [u8] {
    include_bytes!("../assets/logo-192.png")
}

pub fn logo_512_png() -> &'static [u8] {
    include_bytes!("../assets/logo-512.png")
}

pub fn manifest_json() -> &'static str {
    r##"{
  "name": "BugBrief — Relatórios de Bug com Vídeo",
  "short_name": "BugBrief",
  "description": "Grave vídeos de bugs, explique o problema, mantenha local no app ou envie para seu servidor privado.",
  "start_url": "/app",
  "display": "standalone",
  "background_color": "#0c0e10",
  "theme_color": "#0c0e10",
  "lang": "pt-BR",
  "icons": [
    {
      "src": "/logo-192.png",
      "sizes": "192x192",
      "type": "image/png",
      "purpose": "any maskable"
    },
    {
      "src": "/logo-512.png",
      "sizes": "512x512",
      "type": "image/png",
      "purpose": "any maskable"
    }
  ]
}"##
}

pub fn service_worker_js() -> &'static str {
    r#"
const CACHE = 'bugbrief-pwa-v13';
self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(['/app', '/explorar', '/manifest.webmanifest', '/logo-192.png'])));
  self.skipWaiting();
});
self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.filter((k) => k.startsWith("bugbrief-pwa-") && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});
self.addEventListener('fetch', (e) => {
  if (e.request.method !== 'GET' || e.request.url.includes('/api/')) return;
  e.respondWith(fetch(e.request).catch(() => caches.match(e.request)));
});
"#
}

// The same assets ship directly in the offline Android WebView.
const SHARED_CSS: &str = include_str!("../../../android/assets/ui/base.css");
const LANDSCAPE: &str = include_str!("../../../android/assets/ui/landscape.js");
const WORKSPACE_CSS: &str = include_str!("../assets/workspace.css");

const FEEDBACK: &str = include_str!("../../../android/assets/ui/feedback.js");
const AUTH_FLOW: &str = include_str!("../assets/auth-flow.js");
const AI_CHAT: &str = include_str!("../assets/ai-chat.js");
const AI_CSS: &str = include_str!("../assets/ai-chat.css");
const FEEDBACK_CSS: &str = include_str!("../../../android/assets/ui/feedback.css");

pub fn not_found_html() -> String {
    format!(r##"<!doctype html>
<html lang="pt-BR"><head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>404 — BugBrief</title>
  <link rel="icon" href="/logo-192.png" />
  <style>{SHARED_CSS}
    body {{ display:grid; min-height:100vh; place-items:center; padding:20px; }}
    main {{ width:min(880px,100%); min-width:0; text-align:center; }}
    .lost {{ position:relative; isolation:isolate; overflow:hidden; border-radius:22px;
      border:1px solid var(--border); margin-bottom:30px; min-height:180px; }}
    .lost strong {{ display:block; position:relative; z-index:1; text-align:left; padding:24px 6%;
      font:900 clamp(64px,13vw,132px)/1.2 monospace; color:var(--green); }}
    h1 {{ font-size:clamp(24px,4vw,34px); letter-spacing:-.035em; }}
    p {{ color:var(--muted); line-height:1.6; }}
    nav {{ margin-top:26px; display:flex; flex-wrap:wrap; gap:12px; justify-content:center; }}
  </style>
</head>
<body><main>
  <div class="lost hero"><strong>404</strong></div>
  <h1>Você saiu da trilha</h1>
  <p>Esta página não existe ou mudou de endereço.</p>
  <nav><a class="btn btn-primary" href="/app">Voltar ao BugBrief</a>
       <a class="btn btn-ghost" href="/explorar">Explorar a comunidade</a></nav>
</main><script>{LANDSCAPE}</script></body></html>"##)
}

pub fn viewer_html(report_id: &str) -> String {
    format!(
        r##"<!doctype html>
<html lang="pt-BR">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="theme-color" content="#0c0e10" />
  <link rel="icon" type="image/png" href="/logo-192.png" />
  <title>BugBrief — Relatório</title>
  <style>
    {SHARED_CSS}
    {FEEDBACK_CSS}
    {AI_CSS}
    {I18N_CSS}
    #report-status:empty {{ display:none; }}
    #report-status.hero .bb-state {{ background:transparent; border:0; align-items:flex-start; text-align:left; padding:0; min-height:120px; }}
    #report-status.hero .bb-state svg {{ display:none; }}
    #report-status.hero strong {{ font-size:clamp(20px,3vw,28px); max-width:60%; }}
    .wrap {{ max-width: 980px; margin: 0 auto; padding: 20px 16px 64px; }}
    .topbar {{
      display: flex; justify-content: space-between; align-items: center;
      gap: 12px; flex-wrap: wrap; margin-bottom: 20px;
      padding-bottom: 14px; border-bottom: 1px solid var(--border);
    }}
    .brand {{ display: flex; align-items: center; gap: 10px; }}
    .logo {{ width: 36px; height: 36px; border-radius: 8px; object-fit: cover; }}
    .title {{ font-size: 1.5rem; font-weight: 800; margin: 0 0 8px; color: var(--text); letter-spacing: -0.02em; }}
    .section-head {{ display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 12px; }}
    .section-title {{ font-size: 0.96rem; font-weight: 700; color: var(--green); margin: 0; display: flex; align-items: center; gap: 8px; }}
    .ea-grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr)); gap: 12px; margin-top: 14px; }}
    .ea-box {{ background: var(--input); border: 1px solid var(--border); border-radius: 10px; padding: 12px; font-size: 13.5px; }}
    .ea-box strong {{ display: block; font-size: 11.5px; text-transform: uppercase; letter-spacing: .04em; color: var(--green); margin-bottom: 4px; }}
    table {{ width: 100%; border-collapse: collapse; font-size: 13.5px; }}
    th, td {{ text-align: left; padding: 9px 10px; border-bottom: 1px solid var(--border); word-break: break-word; }}
    td:first-child {{ color: var(--green); font-weight: 600; width: 150px; }}
    ol {{ margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 8px; }}
    ol li {{ color: var(--text-soft); font-size: 14px; }}
    .stack {{ display: flex; flex-direction: column; gap: 16px; }}

    /* Community comments */
    .comment-list {{ display: flex; flex-direction: column; gap: 10px; margin-top: 14px; }}
    .comment-item {{
      background: var(--input);
      border: 1px solid var(--border);
      border-radius: 12px;
      padding: 13px 14px;
    }}
    .comment-item.solution {{
      border-color: var(--green);
      background: linear-gradient(180deg, rgba(113, 250, 76, 0.09), rgba(7, 11, 7, 0.96));
    }}
    .comment-head {{
      display: flex; justify-content: space-between; align-items: center;
      gap: 8px; flex-wrap: wrap; margin-bottom: 8px;
    }}
    .comment-author {{ font-weight: 700; font-size: 13.5px; color: var(--text); }}
    .comment-date {{ font-size: 11.5px; color: var(--muted); }}
    .comment-body {{ margin: 0; font-size: 14px; color: var(--text-soft); white-space: pre-wrap; line-height: 1.55; word-break: break-word; }}
    .comment-actions {{ display: flex; gap: 8px; flex-wrap: wrap; margin-top: 10px; }}
    .ts-pill {{
      display: inline-flex; align-items: center; gap: 5px;
      background: var(--green-dim); color: var(--green);
      border: 1px solid var(--border-strong); border-radius: 999px;
      padding: 3px 9px; font-size: 11.5px; font-weight: 700;
      cursor: pointer; font-family: ui-monospace, monospace;
    }}
    .ts-pill:hover {{ background: var(--green); color: #0c0e10; }}
    .comment-form {{
      background: var(--input);
      border: 1px solid var(--border);
      border-radius: 12px;
      padding: 14px;
    }}
    .pin-row {{
      display: flex; align-items: center; justify-content: space-between;
      gap: 10px; flex-wrap: wrap; margin-top: 10px;
    }}
    .pin-check {{
      display: inline-flex; align-items: center; gap: 8px;
      font-size: 13px; color: var(--text-soft); cursor: pointer;
    }}
    .pin-check input {{ width: auto; accent-color: var(--green); }}
  </style>
</head>
<body>
  {COOLICONS_SPRITE}
  <script>{FEEDBACK}</script>
  <script>{AUTH_FLOW}</script>
  <script>{AI_CHAT}</script>
  <div class="wrap">
    <header class="topbar">
      <div class="brand">
        <a href="/app" style="display:flex;align-items:center;gap:10px;text-decoration:none;">
          <img src="/logo-192.png" alt="BugBrief" class="logo" />
          <strong style="font-size:1.05rem;color:var(--green);">BugBrief</strong>
        </a>
        <span id="vis-badge" class="badge"><span class="badge-dot"></span>Carregando</span>
        <span id="solved-badge" class="badge badge-solid hidden"><svg class="ico ico-sm"><use href="#ci-check-big"/></svg> Resolvido</span>
      </div>
      <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center;">
        <span data-lang-picker></span>
        <a href="/explorar" class="btn btn-ghost btn-sm"><svg class="ico ico-sm"><use href="#ci-globe"/></svg> <span data-i18n="v_explore">Explorar bugs</span></a>
        <a href="/app" class="btn btn-ghost btn-sm"><svg class="ico ico-sm"><use href="#ci-arrow-left-md"/></svg> <span data-i18n="v_back">Voltar ao App</span></a>
        <button id="copy-md" class="btn btn-primary btn-sm hidden"><svg class="ico ico-sm"><use href="#ci-copy"/></svg> <span data-i18n="v_copy_md">Copiar Markdown</span></button>
        <button id="delete-report" class="btn btn-danger btn-sm hidden"><span>Excluir relatório</span></button>
      </div>
    </header>

    <div id="report-status" class="stack"></div>
    <section id="gate" class="card hidden" style="max-width:440px;margin:48px auto;">
      <h2 class="section-title" style="margin-bottom:8px;" data-i18n="v_gate_title">Acesso restrito</h2>
      <p style="color:var(--muted);font-size:14px;margin:0 0 18px;" data-i18n="v_gate_desc">
        Este relatório é privado. Entre com uma conta autorizada pelo criador para assistir ao vídeo e comentar.
      </p>
      <form id="login-form">
        <div class="field">
          <label class="label" for="email" data-i18n="lbl_email">E-mail autorizado</label>
          <input id="email" type="email" placeholder="voce@empresa.com" required />
        </div>
        <div class="field">
          <label class="label" for="password" data-i18n="lbl_pass">Senha</label>
          <input id="password" type="password" placeholder="••••••••" required />
        </div>
        <button type="submit" class="btn btn-primary" style="width:100%;" data-i18n="v_gate_btn">Entrar e visualizar</button>
      </form>
      <p id="gate-error" style="color:var(--danger);font-size:13px;margin:12px 0 0;"></p>
    </section>

    <main id="content" class="stack hidden">
      <div class="card report-head">
        <h1 id="title" class="title"></h1>
        <p id="desc" style="white-space:pre-wrap;color:var(--text-soft);margin:0;line-height:1.6;"></p>
        <div id="expected-actual" class="ea-grid"></div>
      </div>

      <div id="media-card" class="card hidden">
        <div class="section-head">
          <h2 class="section-title" data-i18n="v_media_title">Evidências em vídeo / imagem</h2>
          <span style="font-size:12px;color:var(--muted);" data-i18n="v_media_hint">Clique no tempo de um comentário abaixo para pular no vídeo</span>
        </div>
        <div id="media-list" class="stack"></div>
      </div>

      <div id="steps-card" class="card hidden">
        <h2 class="section-title" style="margin-bottom:10px;" data-i18n="v_steps_title">Passos para reproduzir</h2>
        <ol id="steps-list"></ol>
      </div>

      <div id="env-card" class="card hidden">
        <h2 class="section-title" style="margin-bottom:10px;" data-i18n="v_env_title">Ambiente</h2>
        <table><tbody id="env-body"></tbody></table>
      </div>

      <div id="logs-card" class="card hidden">
        <h2 class="section-title" style="margin-bottom:10px;" data-i18n="v_logs_title">Logs (com redaction)</h2>
        <pre id="logs-pre"></pre>
      </div>

      <!-- COMENTÁRIOS DA COMUNIDADE -->
      <section id="comments-card" class="card">
        <div class="section-head">
          <h2 class="section-title" data-i18n="v_comments_title">Comunidade &amp; ajuda</h2>
          <span id="comments-count" class="badge">0 comentários</span>
        </div>

        <div id="comment-auth-box" class="comment-form hidden">
          <p style="margin:0 0 10px;font-size:13.5px;color:var(--text-soft);" data-i18n="v_comment_auth_hint">
            Entre ou crie uma conta rápida para comentar e ajudar a resolver este bug:
          </p>
          <div class="grid-2" style="margin-bottom:10px;">
            <input id="c-name" type="text" data-i18n-ph="ph_name" placeholder="Seu nome (para cadastro)" />
            <input id="c-email" type="email" data-i18n-ph="lbl_email" placeholder="Seu e-mail" />
          </div>
          <div class="grid-2" style="margin-bottom:10px;">
            <input id="c-pass" type="password" data-i18n-ph="lbl_pass" placeholder="Senha (mín. 8 caracteres)" />
            <div style="display:flex;gap:8px;">
              <button id="c-login" type="button" class="btn btn-primary" style="flex:1;" data-i18n="btn_login">Entrar</button>
              <button id="c-register" type="button" class="btn btn-ghost" style="flex:1;" data-i18n="btn_register">Criar conta</button>
            </div>
          </div>
        </div>

        <form id="comment-form" class="comment-form hidden">
          <label class="label" for="comment-body" data-i18n="v_comment_lbl">Escreva uma dica, pergunta ou possível solução</label>
          <textarea id="comment-body" maxlength="4000" data-i18n-ph="v_comment_ph" placeholder="Ex.: No segundo 0:12 dá pra ver que o header Content-Type faltou na requisição..." required></textarea>
          <div class="pin-row">
            <label id="pin-video-wrap" class="pin-check hidden">
              <input id="pin-video-ts" type="checkbox" />
              <span><span data-i18n="v_pin_video">Marcar momento atual do vídeo</span> (<strong id="pin-video-label" style="color:var(--green);">0:00</strong>)</span>
            </label>
            <div class="report-comment-buttons">
              <button type="button" id="call-report-ai" class="btn btn-ghost report-ai-button"><svg class="ico ico-sm"><use href="#ci-chat-circle"/></svg> <span data-i18n="v_call_ai">Chamar IA</span></button>
              <button type="submit" class="btn btn-primary" data-i18n="v_publish_comment">Publicar comentário</button>
            </div>
          </div>
          <p class="report-ai-notice" data-i18n="v_ai_notice">Ao chamar IA, sua pergunta e, se permitido, o resumo do relatório são enviados à OpenRouter. A resposta aparece neste chat. Não envie dados confidenciais.</p>
          <div id="report-ai-status" class="report-ai-status" role="status" aria-live="polite"></div>
        </form>

        <div id="comments-list" class="comment-list"></div>
      </section>
    </main>
  </div>
  <div id="toast" class="toast" role="status" aria-live="polite"></div>

  <script>
    const REPORT_ID = "{report_id}";
    const invite = new URLSearchParams(location.search).get("invite");
    let currentMarkdown = "";
    let currentOwnerId = null;
    let primaryVideoEl = null;

    function toast(msg, err) {{
      const el = document.getElementById("toast");
      el.textContent = msg;
      el.className = "toast show" + (err ? " error" : "");
      clearTimeout(window.__bbt);
      window.__bbt = setTimeout(() => el.classList.remove("show"), 3200);
    }}

    function fmtSec(sec) {{
      const s = Math.max(0, Math.floor(sec || 0));
      const m = Math.floor(s / 60);
      const r = s % 60;
      return m + ":" + String(r).padStart(2, "0");
    }}

    function authHeaders() {{
      const t = localStorage.getItem("bugbrief_token");
      return t ? {{ Authorization: "Bearer " + t }} : {{}};
    }}

    function updateCommentComposerAuth() {{
      const loggedIn = !!localStorage.getItem("bugbrief_token");
      document.getElementById("comment-auth-box").classList.toggle("hidden", loggedIn);
      document.getElementById("comment-form").classList.toggle("hidden", !loggedIn);
    }}

    async function updateOwnerActions() {{
      const btn = document.getElementById("delete-report");
      btn.classList.add("hidden");
      const token = localStorage.getItem("bugbrief_token");
      if (!token || !currentOwnerId) return;
      try {{
        const res = await fetch("/api/account/me", {{ headers: authHeaders() }});
        if (!res.ok) return;
        const me = await res.json();
        if (me.user_id === currentOwnerId) btn.classList.remove("hidden");
      }} catch {{
        /* sem ação do dono se o perfil não carregar */
      }}
    }}

    document.getElementById("delete-report").addEventListener("click", async () => {{
      const title = document.getElementById("title").textContent;
      if (!await feedback.confirmRemoval("report", title)) return;
      const btn = document.getElementById("delete-report");
      const res = await feedback.send(btn, "/api/reports/" + REPORT_ID, {{
        method: "DELETE",
        headers: authHeaders(),
      }});
      if (res?.ok) {{
        toast("Relatório excluído.");
        setTimeout(() => location.assign("/app"), 800);
      }} else if (res) {{
        toast("Erro ao excluir relatório.", true);
      }}
    }});

    async function loadReport() {{
      const qs = invite ? "?invite=" + encodeURIComponent(invite) : "";
      const status = document.getElementById("report-status");
      feedback.loading(status);
      let res;
      try {{
        res = await fetch("/api/reports/" + REPORT_ID + qs, {{ headers: authHeaders() }});
      }} catch {{
        feedback.error(status, loadReport);
        return;
      }}
      status.replaceChildren();
      if (res.status === 401 || res.status === 403) {{
        document.getElementById("vis-badge").textContent = "Privado";
        document.getElementById("gate").classList.remove("hidden");
        return;
      }}
      if (!res.ok) {{
        document.getElementById("vis-badge").textContent = "Erro " + res.status;
        if (res.status === 404) {{
          status.className = "hero page-head";
          feedback.state(status, "404 · Relatório não encontrado", "Voltar ao BugBrief", () => location.assign("/app"));
          document.dispatchEvent(new Event("bugbrief:view"));
        }} else feedback.error(status, loadReport);
        return;
      }}
      try {{
        renderReport(await res.json());
      }} catch {{
        feedback.error(status, loadReport);
        return;
      }}
      updateCommentComposerAuth();
      updateOwnerActions();
      loadComments();
    }}

    function renderReport(data) {{
      document.getElementById("gate").classList.add("hidden");
      document.getElementById("content").classList.remove("hidden");
      document.getElementById("copy-md").classList.remove("hidden");
      currentMarkdown = data.markdown || "";
      currentOwnerId = data.owner_id;

      const badge = document.getElementById("vis-badge");
      badge.textContent = data.visibility === "private" ? "Privado (restrito)" : "Público";
      document.getElementById("title").textContent = data.title;
      document.getElementById("desc").textContent = data.session.description || "";

      const ea = document.getElementById("expected-actual");
      ea.textContent = "";
      if (data.session.expected_result) {{
        const box = document.createElement("div");
        box.className = "ea-box";
        box.innerHTML = "<strong>Resultado esperado</strong>";
        box.appendChild(document.createTextNode(data.session.expected_result));
        ea.appendChild(box);
      }}
      if (data.session.actual_result) {{
        const box = document.createElement("div");
        box.className = "ea-box";
        box.innerHTML = "<strong>Resultado obtido</strong>";
        box.appendChild(document.createTextNode(data.session.actual_result));
        ea.appendChild(box);
      }}

      const mediaList = document.getElementById("media-list");
      mediaList.textContent = "";
      primaryVideoEl = null;
      if (data.media && data.media.length > 0) {{
        document.getElementById("media-card").classList.remove("hidden");
        for (const m of data.media) {{
          if (!m.stream_url || !String(m.stream_url).startsWith("/api/reports/")) continue;
          if (m.mime_type.startsWith("video/")) {{
            const v = document.createElement("video");
            v.controls = true; v.playsInline = true; v.src = m.stream_url;
            if (!primaryVideoEl) {{
              primaryVideoEl = v;
              document.getElementById("pin-video-wrap").classList.remove("hidden");
              v.addEventListener("timeupdate", () => {{
                document.getElementById("pin-video-label").textContent = fmtSec(v.currentTime);
              }});
            }}
            mediaList.appendChild(v);
          }} else if (m.mime_type.startsWith("image/")) {{
            const img = document.createElement("img");
            img.alt = m.filename || ""; img.src = m.stream_url; img.style.maxWidth = "100%"; img.style.borderRadius = "10px";
            mediaList.appendChild(img);
          }} else {{
            const a = document.createElement("a");
            a.href = m.stream_url; a.className = "btn btn-ghost";
            a.textContent = "Baixar " + m.filename;
            mediaList.appendChild(a);
          }}
        }}
      }}

      const steps = (data.session.steps || []).filter((s) => s.included !== false);
      if (steps.length > 0) {{
        document.getElementById("steps-card").classList.remove("hidden");
        const ol = document.getElementById("steps-list"); ol.textContent = "";
        for (const st of steps) {{
          const li = document.createElement("li"); li.textContent = st.summary; ol.appendChild(li);
        }}
      }}

      const envEntries = Object.entries(data.session.environment || {{}}).filter(([_, v]) => v);
      if (envEntries.length > 0) {{
        document.getElementById("env-card").classList.remove("hidden");
        const tbody = document.getElementById("env-body"); tbody.textContent = "";
        for (const [k, v] of envEntries) {{
          const tr = document.createElement("tr");
          const td1 = document.createElement("td"); td1.textContent = k;
          const td2 = document.createElement("td"); td2.textContent = String(v);
          tr.append(td1, td2); tbody.appendChild(tr);
        }}
      }}

      const logs = (data.session.logs || []).filter((l) => l.included !== false);
      if (logs.length > 0) {{
        document.getElementById("logs-card").classList.remove("hidden");
        document.getElementById("logs-pre").textContent = logs
          .map((l) => `[${{l.timestamp}}] [${{l.level}}] ${{l.message}}`)
          .join("\n");
      }}
    }}

    async function loadComments() {{
      const qs = invite ? "?invite=" + encodeURIComponent(invite) : "";
      const list = document.getElementById("comments-list");
      feedback.loading(list, 1);
      let data;
      try {{
        const res = await fetch("/api/reports/" + REPORT_ID + "/comments" + qs, {{ headers: authHeaders() }});
        if (!res.ok) throw Error();
        data = await res.json();
      }} catch {{
        feedback.error(list, loadComments);
        return;
      }}
      const comments = data.comments || [];
      document.getElementById("comments-count").textContent =
        comments.length === 1 ? "1 comentário" : comments.length + " comentários";
      document.getElementById("solved-badge").classList.toggle("hidden", !comments.some((c) => c.is_solution));

      list.textContent = "";
      if (comments.length === 0) {{
        feedback.state(list, "Nenhum comentário ainda", "Comentar", () =>
          document.getElementById(localStorage.getItem("bugbrief_token") ? "comment-body" : "c-email").focus());
        return;
      }}

      for (const c of comments) {{
        const item = document.createElement("div");
        item.className = "comment-item" + (c.is_solution ? " solution" : "") + (c.ai_model ? " ai-comment" : "");

        const head = document.createElement("div");
        head.className = "comment-head";

        const left = document.createElement("div");
        left.style.display = "flex"; left.style.alignItems = "center"; left.style.gap = "8px"; left.style.flexWrap = "wrap";

        const av = document.createElement("span");
        av.className = "avatar avatar-xs";
        if (c.author_avatar_url && String(c.author_avatar_url).startsWith("/api/users/")) {{
          const im = document.createElement("img");
          im.src = c.author_avatar_url;
          im.alt = c.author_name || "Avatar";
          av.appendChild(im);
        }} else {{
          av.textContent = c.ai_model ? "IA" : ((c.author_name || "?").trim().charAt(0).toUpperCase() || "?");
        }}
        left.appendChild(av);

        const author = document.createElement("span");
        author.className = "comment-author";
        author.textContent = c.author_name;
        if (c.author_bio) author.title = c.author_bio;
        left.appendChild(author);
        if (c.ai_model) {{
          const model = document.createElement("span");
          model.className = "badge ai-model-label";
          model.textContent = c.ai_model;
          left.appendChild(model);
        }}

        if (c.author_website && (String(c.author_website).startsWith("https://") || String(c.author_website).startsWith("http://"))) {{
          const siteLink = document.createElement("a");
          siteLink.href = c.author_website;
          siteLink.target = "_blank";
          siteLink.rel = "noopener noreferrer";
          siteLink.className = "badge badge-muted";
          siteLink.style.padding = "2px 8px";
          siteLink.style.fontSize = "11px";
          try {{
            siteLink.textContent = new URL(c.author_website).hostname.replace(/^www\./, "");
          }} catch {{
            siteLink.textContent = "site";
          }}
          left.appendChild(siteLink);
        }}

        if (c.is_solution) {{
          const sol = document.createElement("span");
          sol.className = "badge badge-solid";
          sol.innerHTML = '<svg class="ico ico-sm"><use href="#ci-check-big"/></svg> Solução';
          left.appendChild(sol);
        }}

        if (typeof c.video_timestamp_sec === "number") {{
          const tsBtn = document.createElement("button");
          tsBtn.type = "button";
          tsBtn.className = "ts-pill";
          tsBtn.innerHTML = '<svg class="ico ico-sm"><use href="#ci-play"/></svg> ' + fmtSec(c.video_timestamp_sec);
          tsBtn.title = "Ir para este segundo no vídeo";
          tsBtn.addEventListener("click", () => {{
            if (primaryVideoEl) {{
              primaryVideoEl.currentTime = c.video_timestamp_sec;
              const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
              primaryVideoEl.scrollIntoView({{ behavior: reduce ? "auto" : "smooth", block: "center" }});
              primaryVideoEl.play().catch(() => {{}});
            }}
          }});
          left.appendChild(tsBtn);
        }}

        const dt = document.createElement("span");
        dt.className = "comment-date";
        dt.textContent = new Date(c.created_at).toLocaleString("pt-BR");

        head.append(left, dt);
        item.appendChild(head);

        if (c.ai_model && c.ai_question) {{
          const question = document.createElement("div");
          question.className = "ai-question";
          const label = document.createElement("strong");
          label.textContent = bbAi.text("question");
          question.append(label, document.createTextNode(c.ai_question));
          item.appendChild(question);
        }}
        const body = document.createElement("p");
        body.className = "comment-body";
        body.textContent = c.body;
        item.appendChild(body);
        if (c.ai_model) {{
          const note = document.createElement("p");
          note.className = "ai-comment-note";
          note.textContent = bbAi.text("generated");
          item.appendChild(note);
        }}

        if (c.can_mark_solution || c.can_delete) {{
          const acts = document.createElement("div");
          acts.className = "comment-actions";
          if (c.can_mark_solution) {{
            const sBtn = document.createElement("button");
            sBtn.type = "button";
            sBtn.className = "btn btn-ghost btn-sm";
            sBtn.innerHTML = c.is_solution
              ? '<svg class="ico ico-sm"><use href="#ci-check-big"/></svg> Desmarcar solução'
              : '<svg class="ico ico-sm"><use href="#ci-circle-check"/></svg> Marcar como solução';
            sBtn.addEventListener("click", async () => {{
              const r = await fetch(`/api/reports/${{REPORT_ID}}/comments/${{c.id}}/solution`, {{
                method: "POST",
                headers: authHeaders(),
              }});
              if (r.ok) {{ loadComments(); toast("Status da solução atualizado!"); }}
            }});
            acts.appendChild(sBtn);
          }}
          if (c.can_delete) {{
            const dBtn = document.createElement("button");
            dBtn.type = "button";
            dBtn.className = "btn btn-danger btn-sm";
            dBtn.textContent = "Excluir";
            dBtn.addEventListener("click", async () => {{
              if (!await feedback.confirmRemoval("comment", c.body)) return;
              const r = await feedback.send(dBtn, `/api/reports/${{REPORT_ID}}/comments/${{c.id}}`, {{
                method: "DELETE",
                headers: authHeaders(),
              }});
              if (r?.ok) {{ loadComments(); toast("Comentário removido."); }}
              else if (r) toast("Erro ao excluir comentário.", true);
            }});
            acts.appendChild(dBtn);
          }}
          item.appendChild(acts);
        }}

        list.appendChild(item);
      }}
    }}

    document.getElementById("comment-form").addEventListener("submit", async (e) => {{
      e.preventDefault();
      const bodyInput = document.getElementById("comment-body");
      const text = bodyInput.value.trim();
      if (!text) return;
      const pinChecked = document.getElementById("pin-video-ts").checked;
      const ts = pinChecked && primaryVideoEl ? Math.floor(primaryVideoEl.currentTime) : null;
      const qs = invite ? "?invite=" + encodeURIComponent(invite) : "";
      const res = await feedback.send(document.querySelector("#comment-form [type=submit]"), "/api/reports/" + REPORT_ID + "/comments" + qs, {{
        method: "POST",
        headers: Object.assign({{ "Content-Type": "application/json" }}, authHeaders()),
        body: JSON.stringify({{ body: text, video_timestamp_sec: ts }}),
      }});
      if (!res || res.status === 429) return;
      const data = await res.json();
      if (!res.ok) {{
        toast(data.error || "Erro ao publicar comentário.", true);
        return;
      }}
      bodyInput.value = "";
      document.getElementById("pin-video-ts").checked = false;
      toast("Comentário publicado!");
      loadComments();
    }});

    async function quickCommentAuth(endpoint) {{
      const res = await feedback.send(document.getElementById(endpoint.endsWith("login") ? "c-login" : "c-register"), endpoint, {{
        method: "POST",
        headers: {{ "Content-Type": "application/json" }},
        body: JSON.stringify({{
          name: document.getElementById("c-name").value.trim(),
          email: document.getElementById("c-email").value.trim(),
          password: document.getElementById("c-pass").value,
        }}),
      }});
      if (!res || res.status === 429) return;
      document.getElementById("c-pass").value = "";
      let data;
      try {{ data = await bbAuth.complete(res, await res.json()); }} catch (err) {{ toast(err.message, true); return; }}
      if (!data) return;
      localStorage.setItem("bugbrief_token", data.token);
      localStorage.setItem("bugbrief_email", data.email);
      updateCommentComposerAuth();
      loadComments();
      toast("Conectado! Agora você pode comentar.");
    }}
    document.getElementById("c-login").addEventListener("click", () => quickCommentAuth("/api/auth/login"));
    document.getElementById("c-register").addEventListener("click", () => quickCommentAuth("/api/auth/register"));

    document.getElementById("login-form").addEventListener("submit", async (e) => {{
      e.preventDefault();
      const res = await feedback.send(document.querySelector("#login-form [type=submit]"), "/api/auth/login", {{
        method: "POST",
        headers: {{ "Content-Type": "application/json" }},
        body: JSON.stringify({{
          email: document.getElementById("email").value,
          password: document.getElementById("password").value
        }})
      }});
      if (!res || res.status === 429) return;
      document.getElementById("password").value = "";
      let data;
      try {{ data = await bbAuth.complete(res, await res.json()); }} catch (err) {{
        document.getElementById("gate-error").textContent = err.message; return;
      }}
      if (!data) return;
      localStorage.setItem("bugbrief_token", data.token);
      localStorage.setItem("bugbrief_email", data.email);
      loadReport();
    }});

    document.getElementById("copy-md").addEventListener("click", async () => {{
      await navigator.clipboard.writeText(currentMarkdown);
      toast("Markdown copiado para a área de transferência!");
    }});

    bbAi.bind({{ reportId: REPORT_ID, invite, onPublished: loadComments }});
    loadReport();
  </script>
  <script>{LANDSCAPE}</script>
  {I18N_SCRIPT}
</body>
</html>"##
    )
}

pub fn explore_html() -> &'static str {
    use std::sync::OnceLock;
    static HTML: OnceLock<String> = OnceLock::new();
    HTML.get_or_init(|| {
        EXPLORE_HTML_TEMPLATE
            .replace("__SHARED_CSS__", SHARED_CSS)
            .replace("__FEEDBACK_CSS__", FEEDBACK_CSS)
            .replace("__FEEDBACK__", FEEDBACK)
            .replace("__AUTH_FLOW__", AUTH_FLOW)
            .replace("__LANDSCAPE__", LANDSCAPE)
            .replace("__I18N_CSS__", I18N_CSS)
            .replace("__I18N_SCRIPT__", I18N_SCRIPT)
            .replace("__COOLICONS__", COOLICONS_SPRITE)
    })
}

const EXPLORE_HTML_TEMPLATE: &str = r##"<!doctype html>
<html lang="pt-BR">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="theme-color" content="#0c0e10" />
  <link rel="icon" type="image/png" href="/logo-192.png" />
  <title>BugBrief — Explorar Bugs Públicos</title>
  <style>
    __SHARED_CSS__
    __FEEDBACK_CSS__
    __I18N_CSS__
    .wrap { width: 100%; max-width: none; min-height: 100vh; min-height: 100dvh; box-sizing: border-box; margin: 0; padding: 20px clamp(16px, 2.5vw, 48px) 32px; display: flex; flex-direction: column; }
    .topbar {
      display: flex; justify-content: space-between; align-items: center;
      gap: 12px; flex-wrap: wrap; margin-bottom: 24px;
      padding-bottom: 14px; border-bottom: 1px solid var(--border);
    }
    .brand { display: flex; align-items: center; gap: 10px; }
    .logo { width: 36px; height: 36px; border-radius: 8px; object-fit: cover; }



    .search-bar { display: flex; gap: 10px; margin-bottom: 14px; }
    .search-bar input { flex: 1 1 0; min-width: 0; width: auto; font-size: 14.5px; padding: 12px 15px; }
    .search-bar button { flex: 0 0 auto; width: auto; min-width: 110px; white-space: nowrap; }
    .search-bar button span { white-space: nowrap; }
    .wrap > .hero { min-height: clamp(190px, 26vh, 320px); display: flex; flex-direction: column; justify-content: center; }
    @media (max-width: 480px) { .search-bar button { min-width: 0; padding-inline: 12px; } .wrap > .hero { min-height: 170px; } }
    .filters { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 20px; }
    .filter-pill {
      padding: 6px 12px; border-radius: 999px; border: 1px solid var(--border);
      background: var(--surface); color: var(--text-soft); font: inherit; font-size: 12.5px;
      font-weight: 600; cursor: pointer;
    }
    .filter-pill.active { background: var(--green); color: #0c0e10; border-color: var(--green); }
    .results { flex: 1; display: grid; align-content: start; grid-template-columns: repeat(auto-fill, minmax(min(100%, 290px), 1fr)); gap: 14px; }
    .results > :only-child:not(.bug-card) { grid-column: 1 / -1; }
    .bug-card {
      display: flex; flex-direction: column; justify-content: space-between; gap: 12px;
      background: var(--surface);
      border: 1px solid var(--border); border-radius: var(--radius); padding: 18px;
      text-decoration: none; color: var(--text);
      transition: border-color .15s ease, transform .12s ease;
    }
    .bug-card:hover { border-color: var(--green); transform: translateY(-2px); text-decoration: none; }
    .bug-title { font-size: 1rem; font-weight: 700; margin: 0; color: var(--text); }
    .bug-desc { font-size: 13px; color: var(--muted); margin: 6px 0 0; line-height: 1.45; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
    .bug-meta { display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 12px; color: var(--muted); }
    .bug-badges { display: flex; gap: 6px; flex-wrap: wrap; }
    .empty { text-align: center; padding: 52px 20px; color: var(--muted); }
  </style>
</head>
<body>
  __COOLICONS__
  <script>__FEEDBACK__</script>
  <script>__AUTH_FLOW__</script>
  <div class="wrap">
    <header class="topbar">
      <div class="brand">
        <a href="/app" style="display:flex;align-items:center;gap:10px;text-decoration:none;">
          <img src="/logo-192.png" alt="BugBrief" class="logo" />
          <strong style="font-size:1.1rem;color:var(--green);">BugBrief</strong>
        </a>
        <span class="badge"><svg class="ico ico-sm"><use href="#ci-globe"/></svg> <span data-i18n="nav_community">Comunidade</span></span>
      </div>
      <div style="display:flex;gap:8px;align-items:center;">
        <span data-lang-picker></span>
        <a href="/app" class="btn btn-primary btn-sm"><svg class="ico ico-sm"><use href="#ci-add-plus"/></svg> <span data-i18n="btn_report_bug">Reportar bug</span></a>
      </div>
    </header>

    <section class="hero page-head">
      <h1><span data-i18n="exp_h1" style="color:var(--text);">Base pública de</span> <span data-i18n="exp_h2">bugs</span></h1>
      <p data-i18n="exp_sub">Pesquise bugs públicos, assista aos vídeos e comente para ajudar a comunidade a resolver.</p>
    </section>

    <form id="search-form" class="search-bar">
      <input aria-label="Buscar" id="q" type="search" data-i18n-ph="ph_search" placeholder="Buscar por título ou descrição (ex.: login, checkout, erro 500)..." />
      <button type="submit" class="btn btn-primary"><svg class="ico ico-sm"><use href="#ci-search-magnifying-glass"/></svg> <span data-i18n="btn_search">Buscar</span></button>
    </form>

    <div class="filters">
      <button type="button" class="filter-pill active" aria-pressed="true" data-filter="all" data-i18n="flt_all">Todos</button>
      <button type="button" class="filter-pill" aria-pressed="false" data-filter="video" data-i18n="flt_video">Com vídeo</button>
      <button type="button" class="filter-pill" aria-pressed="false" data-filter="solved" data-i18n="flt_solved">Resolvidos</button>
    </div>

    <section id="results" class="results"></section>
  </div>

  <script>
    let allItems = [];
    let activeFilter = "all";

    function renderItems() {
      const box = document.getElementById("results");
      const items = allItems.filter((it) => {
        if (activeFilter === "video") return !!it.has_video;
        if (activeFilter === "solved") return !!it.has_solution;
        return true;
      });
      box.textContent = "";
      if (items.length === 0) {
        const filtered = activeFilter !== "all" || !!document.getElementById("q").value;
        if (filtered) feedback.state(box, feedback.t("none"), feedback.t("clear"), () => {
          document.getElementById("q").value = "";
          document.querySelector("[data-filter=all]").click();
          runSearch("");
        });
        else feedback.state(box, feedback.t("empty"), feedback.t("btn_report_bug"), () => location.assign("/app"));
        return;
      }
      for (const item of items) {
        if (!item.viewer_url || !String(item.viewer_url).startsWith("/r/")) continue;
        const a = document.createElement("a");
        a.className = "bug-card";
        a.href = item.viewer_url;

        const top = document.createElement("div");
        const h = document.createElement("h3");
        h.className = "bug-title";
        h.textContent = item.title;
        top.appendChild(h);
        if (item.description) {
          const p = document.createElement("p");
          p.className = "bug-desc";
          p.textContent = item.description;
          top.appendChild(p);
        }

        const meta = document.createElement("div");
        meta.className = "bug-meta";
        const left = document.createElement("span");
        left.textContent = new Date(item.created_at).toLocaleDateString("pt-BR");
        meta.appendChild(left);

        const badges = document.createElement("div");
        badges.className = "bug-badges";
        if (item.has_solution) {
          const s = document.createElement("span");
          s.className = "badge badge-solid";
          s.innerHTML = '<svg class="ico ico-sm"><use href="#ci-check-big"/></svg> Resolvido';
          badges.appendChild(s);
        }
        if (item.has_video) {
          const v = document.createElement("span");
          v.className = "badge";
          v.innerHTML = '<svg class="ico ico-sm"><use href="#ci-monitor-play"/></svg> Vídeo';
          badges.appendChild(v);
        }
        const c = document.createElement("span");
        c.className = "badge badge-muted";
        c.innerHTML = '<svg class="ico ico-sm"><use href="#ci-chat-circle"/></svg> ' + Number(item.comment_count || 0);
        badges.appendChild(c);

        meta.appendChild(badges);
        a.append(top, meta);
        box.appendChild(a);
      }
    }

    let searchRequest, searchTimer;
    async function runSearch(q) {
      clearTimeout(searchTimer);
      searchRequest?.abort();
      const controller = searchRequest = new AbortController();
      const box = document.getElementById("results");
      feedback.loading(box);
      try {
        const qs = q ? "?q=" + encodeURIComponent(q) : "";
        const res = await fetch("/api/public/reports" + qs, {signal:controller.signal});
        if (!res.ok) throw Error();
        const data = await res.json();
        if (controller.signal.aborted) return;
        allItems = data.reports || [];
        renderItems();
      } catch {
        if (!controller.signal.aborted) feedback.error(box, () => runSearch(q));
      }
    }
    document.getElementById("q").addEventListener("input", e => {
      clearTimeout(searchTimer);
      searchTimer = setTimeout(() => runSearch(e.target.value.trim()), 300);
    });

    document.querySelectorAll(".filter-pill").forEach((btn) => {
      btn.addEventListener("click", () => {
        activeFilter = btn.dataset.filter;
        document.querySelectorAll(".filter-pill").forEach(b => {
          b.classList.toggle("active", b === btn);
          b.setAttribute("aria-pressed", String(b === btn));
        });
        renderItems();
      });
    });

    document.getElementById("search-form").addEventListener("submit", (e) => {
      e.preventDefault();
      runSearch(document.getElementById("q").value.trim());
    });

    runSearch("");
  </script>
  <script>__LANDSCAPE__</script>
  __I18N_SCRIPT__
</body>
</html>"##;

pub fn app_html() -> &'static str {
    use std::sync::OnceLock;
    static HTML: OnceLock<String> = OnceLock::new();
    HTML.get_or_init(|| {
        APP_HTML_TEMPLATE
            .replace("__WORKSPACE_CSS__", WORKSPACE_CSS)
            .replace("__GLOBAL_SEARCH__", include_str!("../assets/global-search.js"))
            .replace("__SHARED_CSS__", SHARED_CSS)
            .replace("__FEEDBACK_CSS__", FEEDBACK_CSS)
            .replace("__FEEDBACK__", FEEDBACK)
            .replace("__AUTH_FLOW__", AUTH_FLOW)
            .replace("__LANDSCAPE__", LANDSCAPE)
            .replace("__I18N_CSS__", I18N_CSS)
            .replace("__I18N_SCRIPT__", I18N_SCRIPT)
            .replace("__COOLICONS__", COOLICONS_SPRITE)
    })
}

const APP_HTML_TEMPLATE: &str = r##"<!doctype html>
<html lang="pt-BR">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="theme-color" content="#0c0e10" />
  <link rel="icon" type="image/png" href="/logo-192.png" />
  <link rel="apple-touch-icon" href="/logo-192.png" />
  <link rel="manifest" href="/manifest.webmanifest" />
  <title>BugBrief</title>
  <style>
    __SHARED_CSS__
    __FEEDBACK_CSS__
    __I18N_CSS__
    __WORKSPACE_CSS__
    /* Auth segmented tabs & password strength */
    .auth-tabs {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 6px;
      padding: 4px;
      border-radius: 11px;
      background: var(--input);
      border: 1px solid var(--border);
      margin-bottom: 18px;
    }
    .auth-tab {
      border: 0;
      border-radius: 8px;
      padding: 9px 12px;
      background: transparent;
      color: var(--muted);
      font: inherit;
      font-size: 13.5px;
      font-weight: 700;
      cursor: pointer;
      transition: background .14s ease, color .14s ease;
    }
    .auth-tab.active {
      background: var(--green);
      color: #0c0e10;
    }
    .pw-wrap { position: relative; }
    .pw-wrap input { padding-right: 76px; }
    .pw-toggle {
      position: absolute;
      right: 8px;
      top: 50%;
      transform: translateY(-50%);
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--text-soft);
      font: inherit;
      font-size: 11.5px;
      font-weight: 600;
      padding: 4px 8px;
      border-radius: 7px;
      cursor: pointer;
    }
    .pw-toggle:hover { border-color: var(--green); color: var(--green); }
    .pw-meter {
      height: 5px;
      border-radius: 999px;
      background: var(--border);
      margin-top: 7px;
      overflow: hidden;
    }
    .pw-meter > span {
      display: block;
      height: 100%;
      width: 0%;
      background: var(--danger);
      transition: width .2s ease, background .2s ease;
    }
    .pw-hint { font-size: 11.5px; color: var(--muted); margin-top: 4px; }

    /* Profile customization layout */
    .profile-layout {
      display: grid;
      grid-template-columns: minmax(210px, 30%) minmax(0, 1fr);
      gap: 18px;
      align-items: start;
    }
    .profile-preview {
      display: flex;
      flex-direction: column;
      align-items: center;
      text-align: center;
      gap: 10px;
    }
    .profile-preview-name { font-size: 1.15rem; font-weight: 800; color: var(--text); margin: 2px 0 0; word-break: break-word; }
    .profile-preview-email { font-size: 12.5px; color: var(--muted); margin: 0; word-break: break-all; }
    .profile-preview-bio { font-size: 13.5px; color: var(--text-soft); line-height: 1.5; margin: 4px 0 0; white-space: pre-wrap; word-break: break-word; }
    .profile-preview-site {
      display: inline-flex; align-items: center; gap: 6px;
      margin-top: 4px; padding: 5px 11px; border-radius: 999px;
      background: var(--green-dim); border: 1px solid var(--border-strong);
      color: var(--green); font-size: 12.5px; font-weight: 600; max-width: 100%;
      overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
    }
    .photo-row {
      display: flex;
      align-items: center;
      gap: 14px;
      flex-wrap: wrap;
      padding: 14px;
      border-radius: 12px;
      background: var(--input);
      border: 1px solid var(--border);
      margin-bottom: 16px;
    }
    .sb-user-chip {
      display: flex;
      align-items: center;
      gap: 10px;
      width: 100%;
      padding: 9px 10px;
      border-radius: 10px;
      border: 1px solid var(--border);
      background: var(--input);
      color: var(--text);
      font: inherit;
      text-align: left;
      cursor: pointer;
      transition: border-color .14s ease, background .14s ease;
    }
    .sb-user-chip:hover { border-color: var(--green); background: var(--surface); }
    .sb-user-meta { min-width: 0; flex: 1; }
    .sb-user-name { font-size: 13px; font-weight: 700; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .sb-user-sub { font-size: 11.5px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  </style>
</head>
<body>
  __COOLICONS__
  <script>__FEEDBACK__</script>
  <script>__AUTH_FLOW__</script>
  <div class="shell">
    <aside class="sidebar" id="sidebar">
      <div>
        <div class="sb-brand">
          <div class="sb-brand-left">
            <img src="/logo-192.png" alt="BugBrief" class="sb-logo" />
            <div class="sb-title">BugBrief</div>
          </div>
          <button type="button" class="menu-toggle" aria-expanded="false" aria-controls="navigation" aria-label="Menu">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M3 6h18M3 12h18M3 18h18"/></svg>
          </button>
        </div>
        <button id="global-search" class="search-trigger" aria-haspopup="dialog" aria-keyshortcuts="Control+k Meta+k" type="button">
          <svg class="ico"><use href="#ci-search-magnifying-glass"/></svg>
          <span data-i18n="btn_search">Buscar</span><kbd>Ctrl K</kbd>
        </button>
        <nav class="nav" id="navigation">
          <div class="nav-heading" data-i18n="workspace">Área de trabalho</div>
          <button class="nav-btn active" aria-current="page" data-view="new"><span style="display:inline-flex;align-items:center;gap:8px;"><svg class="ico"><use href="#ci-add-plus"/></svg> <span data-i18n="nav_new">Novo relatório</span></span></button>
          <button class="nav-btn" data-view="local">
            <span style="display:inline-flex;align-items:center;gap:8px;"><svg class="ico"><use href="#ci-folder"/></svg> <span data-i18n="nav_local">Salvos no App</span></span>
            <span id="nav-local-count" class="badge">0</span>
          </button>
          <button class="nav-btn" data-view="cloud"><span style="display:inline-flex;align-items:center;gap:8px;"><svg class="ico"><use href="#ci-cloud"/></svg> <span data-i18n="nav_cloud">Na nuvem</span></span></button>
          <a class="nav-btn" href="/explorar"><span style="display:inline-flex;align-items:center;gap:8px;"><svg class="ico"><use href="#ci-globe"/></svg> <span data-i18n="nav_community">Comunidade</span></span><svg class="ico ico-sm"><use href="#ci-external-link"/></svg></a>
          <div class="nav-heading" data-i18n="settings">Configurações</div>
          <button class="nav-btn" data-view="profile"><span style="display:inline-flex;align-items:center;gap:8px;"><svg class="ico"><use href="#ci-user-01"/></svg> <span data-i18n="nav_profile">Meu perfil</span></span></button>
          <button class="nav-btn" data-view="account"><span style="display:inline-flex;align-items:center;gap:8px;"><svg class="ico"><use href="#ci-settings"/></svg> <span data-i18n="nav_account">Conta e servidor</span></span></button>
        </nav>
      </div>
      <div class="sb-foot">
        <button id="sb-user-chip" type="button" class="sb-user-chip">
          <span id="sb-avatar" class="avatar avatar-sm">?</span>
          <span class="sb-user-meta">
            <span id="sb-user-name" class="sb-user-name" style="display:block;">Visitante</span>
            <span id="auth-summary" class="sb-user-sub" style="display:block;">Modo local</span>
          </span>
        </button>
        <div class="conn-card">
          <span class="badge-dot" id="health-dot"></span><span id="health-text">Verificando...</span>
          <span data-lang-picker="up"></span>
          <button id="android-cfg-btn" class="btn btn-ghost btn-sm hidden" type="button" aria-label="Configurar servidor"><svg class="ico ico-sm"><use href="#ci-settings"/></svg></button>
        </div>
        <button id="install-btn" class="btn btn-ghost hidden" style="width:100%;">Instalar PWA</button>
      </div>
    </aside>

    <main class="main">
      <!-- VIEW: NOVO RELATÓRIO -->
      <section id="view-new">
        <div class="page-head">
          <div>
            <h1><span data-i18n="new_title_1" style="color:var(--text);">Novo</span> <span data-i18n="new_title_2">relatório</span></h1>
            <p data-i18n="new_sub">Descreva o problema e anexe evidências para ajudar a reproduzir o bug.</p>
          </div>
        </div>
        <div class="composer">
          <div class="card details">
            <div class="panel-head">
              <h2><svg class="ico"><use href="#ci-file-document"/></svg><span data-i18n="details">Detalhes do bug</span></h2>
              <span class="badge"><svg class="ico ico-sm"><use href="#ci-shield-check"/></svg> <span data-i18n="redaction_active">Filtro de dados</span></span>
            </div>
            <div class="field">
              <label class="label" for="title" data-i18n="lbl_title">Título do bug</label>
              <input id="title" type="text" data-i18n-ph="ph_title" placeholder="Ex.: Botão de salvar trava com erro 500 no checkout" />
            </div>

            <div class="field">
              <label class="label" for="description" data-i18n="lbl_desc">Explicação do problema</label>
              <textarea id="description" data-i18n-ph="ph_desc" placeholder="Explique rapidamente o contexto e o que acontece no vídeo..."></textarea>
            </div>

            <div class="grid-2">
              <div class="field">
                <label class="label" for="expected" data-i18n="lbl_expected">Resultado esperado</label>
                <input id="expected" type="text" data-i18n-ph="ph_expected" placeholder="Deveria salvar e confirmar" />
              </div>
              <div class="field">
                <label class="label" for="actual" data-i18n="lbl_actual">Resultado obtido</label>
                <input id="actual" type="text" data-i18n-ph="ph_actual" placeholder="Spinner infinito e erro 500" />
              </div>
            </div>

            <div class="field">
              <div class="steps-head">
                <label class="label" for="steps" data-i18n="v_steps_title">Passos para reproduzir</label>
                <span data-i18n="per_line" id="steps-hint">Um por linha</span>
              </div>
              <textarea id="steps" aria-describedby="steps-hint" data-i18n-ph="ph_steps" placeholder="1. Abrir página de pagamento&#10;2. Preencher formulário&#10;3. Clicar em Confirmar"></textarea>
            </div>

          </div>
          <div class="options">
            <div class="card evidence">
              <h2><svg class="ico"><use href="#ci-camera"/></svg><span data-i18n="lbl_media">Evidências</span></h2>
              <label id="dropzone" class="dropzone">
                <svg class="ico upload-icon"><use href="#ci-cloud-upload"/></svg>
                <strong id="video-label" data-i18n="drop_title">Arraste ou clique para anexar</strong>
                <span id="file-info" data-i18n="drop_sub">MP4, WebM, MOV ou imagem</span>
                <input id="video-file" type="file" accept="video/*,image/*" />
              </label>
              <video id="video-preview" controls playsinline class="hidden"></video>
              <img id="image-preview" class="hidden" alt="" />
              <div class="record-actions">
                <button id="rec-start" type="button" class="btn btn-ghost"><svg class="ico"><use href="#ci-monitor-play"/></svg> <span data-i18n="btn_record">Gravar tela</span></button>
                <button id="rec-stop" type="button" class="btn btn-danger hidden"><svg class="ico"><use href="#ci-stop-circle"/></svg> <span data-i18n="btn_stop_rec">Parar gravação</span> <time>00:00</time></button>
                <button id="remove-file" type="button" class="btn btn-danger hidden"><svg class="ico"><use href="#ci-trash-full"/></svg><span data-i18n="remove">Remover</span></button>
              </div>
            </div>
            <div class="card access">
              <h2 id="access-heading"><svg class="ico"><use href="#ci-lock"/></svg><span data-i18n="lbl_visibility">Visibilidade</span></h2>
              <div class="vis-grid" id="vis-grid" role="radiogroup" aria-labelledby="access-heading">
                <label class="vis-card selected">
                  <input type="radio" name="visibility" value="local" checked />
                  <svg class="ico"><use href="#ci-folder"/></svg>
                  <span><strong data-i18n="vis_local_t">Somente local</strong><small data-i18n="vis_local_d">Apenas neste dispositivo</small></span>
                </label>
                <label class="vis-card">
                  <input type="radio" name="visibility" value="private" />
                  <svg class="ico"><use href="#ci-lock"/></svg>
                  <span><strong data-i18n="vis_priv_t">Privado</strong><small data-i18n="vis_priv_d">Pessoas com convite</small></span>
                </label>
                <label class="vis-card">
                  <input type="radio" name="visibility" value="public" />
                  <svg class="ico"><use href="#ci-globe"/></svg>
                  <span><strong data-i18n="vis_pub_t">Público</strong><small data-i18n="vis_pub_d">Toda a comunidade</small></span>
                </label>
              </div>
              <div id="allowed-box" class="field hidden">
                <label class="label" for="allowed-emails" data-i18n="lbl_allowed">E-mails autorizados (separados por vírgula)</label>
                <input id="allowed-emails" type="text" placeholder="dev@empresa.com, qa@empresa.com" />
              </div>

            </div>
            <div class="action-bar">
              <button id="save-local" type="button" class="btn btn-primary"><svg class="ico"><use href="#ci-download"/></svg> <span data-i18n="btn_save_local">Salvar localmente</span></button>
              <button id="send-server" type="button" class="btn btn-primary hidden"><svg class="ico"><use href="#ci-cloud-upload"/></svg> <span data-i18n="btn_send_site">Enviar para o site</span></button>
            </div>
          </div>
        </div>
      </section>

      <!-- VIEW: SALVOS NO APP -->
      <section id="view-local" class="hidden">
        <div class="page-head">
          <div>
            <h1><span data-i18n="local_h1" style="color:var(--text);">Salvos no</span> <span data-i18n="local_h2">app</span></h1>
            <p data-i18n="local_sub">Seus relatórios e vídeos armazenados offline neste dispositivo.</p>
          </div>
        </div>
        <div class="stats-row">
          <div class="stat"><strong id="stat-total">0</strong><span data-i18n="stat_total">Total no app</span></div>
          <div class="stat"><strong id="stat-videos">0</strong><span data-i18n="stat_videos">Com vídeo anexado</span></div>
          <div class="stat"><strong id="stat-synced">0</strong><span data-i18n="stat_synced">Sincronizados no site</span></div>
        </div>
        <div id="local-list" class="library-grid"></div>
      </section>

      <!-- VIEW: MEUS NO SITE (NEON) -->
      <section id="view-cloud" class="hidden">
        <div class="page-head">
          <div>
            <h1><span data-i18n="cloud_h1" style="color:var(--text);">Na</span> <span data-i18n="cloud_h2">nuvem</span></h1>
            <p data-i18n="cloud_sub">Relatórios enviados ou compartilhados com você no Neon — abra para ver comentários da comunidade.</p>
          </div>
        </div>
        <div id="cloud-list" class="library-grid"></div>
      </section>

      <!-- VIEW: MEU PERFIL (PERSONALIZAR CONTA) -->
      <section id="view-profile" class="hidden">
        <div class="page-head">
          <div>
            <h1><span data-i18n="prof_h1" style="color:var(--text);">Personalizar</span> <span data-i18n="prof_h2">perfil</span></h1>
            <p data-i18n="prof_sub">Personalize sua foto, nome, bio e site exibidos na comunidade BugBrief.</p>
          </div>
        </div>

        <div id="profile-logged-out" class="card" style="max-width:520px;">
          <p style="margin:0 0 14px;color:var(--text-soft);font-size:14px;" data-i18n="prof_login_needed">
            Entre ou crie uma conta para personalizar sua foto, nome, bio e site.
          </p>
          <button id="prof-go-login" type="button" class="btn btn-primary">
            <svg class="ico ico-sm"><use href="#ci-lock"/></svg> <span data-i18n="prof_go_login">Ir para Login / Cadastro</span>
          </button>
        </div>

        <div id="profile-logged-in" class="profile-layout hidden">
          <!-- Cartão de pré-visualização ao vivo -->
          <div class="card profile-preview">
            <span id="preview-avatar" class="avatar avatar-lg">?</span>
            <div id="preview-name" class="profile-preview-name">Seu nome</div>
            <p id="preview-email" class="profile-preview-email"></p>
            <p id="preview-bio" class="profile-preview-bio hidden"></p>
            <a id="preview-site" class="profile-preview-site hidden" href="#" target="_blank" rel="noopener noreferrer">
              <svg class="ico ico-sm"><use href="#ci-link-horizontal"/></svg>
              <span id="preview-site-label"></span>
            </a>
          </div>

          <!-- Formulário de personalização -->
          <div class="card">
            <div class="photo-row">
              <span id="editor-avatar" class="avatar avatar-md">?</span>
              <div style="flex:1;min-width:160px;">
                <strong style="display:block;font-size:13.5px;color:var(--text);" data-i18n="prof_photo">Foto de perfil</strong>
                <span style="font-size:12px;color:var(--muted);" data-i18n="prof_photo_hint">PNG, JPG, WebP ou GIF de até 2 MB</span>
              </div>
              <div style="display:flex;gap:8px;flex-wrap:wrap;">
                <label class="btn btn-primary btn-sm" style="margin:0;">
                  <svg class="ico ico-sm"><use href="#ci-camera"/></svg> <span data-i18n="prof_upload">Escolher foto</span>
                  <input id="prof-avatar-input" type="file" accept="image/png,image/jpeg,image/webp,image/gif" />
                </label>
                <button id="prof-avatar-remove" type="button" class="btn btn-danger btn-sm hidden">
                  <svg class="ico ico-sm"><use href="#ci-trash-full"/></svg> <span data-i18n="prof_remove">Remover foto</span>
                </button>
              </div>
            </div>

            <form id="profile-form">
              <div class="field">
                <label class="label" for="prof-name" data-i18n="prof_display_name">Nome de exibição</label>
                <input id="prof-name" type="text" maxlength="100" required data-i18n-ph="ph_name" placeholder="Seu nome" />
              </div>
              <div class="field">
                <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;">
                  <label class="label" for="prof-bio" style="margin:0;" data-i18n="prof_bio">Bio</label>
                  <span id="prof-bio-count" style="font-size:11.5px;color:var(--muted);">0 / 400</span>
                </div>
                <textarea id="prof-bio" maxlength="400" data-i18n-ph="prof_bio_ph" placeholder="Conte um pouco sobre você, sua stack ou projeto..."></textarea>
              </div>
              <div class="field">
                <label class="label" for="prof-website" data-i18n="prof_website">Site / Portfólio</label>
                <input id="prof-website" type="url" maxlength="250" data-i18n-ph="prof_website_ph" placeholder="https://seusite.com" />
              </div>
              <div style="display:flex;justify-content:flex-end;gap:10px;margin-top:8px;">
                <button id="prof-save-btn" type="submit" class="btn btn-primary">
                  <svg class="ico ico-sm"><use href="#ci-check-big"/></svg> <span data-i18n="prof_save">Salvar perfil</span>
                </button>
              </div>
            </form>
          </div>
        </div>
      </section>

      <!-- VIEW: CONTA & SERVIDOR -->
      <section id="view-account" class="hidden">
        <div class="page-head">
          <div>
            <h1><span data-i18n="acc_h1" style="color:var(--text);">Conta &amp;</span> <span data-i18n="acc_h2">servidor</span></h1>
            <p data-i18n="acc_sub">Necessária para enviar vídeos ao Neon e comentar nos bugs da comunidade.</p>
          </div>
        </div>
        <div class="account-panels">
          <div class="card">
            <div id="logged-out-box">
              <div class="auth-tabs" role="group">
                <button id="tab-login" type="button" class="auth-tab active" aria-pressed="true" data-i18n="auth_tab_login">Entrar</button>
                <button id="tab-register" type="button" class="auth-tab" aria-pressed="false" data-i18n="auth_tab_register">Criar conta</button>
              </div>
              <form id="auth-form">
                <div id="auth-name-field" class="field hidden">
                  <label class="label" for="auth-name" data-i18n="lbl_name">Nome (para criar conta)</label>
                  <input id="auth-name" type="text" maxlength="100" autocomplete="name" data-i18n-ph="ph_name" placeholder="Seu nome" />
                </div>
                <div class="field">
                  <label class="label" for="auth-email" data-i18n="lbl_email">E-mail</label>
                  <input id="auth-email" type="email" autocomplete="email" required placeholder="voce@empresa.com" />
                </div>
                <div class="field">
                  <label class="label" for="auth-pass" data-i18n="lbl_pass">Senha (mín. 8 caracteres)</label>
                  <div class="pw-wrap">
                    <input id="auth-pass" type="password" autocomplete="current-password" minlength="8" maxlength="128" required placeholder="••••••••" />
                    <button id="toggle-auth-pass" type="button" class="pw-toggle">Ver</button>
                  </div>
                  <div id="pw-strength-wrap" class="hidden">
                    <div class="pw-meter"><span id="pw-strength-bar"></span></div>
                    <div id="pw-strength-text" class="pw-hint"></div>
                  </div>
                </div>
                <div id="auth-confirm-field" class="field hidden">
                  <label class="label" for="auth-pass-confirm" data-i18n="lbl_pass_confirm">Confirmar senha</label>
                  <input id="auth-pass-confirm" type="password" autocomplete="new-password" minlength="8" maxlength="128" placeholder="••••••••" />
                </div>
                <button id="auth-submit-btn" type="submit" class="btn btn-primary" style="width:100%;" data-i18n="btn_login">Entrar</button>
              </form>
            </div>

            <div id="logged-in-box" class="hidden">
              <div style="display:flex;align-items:center;gap:12px;margin-bottom:16px;">
                <span id="acc-avatar" class="avatar avatar-md">?</span>
                <div style="min-width:0;flex:1;">
                  <span class="badge" style="margin-bottom:4px;"><span class="badge-dot"></span>Conectado</span>
                  <div id="logged-name" style="font-size:15.5px;font-weight:800;color:var(--text);"></div>
                  <div id="logged-email" style="font-size:13px;color:var(--muted);word-break:break-all;"></div>
                </div>
              </div>
              <div style="display:flex;gap:8px;flex-wrap:wrap;">
                <button id="btn-open-profile" type="button" class="btn btn-primary btn-sm">
                  <svg class="ico ico-sm"><use href="#ci-user-01"/></svg> <span data-i18n="nav_profile">Meu perfil</span>
                </button>
                <button id="btn-logout-all" type="button" class="btn btn-ghost btn-sm" data-i18n="btn_logout_all">Encerrar todas as sessões</button>
                <button id="btn-logout" type="button" class="btn btn-danger btn-sm" data-i18n="btn_logout">Sair da conta</button>
              </div>
            </div>

            <div id="android-server-card" class="hidden" style="margin-top:18px;padding-top:16px;border-top:1px solid var(--border);">
              <button id="android-cfg-btn-2" type="button" class="btn btn-ghost" data-i18n="btn_change_srv">Alterar endereço do servidor</button>
            </div>
          </div>

          <div id="security-password-card" class="card hidden">
            <h3 style="margin:0 0 12px;font-size:0.98rem;color:var(--green);display:flex;align-items:center;gap:8px;">
              <svg class="ico ico-sm"><use href="#ci-shield-check"/></svg>
              <span data-i18n="sec_title">Segurança da conta</span>
            </h3>
            <form id="change-password-form">
              <div class="field">
                <label class="label" for="curr-pass" data-i18n="lbl_curr_pass">Senha atual</label>
                <input id="curr-pass" type="password" autocomplete="current-password" required placeholder="••••••••" />
              </div>
              <div class="field">
                <label class="label" for="new-pass" data-i18n="lbl_new_pass">Nova senha (mín. 8 caracteres)</label>
                <input id="new-pass" type="password" autocomplete="new-password" minlength="8" maxlength="128" required placeholder="••••••••" />
              </div>
              <div class="field">
                <label class="label" for="new-pass-confirm" data-i18n="lbl_pass_confirm">Confirmar senha</label>
                <input id="new-pass-confirm" type="password" autocomplete="new-password" minlength="8" maxlength="128" required placeholder="••••••••" />
              </div>
              <button type="submit" class="btn btn-primary btn-sm" data-i18n="btn_change_pass">Atualizar senha</button>
            </form>
          </div>
        </div>
      </section>
    </main>
  </div>

  <div id="toast" class="toast" role="status" aria-live="polite"></div>

  <script>
    if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js").catch(() => {});

    // Android native bridge integration
    if (window.BugBriefAndroid) {
      document.getElementById("android-cfg-btn").classList.remove("hidden");
      document.getElementById("android-server-card").classList.remove("hidden");
      document.getElementById("android-cfg-btn").addEventListener("click", () => window.BugBriefAndroid.openServerSettings());
      document.getElementById("android-cfg-btn-2").addEventListener("click", () => window.BugBriefAndroid.openServerSettings());
    }

    let deferredPrompt = null;
    window.addEventListener("beforeinstallprompt", (e) => {
      e.preventDefault(); deferredPrompt = e;
      document.getElementById("install-btn").classList.remove("hidden");
    });
    document.getElementById("install-btn").addEventListener("click", async () => {
      if (!deferredPrompt) return;
      deferredPrompt.prompt(); await deferredPrompt.userChoice;
      deferredPrompt = null; document.getElementById("install-btn").classList.add("hidden");
    });

    function toast(msg, err = false) {
      const el = document.getElementById("toast");
      el.textContent = msg;
      el.className = "toast show" + (err ? " error" : "");
      clearTimeout(window.__bbToast);
      window.__bbToast = setTimeout(() => el.classList.remove("show"), 3600);
    }

    // Navigation
    const sidebar = document.getElementById("sidebar");
    const menuToggle = sidebar.querySelector(".menu-toggle");
    function setMenu(open) {
      sidebar.classList.toggle("open", open);
      menuToggle.setAttribute("aria-expanded", String(open));
    }
    menuToggle.addEventListener("click", () => setMenu(!sidebar.classList.contains("open")));
    document.addEventListener("keydown", e => {
      if (e.key === "Escape" && sidebar.classList.contains("open")) {
        setMenu(false);
        menuToggle.focus();
      }
    });
    document.addEventListener("click", e => { if (!e.composedPath().includes(sidebar)) setMenu(false); });
    const navButtons = document.querySelectorAll(".nav-btn[data-view]");
    function switchView(name) {
      setMenu(false);
      navButtons.forEach((b) => {
        b.classList.toggle("active", b.dataset.view === name);
        if (b.dataset.view === name) b.setAttribute("aria-current", "page");
        else b.removeAttribute("aria-current");
      });
      ["new", "local", "cloud", "profile", "account"].forEach((v) => {
        document.getElementById("view-" + v).classList.toggle("hidden", v !== name);
      });
      document.querySelectorAll(".main > .hidden video").forEach(video => video.pause());
      document.dispatchEvent(new Event("bugbrief:view"));
      window.scrollTo(0,0);
      const heading = document.querySelector("#view-" + name + " h1");
      heading.tabIndex = -1;
      heading.focus({preventScroll: true});
      if (name === "local") renderLocalList();
      if (name === "cloud") renderCloudList();
      if (name === "profile") syncProfileFromServer();
    }
    navButtons.forEach((b) => b.addEventListener("click", () => switchView(b.dataset.view)));
    document.getElementById("sb-user-chip").addEventListener("click", () => {
      switchView(localStorage.getItem("bugbrief_token") ? "profile" : "account");
    });
    document.getElementById("prof-go-login").addEventListener("click", () => switchView("account"));
    document.getElementById("btn-open-profile").addEventListener("click", () => switchView("profile"));

    fetch("/health").then((r) => r.json()).then((d) => {
      document.getElementById("health-text").textContent = d.database === "neon-postgres" ? "Neon conectado" : "Online (local)";
    }).catch(() => {
      document.getElementById("health-dot").classList.add("offline");
      document.getElementById("health-text").textContent = "Offline";
    });

    // IndexedDB local database
    function openDB() {
      return new Promise((resolve, reject) => {
        const req = indexedDB.open("bugbrief_local_db", 1);
        req.onupgradeneeded = () => {
          const db = req.result;
          if (!db.objectStoreNames.contains("reports")) db.createObjectStore("reports", { keyPath: "id" });
        };
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => reject(req.error);
      });
    }
    async function saveLocalReport(record) {
      const db = await openDB();
      return new Promise((resolve, reject) => {
        const tx = db.transaction("reports", "readwrite");
        tx.objectStore("reports").put(record);
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
      });
    }
    async function deleteLocalReport(id) {
      const db = await openDB();
      return new Promise((resolve, reject) => {
        const tx = db.transaction("reports", "readwrite");
        tx.objectStore("reports").delete(id);
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error);
      });
    }
    async function listLocalReports() {
      const db = await openDB();
      return new Promise((resolve, reject) => {
        const tx = db.transaction("reports", "readonly");
        const req = tx.objectStore("reports").getAll();
        req.onsuccess = () => resolve(req.result || []);
        req.onerror = () => reject(req.error);
      });
    }

    // Visibility selector
    let selectedVis = "local";
    document.querySelectorAll('input[name="visibility"]').forEach((radio) => {
      radio.addEventListener("change", () => {
        selectedVis = radio.value;
        document.querySelectorAll(".vis-card").forEach((card) => {
          card.classList.toggle("selected", card.querySelector("input").checked);
        });
        const local = selectedVis === "local";
        document.getElementById("allowed-box").classList.toggle("hidden", selectedVis !== "private");
        document.getElementById("send-server").classList.toggle("hidden", local);
        document.getElementById("save-local").className = local ? "btn btn-primary" : "btn btn-ghost";
      });
    });

    // Video selection, drag-and-drop & recording
    let currentVideoBlob = null, currentVideoName = "";
    const fileInput = document.getElementById("video-file");
    const dz = document.getElementById("dropzone");
    const removeFile = document.getElementById("remove-file");
    const recStart = document.getElementById("rec-start");
    const recStop = document.getElementById("rec-stop");
    const timer = recStop.querySelector("time");
    function attachMedia(blob, name = "") {
      currentVideoBlob = blob;
      currentVideoName = name;
      const label = document.getElementById("video-label");
      const info = document.getElementById("file-info");
      const video = document.getElementById("video-preview");
      const image = document.getElementById("image-preview");
      for (const el of [video, image]) {
        if (el.src) URL.revokeObjectURL(el.src);
        el.removeAttribute("src");
        el.classList.add("hidden");
      }
      video.load();
      fileInput.value = "";
      removeFile.classList.toggle("hidden", !blob);
      dz.classList.toggle("attached", !!blob);
      if (!blob) {
        label.dataset.i18n = "drop_title";
        info.dataset.i18n = "drop_sub";
        label.textContent = window.bbT("drop_title");
        info.textContent = window.bbT("drop_sub");
        return;
      }
      delete label.dataset.i18n;
      delete info.dataset.i18n;
      label.textContent = name;
      info.textContent = (blob.size / 1048576).toLocaleString(document.documentElement.lang, { maximumFractionDigits: 2 }) + " MB";
      const preview = blob.type.startsWith("video/") ? video : image;
      image.alt = name;
      preview.src = URL.createObjectURL(blob);
      preview.classList.remove("hidden");
    }
    function pickFile(file) {
      if (!file || fileInput.disabled) return;
      if (!/^(video|image)\//.test(file.type)) { toast(window.bbT("drop_sub"), true); return; }
      attachMedia(file, file.name);
    }
    removeFile.addEventListener("click", async () => {
      if (await feedback.confirmRemoval("file", currentVideoName)) {
        attachMedia(null);
        fileInput.focus();
      }
    });
    fileInput.addEventListener("change", () => pickFile(fileInput.files[0]));
    ["dragenter", "dragover"].forEach(ev => dz.addEventListener(ev, e => {
      e.preventDefault();
      if (!fileInput.disabled) dz.classList.add("drag");
    }));
    dz.addEventListener("dragleave", () => dz.classList.remove("drag"));
    dz.addEventListener("drop", e => {
      e.preventDefault();
      dz.classList.remove("drag");
      pickFile(e.dataTransfer.files[0]);
    });

    if (!navigator.mediaDevices?.getDisplayMedia || !window.MediaRecorder) {
      recStart.classList.add("hidden");
    }
    recStart.addEventListener("click", async () => {
      let stream, interval;
      const actions = document.querySelector(".action-bar");
      recStart.disabled = true;
      function finish() {
        clearInterval(interval);
        actions.classList.remove("hidden");
        sidebar.classList.remove("recording");
        stream?.getTracks().forEach(t => t.stop());
        fileInput.disabled = removeFile.disabled = recStart.disabled = false;
        recStart.classList.remove("hidden");
        recStop.classList.add("hidden");
      }
      try {
        stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true });
        const recorder = new MediaRecorder(stream, { mimeType: "video/webm" });
        const chunks = [];
        recorder.ondataavailable = ev => { if (ev.data.size) chunks.push(ev.data); };
        recorder.onstop = () => {
          finish();
          if (chunks.length) attachMedia(new Blob(chunks, { type: "video/webm" }), "bugbrief-" + Date.now() + ".webm");
        };
        const stop = () => { if (recorder.state !== "inactive") recorder.stop(); };
        recStop.onclick = stop;
        stream.getVideoTracks()[0].onended = stop;
        recorder.start();
        actions.classList.add("hidden");
        sidebar.classList.add("recording");
        const start = Date.now();
        timer.textContent = "00:00";
        interval = setInterval(() => {
          const seconds = Math.floor((Date.now() - start) / 1000);
          timer.textContent = [Math.floor(seconds / 60), seconds % 60].map(n => String(n).padStart(2, "0")).join(":");
        }, 1000);
        fileInput.disabled = removeFile.disabled = true;
        recStart.classList.add("hidden");
        recStop.classList.remove("hidden");
      } catch (err) {
        finish();
        if (err.name !== "NotAllowedError") toast("Gravação indisponível. Anexe um vídeo ou uma imagem.", true);
      }
    });

    function buildSession() {
      const now = new Date().toISOString();
      const rawSteps = document.getElementById("steps").value
        .split("\n").map((s) => s.trim()).filter(Boolean)
        .map((summary, i) => ({ id: "st-" + (i + 1), timestamp: now, kind: "note", summary, included: true }));
      const allowed = selectedVis === "private" ? document.getElementById("allowed-emails").value
        .split(",").map((e) => e.trim().toLowerCase()).filter(Boolean) : [];
      return {
        id: "app-" + Date.now().toString(36),
        created_at: now, updated_at: now, status: "stopped",
        title: document.getElementById("title").value.trim() || "Bug capturado no BugBrief",
        description: document.getElementById("description").value.trim(),
        expected_result: document.getElementById("expected").value.trim(),
        actual_result: document.getElementById("actual").value.trim(),
        environment: {
          os: navigator.platform || "Mobile/Desktop",
          language: navigator.language,
          viewport: `${window.innerWidth}x${window.innerHeight}`,
          user_agent: navigator.userAgent,
          url: location.href,
        },
        steps: rawSteps, logs: [], attachments: [],
        sections: { description: true, expected_actual: true, steps: true, environment: true, logs: true, evidence: true },
        visibility: selectedVis,
        access_policy: { allowed_emails: allowed },
      };
    }

    document.getElementById("save-local").addEventListener("click", async event => {
      const button = event.currentTarget;
      button.disabled = true;
      button.setAttribute("aria-busy", "true");
      try {
        const session = buildSession();
        await saveLocalReport({ id: session.id, session, videoBlob: currentVideoBlob, videoName: currentVideoName, savedAt: new Date().toISOString(), remoteUrl: null });
        toast("Relatório salvo neste dispositivo.");
        renderLocalList();
      } catch {
        toast("Falha ao salvar. Verifique o espaço disponível no dispositivo.", true);
      } finally {
        button.disabled = false;
        button.removeAttribute("aria-busy");
      }
    });

    document.getElementById("send-server").addEventListener("click", async () => {
      const session = buildSession();
      if (session.visibility === "local") {
        toast("Selecione 'Privado' ou 'Público' acima para enviar ao site.", true);
        return;
      }
      const token = localStorage.getItem("bugbrief_token");
      if (!token) {
        toast("Entre ou crie uma conta na aba 'Conta & Servidor'.", true);
        switchView("account");
        return;
      }
      const sendButton = document.getElementById("send-server");
      const videoBlob = currentVideoBlob, videoName = currentVideoName;
      const res = await feedback.send(sendButton, "/api/reports", {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: "Bearer " + token },
        body: JSON.stringify({ session, visibility: session.visibility, allowed_emails: session.access_policy.allowed_emails }),
      });
      if (!res || res.status === 429) return;
      const data = await res.json();
      if (!res.ok) { toast(data.error || "Erro ao enviar relatório.", true); return; }
      sendButton.disabled = true;
      sendButton.setAttribute("aria-busy","true");
      const relUrl = data.share_token ? `/r/${data.id}?invite=${data.share_token}` : `/r/${data.id}`;
      let attached = !videoBlob;
      if (videoBlob) {
        toast("Enviando anexo…");
        const form = new FormData();
        form.append("file", videoBlob, videoName);
        try {
          const up = await fetch(`/api/reports/${data.id}/media`, { method:"POST", headers:{ Authorization:"Bearer " + token }, body:form });
          attached = up.ok;
        } catch { attached = false; }
      }
      try {
        await saveLocalReport({ id:session.id, session, videoBlob, videoName, savedAt:new Date().toISOString(), remoteUrl:relUrl });
        renderLocalList();
      } catch {
        toast(attached ? "Publicado, mas não foi possível salvar uma cópia local." : "Publicado sem anexo. Falha ao salvar a cópia local.", true);
        sendButton.disabled = false;
        sendButton.removeAttribute("aria-busy");
        return;
      }
      if (!attached) {
        toast("Publicado sem o anexo. A cópia completa está em Salvos no app.", true);
        sendButton.disabled = false;
        sendButton.removeAttribute("aria-busy");
        return;
      }
      toast("Enviado com sucesso! Abrindo relatório...");
      setTimeout(() => { location.href = relUrl; }, 900);
    });

    // Auth & Profile Management
    let authMode = "login";
    let currentProfile = null;
    try {
      const saved = localStorage.getItem("bugbrief_profile");
      if (saved) currentProfile = JSON.parse(saved);
    } catch {}

    function renderAvatarInto(el, avatarUrl, fallbackText) {
      if (!el) return;
      el.textContent = "";
      if (avatarUrl && String(avatarUrl).startsWith("/api/users/")) {
        const img = document.createElement("img");
        img.src = avatarUrl;
        img.alt = fallbackText || "Avatar";
        el.appendChild(img);
      } else {
        const ch = (fallbackText || "?").trim().charAt(0).toUpperCase() || "?";
        el.textContent = ch;
      }
    }

    function setAuthMode(mode) {
      authMode = mode;
      const isReg = mode === "register";
      document.getElementById("tab-login").setAttribute("aria-pressed", String(!isReg));
      document.getElementById("tab-register").setAttribute("aria-pressed", String(isReg));
      document.getElementById("tab-login").classList.toggle("active", !isReg);
      document.getElementById("tab-register").classList.toggle("active", isReg);
      document.getElementById("auth-name-field").classList.toggle("hidden", !isReg);
      document.getElementById("auth-confirm-field").classList.toggle("hidden", !isReg);
      document.getElementById("pw-strength-wrap").classList.toggle("hidden", !isReg);
      document.getElementById("auth-name").required = isReg;
      document.getElementById("auth-pass-confirm").required = isReg;
      document.getElementById("auth-pass").setAttribute("autocomplete", isReg ? "new-password" : "current-password");
      const subBtn = document.getElementById("auth-submit-btn");
      subBtn.setAttribute("data-i18n", isReg ? "btn_register" : "btn_login");
      subBtn.textContent = window.bbT ? window.bbT(isReg ? "btn_register" : "btn_login") : (isReg ? "Criar conta" : "Entrar");
    }
    document.getElementById("tab-login").addEventListener("click", () => setAuthMode("login"));
    document.getElementById("tab-register").addEventListener("click", () => setAuthMode("register"));

    document.getElementById("toggle-auth-pass").addEventListener("click", () => {
      const inp = document.getElementById("auth-pass");
      const btn = document.getElementById("toggle-auth-pass");
      const show = inp.type === "password";
      inp.type = show ? "text" : "password";
      btn.textContent = show ? "Ocultar" : "Ver";
    });

    document.getElementById("auth-pass").addEventListener("input", (e) => {
      const val = e.target.value || "";
      let score = 0;
      if (val.length >= 8) score++;
      if (val.length >= 12) score++;
      if (/[A-Z]/.test(val) && /[a-z]/.test(val)) score++;
      if (/[0-9]/.test(val)) score++;
      if (/[^A-Za-z0-9]/.test(val)) score++;
      const bar = document.getElementById("pw-strength-bar");
      const txt = document.getElementById("pw-strength-text");
      const pct = Math.min(100, score * 20);
      bar.style.width = pct + "%";
      if (score <= 2) { bar.style.background = "#ff5a5f"; txt.textContent = "Senha fraca (use letras, números e símbolos)"; }
      else if (score <= 3) { bar.style.background = "#f5b841"; txt.textContent = "Senha razoável"; }
      else { bar.style.background = "#71fa4c"; txt.textContent = "Senha forte"; }
    });

    function saveLocalProfile(p) {
      currentProfile = p;
      if (p) {
        localStorage.setItem("bugbrief_profile", JSON.stringify(p));
        if (p.email) localStorage.setItem("bugbrief_email", p.email);
      } else {
        localStorage.removeItem("bugbrief_profile");
        localStorage.removeItem("bugbrief_email");
      }
    }

    function updateProfilePreview(name, email, bio, website, avatarUrl) {
      const safeName = (name || "").trim() || email || "Usuário";
      renderAvatarInto(document.getElementById("preview-avatar"), avatarUrl, safeName);
      renderAvatarInto(document.getElementById("editor-avatar"), avatarUrl, safeName);
      renderAvatarInto(document.getElementById("acc-avatar"), avatarUrl, safeName);
      renderAvatarInto(document.getElementById("sb-avatar"), avatarUrl, safeName);

      document.getElementById("preview-name").textContent = safeName;
      document.getElementById("preview-email").textContent = email || "";
      document.getElementById("prof-avatar-remove").classList.toggle("hidden", !avatarUrl);

      const bioEl = document.getElementById("preview-bio");
      const cleanBio = (bio || "").trim();
      bioEl.textContent = cleanBio;
      bioEl.classList.toggle("hidden", !cleanBio);

      const siteEl = document.getElementById("preview-site");
      const siteLbl = document.getElementById("preview-site-label");
      const cleanSite = (website || "").trim();
      if (cleanSite && (cleanSite.startsWith("https://") || cleanSite.startsWith("http://"))) {
        siteEl.href = cleanSite;
        try { siteLbl.textContent = new URL(cleanSite).hostname.replace(/^www\./, ""); }
        catch { siteLbl.textContent = cleanSite; }
        siteEl.classList.remove("hidden");
      } else {
        siteEl.classList.add("hidden");
      }
    }

    function populateProfileForm(p) {
      if (!p) return;
      document.getElementById("prof-name").value = p.name || "";
      document.getElementById("prof-bio").value = p.bio || "";
      document.getElementById("prof-website").value = p.website || "";
      document.getElementById("prof-bio-count").textContent = `${(p.bio || "").length} / 400`;
      updateProfilePreview(p.name, p.email, p.bio, p.website, p.avatar_url);
    }

    function refreshAuthUI() {
      const hasToken = !!localStorage.getItem("bugbrief_token");
      const email = (currentProfile && currentProfile.email) || localStorage.getItem("bugbrief_email") || "";
      const name = (currentProfile && currentProfile.name) || email || "Visitante";
      const avatarUrl = (currentProfile && currentProfile.avatar_url) || null;

      document.getElementById("sb-user-name").textContent = hasToken ? name : "Visitante";
      document.getElementById("auth-summary").textContent = hasToken ? email : "Modo local";
      renderAvatarInto(document.getElementById("sb-avatar"), hasToken ? avatarUrl : null, hasToken ? name : "?");
      if (!hasToken) document.getElementById("cloud-list").replaceChildren();
      if (!hasToken) document.getElementById("sb-avatar").innerHTML = '<svg class="ico"><use href="#ci-user-01"/></svg>';

      document.getElementById("logged-out-box").classList.toggle("hidden", hasToken);
      document.getElementById("logged-in-box").classList.toggle("hidden", !hasToken);
      document.getElementById("security-password-card").classList.toggle("hidden", !hasToken);
      document.getElementById("profile-logged-out").classList.toggle("hidden", hasToken);
      document.getElementById("profile-logged-in").classList.toggle("hidden", !hasToken);

      if (hasToken) {
        document.getElementById("logged-name").textContent = name;
        document.getElementById("logged-email").textContent = email;
        populateProfileForm(currentProfile || { name, email, bio: "", website: "", avatar_url: null });
      }
    }

    async function syncProfileFromServer() {
      const token = localStorage.getItem("bugbrief_token");
      if (!token) { refreshAuthUI(); return; }
      try {
        const res = await fetch("/api/account/me", { headers: { Authorization: "Bearer " + token } });
        if (token !== localStorage.getItem("bugbrief_token")) return;
        if (res.status === 401) {
          localStorage.removeItem("bugbrief_token");
          saveLocalProfile(null);
          refreshAuthUI();
          return;
        }
        if (res.ok) {
          const data = await res.json();
          saveLocalProfile(data);
          refreshAuthUI();
        }
      } catch {}
    }

    document.getElementById("auth-form").addEventListener("submit", async (e) => {
      e.preventDefault();
      const email = document.getElementById("auth-email").value.trim();
      const password = document.getElementById("auth-pass").value;
      const name = document.getElementById("auth-name").value.trim();

      if (authMode === "register") {
        const confirmPw = document.getElementById("auth-pass-confirm").value;
        if (password !== confirmPw) {
          toast("As senhas não coincidem.", true);
          return;
        }
        if (!name) {
          toast("Informe seu nome para criar a conta.", true);
          return;
        }
      }

      const endpoint = authMode === "register" ? "/api/auth/register" : "/api/auth/login";
      const payload = authMode === "register" ? { name, email, password } : { email, password };

      const res = await feedback.send(document.getElementById("auth-submit-btn"), endpoint, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      if (!res || res.status === 429) return;
      document.getElementById("auth-pass").value = "";
      document.getElementById("auth-pass-confirm").value = "";
      let data;
      try { data = await bbAuth.complete(res, await res.json()); } catch (err) { toast(err.message, true); return; }
      if (!data) return;
      localStorage.setItem("bugbrief_token", data.token);
      saveLocalProfile({
        user_id: data.user_id,
        email: data.email,
        name: data.name,
        bio: data.bio || "",
        website: data.website || "",
        avatar_url: data.avatar_url || null,
      });
      document.getElementById("auth-pass").value = "";
      document.getElementById("auth-pass-confirm").value = "";
      refreshAuthUI();
      toast(authMode === "register" ? "Conta criada! Personalize seu perfil." : "Login realizado com sucesso!");
      if (authMode === "register") switchView("profile");
    });

    document.getElementById("btn-logout").addEventListener("click", () => {
      localStorage.removeItem("bugbrief_token");
      saveLocalProfile(null);
      refreshAuthUI();
      toast("Você saiu da conta.");
    });

    document.getElementById("btn-logout-all").addEventListener("click", async () => {
      const token = localStorage.getItem("bugbrief_token");
      if (!token) return;
      const res = await fetch("/api/auth/logout-all", {
        method: "POST",
        headers: { Authorization: "Bearer " + token },
      });
      localStorage.removeItem("bugbrief_token");
      saveLocalProfile(null);
      refreshAuthUI();
      toast(res.ok ? "Todas as sessões foram revogadas com segurança." : "Sessão encerrada localmente.");
    });

    document.getElementById("change-password-form").addEventListener("submit", async (e) => {
      e.preventDefault();
      const token = localStorage.getItem("bugbrief_token");
      if (!token) return;
      const current_password = document.getElementById("curr-pass").value;
      const new_password = document.getElementById("new-pass").value;
      const confirm_new = document.getElementById("new-pass-confirm").value;
      if (new_password !== confirm_new) {
        toast("A confirmação da nova senha não coincide.", true);
        return;
      }
      const res = await feedback.send(document.querySelector("#change-password-form [type=submit]"), "/api/auth/password", {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: "Bearer " + token },
        body: JSON.stringify({ current_password, new_password }),
      });
      if (!res || res.status === 429) return;
      const data = await res.json();
      if (!res.ok) { toast(data.error || "Erro ao alterar senha.", true); return; }
      if (data.token) localStorage.setItem("bugbrief_token", data.token);
      document.getElementById("curr-pass").value = "";
      document.getElementById("new-pass").value = "";
      document.getElementById("new-pass-confirm").value = "";
      toast("Senha atualizada! Sessões antigas foram revogadas.");
    });

    // Live profile preview & saving
    ["prof-name", "prof-bio", "prof-website"].forEach((id) => {
      document.getElementById(id).addEventListener("input", () => {
        const bioVal = document.getElementById("prof-bio").value;
        document.getElementById("prof-bio-count").textContent = `${bioVal.length} / 400`;
        updateProfilePreview(
          document.getElementById("prof-name").value,
          (currentProfile && currentProfile.email) || "",
          bioVal,
          document.getElementById("prof-website").value,
          (currentProfile && currentProfile.avatar_url) || null
        );
      });
    });

    document.getElementById("profile-form").addEventListener("submit", async (e) => {
      e.preventDefault();
      const token = localStorage.getItem("bugbrief_token");
      if (!token) { switchView("account"); return; }
      const name = document.getElementById("prof-name").value.trim();
      const bio = document.getElementById("prof-bio").value.trim();
      const website = document.getElementById("prof-website").value.trim();
      const res = await feedback.send(document.getElementById("prof-save-btn"), "/api/account/profile", {
        method: "PATCH",
        headers: { "Content-Type": "application/json", Authorization: "Bearer " + token },
        body: JSON.stringify({ name, bio, website }),
      });
      if (!res || res.status === 429) return;
      const data = await res.json();
      if (!res.ok) { toast(data.error || "Erro ao salvar perfil.", true); return; }
      saveLocalProfile(data);
      refreshAuthUI();
      toast("Perfil atualizado com sucesso!");
    });

    document.getElementById("prof-avatar-input").addEventListener("change", async (e) => {
      const file = e.target.files[0];
      e.target.value = "";
      if (!file) return;
      if (file.size > 2 * 1024 * 1024) {
        toast("A imagem deve ter no máximo 2 MB.", true);
        return;
      }
      const token = localStorage.getItem("bugbrief_token");
      if (!token) return;
      const form = new FormData();
      form.append("file", file, file.name);
      toast("Enviando foto de perfil...");
      const res = await feedback.send(document.getElementById("prof-avatar-input"), "/api/account/avatar", {
        method: "POST",
        headers: { Authorization: "Bearer " + token },
        body: form,
      });
      if (!res || res.status === 429) return;
      const data = await res.json();
      if (!res.ok) { toast(data.error || "Falha ao enviar foto.", true); return; }
      if (currentProfile) {
        currentProfile.avatar_url = data.avatar_url;
        saveLocalProfile(currentProfile);
      }
      refreshAuthUI();
      toast("Foto de perfil atualizada!");
    });

    document.getElementById("prof-avatar-remove").addEventListener("click", async (e) => {
      const token = localStorage.getItem("bugbrief_token");
      if (!token) return;
      if (!await feedback.confirmRemoval("avatar")) return;
      const res = await feedback.send(document.getElementById("prof-avatar-remove"), "/api/account/avatar", {
        method: "DELETE",
        headers: { Authorization: "Bearer " + token },
      });
      if (!res) return;
      if (!res.ok) { toast("Erro ao remover foto.", true); return; }
      if (currentProfile) {
        currentProfile.avatar_url = null;
        saveLocalProfile(currentProfile);
      }
      refreshAuthUI();
      toast("Foto de perfil removida.");
    });

    async function renderCloudList() {
      const list = document.getElementById("cloud-list");
      const token = localStorage.getItem("bugbrief_token");
      if (!token) {
        feedback.state(list, feedback.t("cloud_h1") + " " + feedback.t("cloud_h2"), feedback.t("prof_go_login"), () => switchView("account"));
        return;
      }
      feedback.loading(list);
      let items;
      try {
        const res = await fetch("/api/reports", { headers: { Authorization: "Bearer " + token } });
        if (!res.ok) throw Error();
        items = (await res.json()).reports || [];
        if (token !== localStorage.getItem("bugbrief_token")) return;
      } catch {
        feedback.error(list, renderCloudList);
        return;
      }
      list.textContent = "";
      if (items.length === 0) {
        feedback.state(list, feedback.t("empty"), feedback.t("nav_new"), () => switchView("new"));
        return;
      }
      for (const item of items) {
        const card = document.createElement("div"); card.className = "lib-card";
        const h = document.createElement("h3"); h.textContent = item.title; card.appendChild(h);
        const meta = document.createElement("div"); meta.className = "lib-meta";
        const vis = document.createElement("span"); vis.className = "badge";
        vis.textContent = item.visibility === "private" ? "Privado" : "Público";
        const dt = document.createElement("span"); dt.textContent = new Date(item.created_at).toLocaleString("pt-BR");
        meta.append(vis, dt); card.appendChild(meta);
        const a = document.createElement("a");
        a.href = "/r/" + item.id;
        a.className = "btn btn-primary btn-sm";
        a.textContent = "Abrir vídeo e comentários";
        card.appendChild(a);
        list.appendChild(card);
      }
    }

    async function renderLocalList() {
      const list = document.getElementById("local-list");
      list.querySelectorAll("[src^='blob:']").forEach(el => URL.revokeObjectURL(el.src));
      feedback.loading(list);
      let items;
      try {
        items = (await listLocalReports()).sort((a, b) => (b.savedAt || "").localeCompare(a.savedAt || ""));
      } catch {
        feedback.error(list, renderLocalList);
        return;
      }
      document.getElementById("nav-local-count").textContent = String(items.length);
      document.getElementById("stat-total").textContent = String(items.length);
      document.getElementById("stat-videos").textContent = String(items.filter((i) => !!i.videoBlob).length);
      document.getElementById("stat-synced").textContent = String(items.filter((i) => !!i.remoteUrl).length);

      list.textContent = "";
      if (items.length === 0) {
        feedback.state(list, feedback.t("empty"), feedback.t("nav_new"), () => switchView("new"));
        return;
      }
      for (const item of items) {
        const card = document.createElement("div"); card.className = "lib-card";
        const h = document.createElement("h3"); h.textContent = item.session.title; card.appendChild(h);
        const meta = document.createElement("div"); meta.className = "lib-meta";
        const vis = document.createElement("span"); vis.className = "badge"; vis.dataset.i18n = ({ public:"vis_pub_t", private:"vis_priv_t", local:"vis_local_t" })[item.session.visibility] || "vis_local_t";
        vis.textContent = window.bbT(vis.dataset.i18n);
        const dt = document.createElement("span"); dt.textContent = new Date(item.savedAt).toLocaleString("pt-BR");
        meta.append(vis, dt); card.appendChild(meta);
        if (item.session.description) {
          const p = document.createElement("p"); p.style.margin = "0"; p.style.fontSize = "13px"; p.style.color = "var(--text-soft)";
          p.textContent = item.session.description; card.appendChild(p);
        }
        if (item.videoBlob && item.videoBlob.type && item.videoBlob.type.startsWith("video/")) {
          const v = document.createElement("video"); v.controls = true; v.playsInline = true; v.src = URL.createObjectURL(item.videoBlob);
          card.appendChild(v);
        } else if (item.videoBlob?.type.startsWith("image/")) {
          const img = document.createElement("img");
          img.className = "preview";
          img.alt = item.videoName;
          img.src = URL.createObjectURL(item.videoBlob);
          card.appendChild(img);
        }
        const foot = document.createElement("div"); foot.style.display = "flex"; foot.style.gap = "8px"; foot.style.flexWrap = "wrap";
        if (item.remoteUrl && (String(item.remoteUrl).startsWith("/r/") || String(item.remoteUrl).startsWith("https://") || String(item.remoteUrl).startsWith("http://"))) {
          const a = document.createElement("a"); a.href = item.remoteUrl; a.rel = "noopener noreferrer"; a.className = "btn btn-primary btn-sm"; a.textContent = "Abrir e comentar";
          foot.appendChild(a);
        }
        foot.append(feedback.button(feedback.t("details"), () => openLocalDetails(item)));
        const del = document.createElement("button"); del.className = "btn btn-danger btn-sm"; del.textContent = feedback.t("remove");
        del.addEventListener("click", async () => {
          if (!await feedback.confirmRemoval("report", item.session.title)) return;
          try {
            await deleteLocalReport(item.id);
            renderLocalList();
            toast("Relatório local removido.");
          } catch { toast("Não foi possível excluir o relatório.", true); }
        });
        foot.appendChild(del);
        card.appendChild(foot);
        list.appendChild(card);
      }
    }

    refreshAuthUI();
    syncProfileFromServer();
    renderLocalList();
  </script>
  <script>__GLOBAL_SEARCH__</script>
  <script>__LANDSCAPE__</script>
  __I18N_SCRIPT__
</body>
</html>"##;
