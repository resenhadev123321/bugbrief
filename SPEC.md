# BugBrief — Spec Técnica (MVP + Evolução Multiplataforma / Neon)

**Objetivo:** Fechar com atrito mínimo o ciclo **capturar → revisar → exportar (ou sincronizar com vídeo)**, mantendo **privacidade local-first** e saída de Markdown idêntica entre Extensão MV3, CLI e App PC/Celular.

---

## 1. Escopo Entregue

### A. Núcleo compartilhado (`crates/bugbrief-core` + `crates/bugbrief-wasm`)
- **Schema único (`BugSession`)**: passos, ambiente, logs, evidências (screenshots/vídeos/arquivos), campos de revisão (*esperado vs. obtido*), toggles por seção/log, visibilidade (`local`, `private`, `public`) e `access_policy` (`allowed_emails`, `share_token`).
- **Redaction automática**: mascara `Authorization`, cookies, query params sensíveis, credenciais em URLs, campos `password`/`email`/sensíveis, JWTs e tokens (`ghp_`, `github_pat_`, `sk-`, `xoxb-`) em duas camadas (na captura e antes de renderizar/persistir).
- **Renderizadores compartilhados**: Markdown estruturado, GitHub (`issues/new?title=...&body=...` com guarda de tamanho de URL + payload REST API) e Discord (`≤ 2000` chars com truncamento inteligente preservando blocos de código + anexo `.md`).
- **Compilação WASM sem fricção**: `bugbrief-wasm` expõe ABI enxuta em memória linear (`wasm32-unknown-unknown`), sem exigir `wasm-pack`.

### B. Extensão Chrome/Chromium MV3 (`extension/`)
- Permissões mínimas: `activeTab`, `scripting`, `storage`, `tabs` + CSP `'wasm-unsafe-eval'`.
- Captura via script `MAIN` (`fetch`, `XHR`, `console.error/warn`, `window.onerror`, `unhandledrejection`, headers `x-app-version`/`x-commit-sha`) + content script `ISOLATED` (cliques, inputs seguros, SPA nav, ambiente) + service worker (`tabs.onUpdated`, buffer circular de logs, pausar/retomar/descartar, screenshot opcional).
- Revisão em `review.html` com toggles por seção/log, edição de Markdown, pré-visualização segura contra XSS, exportação GitHub/Discord/MD e envio opcional com vídeo para o servidor BugBrief.
- Fluxo completo em **≤ 5 cliques**: ícone → *Iniciar* → (reproduzir) → ícone → *Parar e revisar* → *Exportar para GitHub*.

### C. CLI Local-first (`crates/bugbrief-cli`)
- Armazena sessões em **SQLite local** (`~/.bugbrief/bugbrief.db`) e espelha JSON em `~/.bugbrief/sessions/<id>.json`; config em `~/.bugbrief/config.json`.
- Comandos: `start`, `note`, `describe`, `attach`, `visibility`, `export --to github|discord|md`, `sync`, `status`, `list`, `config`.
- Bloqueia `sync` automaticamente se a sessão estiver marcada como `local`.

### D. Servidor + Banco Neon + Vídeos + App PC/Celular (`crates/bugbrief-server` + `app/tauri-config/`)
- Backend **Axum + SQLx (PostgreSQL / Neon com TLS `rustls`)** e migrations SQL (`users`, `reports`, `report_access`, `media_assets`).
- Vídeos ficam em storage de disco/objeto (`STORAGE_DIR`, pronto para S3/R2) com streaming **HTTP 206 Range**, nunca como BLOB gigante no banco.
- Controle de acesso estrito na API, no streaming de vídeo e no visualizador web (`/r/:id`): relatórios `private` só abrem para o criador, e-mails explicitamente autorizados ou link de convite assinado.
- **App instalável PC e Celular (`/app` PWA + `app/tauri-config/tauri.conf.json`)**: grava/anexa vídeos com explicação, mantém tudo offline em IndexedDB quando marcado como `local`, ou envia para o servidor privado/público.

---

## 2. Não-escopo (v2)
- Integração nativa com Jira, Linear e Slack.
- Storage S3 / Cloudflare R2 pré-conectado (interface pronta; MVP usa disco local / volume Docker).
- Captura via `chrome.debugger` (HAR completo de sub-recursos).
- Transcodificação automática de vídeo e gravação de tela nativa em iOS/Android fora da API do sistema.

---

## 3. Decisões de Arquitetura & Riscos

| Tema | Decisão | Trade-off / Mitigação |
|---|---|---|
| **Hook `MAIN` vs. `chrome.debugger`** | `chrome.scripting` (`MAIN` + `ISOLATED`) | Evita permissão intrusiva e banner amarelo do Chrome; não captura 404 de `<img>`/`<script>` estáticos. |
| **Popup + `review.html` vs. Side Panel** | Popup enxuto + aba `review.html` | Mantém apenas as 4 permissões mínimas (`activeTab`, `scripting`, `storage`, `tabs`) e tela cheia para revisão. |
| **WASM ABI pura vs. `wasm-pack`** | ABI em memória linear (`bugbrief-wasm`) | Compila direto com `cargo build --target wasm32-unknown-unknown`, sem instalar `wasm-pack` ou conflitos de versão. |
| **Banco de dados vs. Vídeos** | Metadados no **Neon Postgres**; vídeos em disco/storage | Evita estourar limite/custo do Neon e permite seek instantâneo via HTTP Range `206`. |
| **Privacidade por padrão** | Visibilidade default = `local` | Nada sai do dispositivo sem mudança explícita para `private`/`public` + ação de envio. |
| **Navegação cross-origin com `activeTab`** | Service worker registra URLs via `tabs.onUpdated` | Passos de navegação continuam sendo registrados mesmo se o Chrome restringir reinjeção em outra origem. |
