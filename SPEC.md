# BugBrief — Spec Técnica (Apps Desktop, Android, CLI & Servidor Neon)

**Objetivo:** Fechar com atrito mínimo o ciclo **capturar → revisar → exportar (ou sincronizar com vídeo)**, mantendo **privacidade local-first**, segurança endurecida (*hardened*) e saída de Markdown consistente entre App Desktop (Linux/Windows), App Android, CLI e Servidor.

---

## 1. Escopo Entregue

### A. Núcleo compartilhado (`crates/bugbrief-core`)
- **Schema único (`BugSession`)**: passos, ambiente, logs, evidências (screenshots/vídeos/arquivos), campos de revisão (*esperado vs. obtido*), toggles por seção/log, visibilidade (`local`, `private`, `public`) e `access_policy` (`allowed_emails`, `share_token`).
- **Redaction automática e idempotente**: mascara `Authorization`, cookies, query params sensíveis, credenciais em URLs, campos `password`/`email`/sensíveis, JWTs e tokens (`ghp_`, `github_pat_`, `sk-`, `xoxb-`, `AIza`, `AKIA`) antes de renderizar ou persistir.
- **Renderizadores compartilhados**: Markdown estruturado, GitHub (`issues/new?title=...&body=...` com guarda de tamanho de URL + payload REST API) e Discord (`≤ 2000` chars com truncamento inteligente preservando blocos de código + anexo `.md`).

### B. Apps Nativos Desktop (`crates/bugbrief-desktop`) & Android (`android/`)
- **Linux (`.AppImage`) e Windows x64 (`.exe` / `.zip`)**: janela nativa (`tao` + `wry` com GTK/WebKit2GTK no Linux e Edge WebView2 no Windows) com servidor local embutido em `127.0.0.1` por padrão (`BUGBRIEF_ALLOW_LAN=1` opcional para pareamento em rede local) e segredo HMAC CSPRNG persistido com permissão `0600`.
- **Android (`.apk`)**: WebView endurecida (`allowBackup="false"`, `setAllowFileAccess(false)`, `MIXED_CONTENT_NEVER_ALLOW`, validação de origem na ponte JavaScript e HTTPS obrigatório fora da LAN) com modo offline completo em IndexedDB (`offline_app.html`) e modo conectado ao servidor/comunidade.
- **Internacionalização (i18n)**: seletor instantâneo em 7 idiomas (`PT`, `EN`, `ES`, `FR`, `DE`, `IT`, `JA`) + modo automático por país/locale nas 3 versões do app.

### C. CLI Local-first (`crates/bugbrief-cli`)
- Armazena sessões em **SQLite local** (`~/.bugbrief/bugbrief.db`) e espelha JSON em `~/.bugbrief/sessions/<id>.json`; config em `~/.bugbrief/config.json` com permissões estritas (`0700`/`0600`), bloqueio de *path traversal* e exigência de `https://` fora de `localhost`/LAN.
- Comandos: `start`, `note`, `describe`, `attach`, `visibility`, `export --to github|discord|md`, `sync`, `status`, `list`, `config`.
- Bloqueia `sync` automaticamente se a sessão estiver marcada como `local`.

### D. Servidor + Banco Neon + Vídeos + Comunidade (`crates/bugbrief-server`)
- Backend **Axum + SQLx (PostgreSQL / Neon com TLS `rustls`)** e migrations SQL (`users`, `reports`, `report_access`, `media_assets`, `report_comments`).
- Vídeos ficam em storage de disco/volume (`STORAGE_DIR`, pronto para S3/R2) com allowlist estrita de MIME types (prevenindo Stored XSS), headers `nosniff` + CSP sandbox e streaming **HTTP 206 Range**.
- Controle de acesso estrito na API, nos comentários, no streaming de vídeo e no visualizador web (`/r/:id`): relatórios `private` só abrem para o criador, e-mails explicitamente autorizados ou link de convite CSPRNG de 256 bits.
- Rate limiting de autenticação, headers HTTP de segurança (`X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `CSP`) e CORS restrito.

---

## 2. Não-escopo (v2)
- Integração nativa com Jira, Linear e GitLab.
- Storage S3 / Cloudflare R2 pré-conectado (interface pronta; MVP usa disco local / volume Docker).
- Transcodificação automática de vídeo no servidor.

---

## 3. Decisões de Arquitetura & Segurança

| Tema | Decisão | Trade-off / Mitigação |
|---|---|---|
| **Banco de dados vs. Vídeos** | Metadados no **Neon Postgres**; vídeos em disco/storage | Evita estourar limite/custo do Neon e permite seek instantâneo via HTTP Range `206`. |
| **Privacidade por padrão** | Visibilidade default = `local` | Nada sai do dispositivo sem mudança explícita para `private`/`public` + ação de envio. |
| **Segurança de Mídia (`/media`)** | Allowlist de vídeo/imagem raster + `CSP sandbox` + `nosniff` | Impede execução de HTML/SVG/JS malicioso enviado como anexo (elimina Stored XSS). |
| **Superfície de Rede Desktop** | Bind default em `127.0.0.1` + `jwt_secret` CSPRNG `0600` | Outros dispositivos na mesma rede Wi-Fi não acessam o app sem `BUGBRIEF_ALLOW_LAN=1`. |
| **WebView Mobile (`android/`)** | `allowFileAccess=false` + filtro de origem + HTTPS fora da LAN | Protege tokens contra interceptação em redes públicas e isola `@JavascriptInterface`. |
