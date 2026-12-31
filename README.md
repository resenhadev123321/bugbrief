<p align="center">
  <img src="assets/logo.png" alt="BugBrief Logo" width="128" />
</p>

<h1 align="center">BugBrief</h1>

<p align="center">
  <strong>Transforme a coleta de contexto de bugs em relatórios completos com vídeo, privacidade <em>local-first</em>, redaction automática e ajuda da comunidade.</strong>
</p>

<p align="center">
  Rust · WebAssembly · Chrome MV3 · Linux AppImage · Windows x64 · Android APK · Neon PostgreSQL · Coolicons
</p>

---

## Downloads (Release `v0.1.0`)

Baixe a versão pronta para o seu sistema em [**Releases**](https://github.com/resenhadev123321/bugbrief/releases/tag/v0.1.0):

| Plataforma | Arquivo | Observação |
|---|---|---|
| **Linux (64-bit)** | [`BugBrief_0.1.0_amd64.AppImage`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.0/BugBrief_0.1.0_amd64.AppImage) | App nativo GTK/WebKit2GTK (Wayland e X11) |
| **Windows (64-bit)** | [`BugBrief_0.1.0_windows_x64.exe`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.0/BugBrief_0.1.0_windows_x64.exe) / [`.zip`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.0/BugBrief_0.1.0_windows_x64.zip) | Executável GUI nativo (Edge WebView2, sem CMD) |
| **Android (7.0–15)** | [`BugBrief_0.1.0_android.apk`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.0/BugBrief_0.1.0_android.apk) | Modo online (Neon/comunidade) + modo offline local |
| **Chrome / Edge / Brave** | [`BugBrief_0.1.0_chrome_extension.zip`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.0/BugBrief_0.1.0_chrome_extension.zip) | Descompacte e carregue em `chrome://extensions` |

---

## O que é o BugBrief?

Reportar bugs bem costuma ser lento e frustrante: lembrar passos de reprodução, coletar sistema operacional, navegador, versão do app, erros de console, falhas de rede, gravar vídeo e ainda mascarar tokens ou senhas antes de postar.

O **BugBrief** elimina esse atrito fechando o ciclo completo — **capturar → revisar → exportar ou compartilhar com vídeo** — em um único ecossistema construído em **Rust** com saída idêntica entre todas as plataformas:

- **App Desktop Linux (`BugBrief_0.1.0_amd64.AppImage`)** — janela nativa (GTK / WebKit2GTK) com servidor embutido e zero terminal.
- **App Desktop Windows (`BugBrief_0.1.0_windows_x64.exe` / `.zip`)** — executável nativo GUI (Edge WebView2, sem janela preta de CMD) com ícone `.ico` embutido.
- **App Celular Android (`BugBrief_0.1.0_android.apk`)** — funciona **100% offline** no aparelho (salvando vídeos e explicações localmente) ou conectado ao seu servidor BugBrief para enviar ao **Neon** e participar da comunidade.
- **Extensão Chrome / Edge / Brave (Manifest V3)** — captura passos (cliques, navegações, inputs seguros), ambiente, erros de console, falhas `fetch`/`XHR` e screenshots em **≤ 5 cliques**, renderizando com o mesmo núcleo Rust compilado para **WebAssembly**.
- **CLI (`bugbrief`)** — salva sessões em **SQLite local** (`~/.bugbrief/bugbrief.db`) e espelha em `~/.bugbrief/sessions/*.json`, com exportação para GitHub Issues, Discord e Markdown genérico.
- **Servidor & Site (`bugbrief-server`)** — backend **Axum + Neon PostgreSQL** com controle de acesso estrito (`local` / `private` / `public`), streaming de vídeo **HTTP 206 Range**, página pública de busca **`/explorar`** e **comentários da comunidade com marcação de segundo no vídeo e selo de solução**.

---

## Arquitetura do Monorepo

```mermaid
flowchart TB
    Core["crates/bugbrief-core (Rust puro)<br/>Schema único · Redaction · Passos · MD / GitHub / Discord"]
    Wasm["crates/bugbrief-wasm (WASM)<br/>ABI linear sem wasm-pack"]

    Ext["extension/ (Chrome MV3 + TS)<br/>Captura · Revisão · Exportação"]
    CLI["crates/bugbrief-cli (Rust)<br/>SQLite local · ~/.bugbrief/sessions · Sync"]
    Server["crates/bugbrief-server (Axum + Neon)<br/>API · Vídeos HTTP 206 · /app · /explorar · /r/:id · Comentários"]
    Desktop["crates/bugbrief-desktop (tao + wry)<br/>Linux AppImage & Windows .exe"]
    Android["android/ (Java + WebView)<br/>APK Android (Online + Offline local)"]

    Neon[("Neon PostgreSQL<br/>users · reports · report_access<br/>media_assets · report_comments")]
    Media[("Storage de Vídeos<br/>Disco local / Volume Docker")]

    Core --> Wasm --> Ext
    Core --> CLI
    Core --> Server
    Server --> Desktop
    Server -.->|Wi-Fi ou URL pública| Android
    CLI -.->|sync opcional| Server
    Ext -.->|envio opcional| Server
    Server --> Neon
    Server --> Media
```

---

## Estrutura de Pastas

```text
bugbrief/
├── Cargo.toml                             # Cargo workspace (5 crates Rust)
├── SPEC.md                                # Spec técnica (escopo, não-escopo, decisões e riscos)
├── Dockerfile                             # Imagem de produção do bugbrief-server
├── docker-compose.yml                     # Deploy com Neon OU 100% self-hosted (Postgres local)
├── .env.example                           # Modelo de variáveis (DATABASE_URL, JWT_SECRET, STORAGE_DIR)
├── assets/
│   ├── logo.png                           # Logo oficial arredondada (512x512)
│   └── logo.ico                           # Ícone multi-resolução Windows (16..256px)
├── crates/
│   ├── bugbrief-core/                     # Schema BugSession, redaction, passos, MD/GitHub/Discord
│   ├── bugbrief-wasm/                     # Wrapper WebAssembly do bugbrief-core
│   ├── bugbrief-cli/                      # CLI `bugbrief` (SQLite + JSON + export + sync)
│   ├── bugbrief-server/                   # Axum + SQLx (Neon) + migrations + UI verde/preto + Coolicons
│   │   └── migrations/
│   │       ├── 0001_initial.sql           # users, reports, report_access, media_assets
│   │       └── 0002_comments.sql          # report_comments (timestamps de vídeo + soluções)
│   └── bugbrief-desktop/                  # App nativo Linux (AppImage) & Windows (.exe)
├── extension/                             # Extensão Chrome/Chromium MV3 (TypeScript + esbuild + WASM)
├── android/                               # Projeto Android nativo (MainActivity + modo offline local)
├── app/tauri-config/                      # Configuração base para empacotamento Tauri 2
├── scripts/
│   ├── build-all.sh                       # Build completo: Rust + WASM + Extensão + testes de paridade
│   ├── build-appimage.sh                  # Gera target/BugBrief_0.1.0_amd64.AppImage
│   ├── build-windows.sh                   # Gera target/BugBrief_0.1.0_windows_x64.exe e .zip (cargo-xwin)
│   └── build-apk.sh                       # Gera e assina target/BugBrief_0.1.0_android.apk
└── tests/
    ├── fixtures/sample-session.json       # Fixture compartilhada entre CLI e Extensão WASM
    └── parity.test.mjs                    # Valida saída byte-a-byte idêntica entre CLI e WASM
```

---

## Privacidade & Redaction em Primeiro Lugar

- **Local-first por padrão:** toda sessão nasce como **`local`** — nada sai do dispositivo automaticamente. O comando `bugbrief sync` e os botões de envio **recusam** enviar sessões marcadas como `local`.
- **Redaction automática em duas camadas** (na captura e antes de persistir/renderizar — inclusive em comentários da comunidade e arquivos anexados):
  - Headers `Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, `X-Auth-Token`.
  - Query params sensíveis (`token`, `access_token`, `api_key`, `secret`, `password`, `jwt`, `session`, `email`, etc.) e credenciais em URLs (`user:pass@host`).
  - Campos de formulário `password`, `email`, `hidden` e nomes sensíveis (`senha`, `cpf`, `card`, `cvv`, `otp`) têm seus valores **nunca gravados** (`valor omitido`).
  - Padrões inline de JWT (`eyJ...`), tokens (`ghp_`, `github_pat_`, `sk-`, `xoxb-`, `AIza`, `AKIA`) e e-mails (`[REDACTED_EMAIL]`).
- **Controle de acesso estrito no servidor:**
  - `local` → rejeitado pela API remota (fica só no aparelho).
  - `private` → apenas o criador, os **e-mails explicitamente autorizados** em `report_access` ou quem possuir o link de convite (`?invite=...`) pode ler o relatório, listar/enviar comentários ou fazer streaming do vídeo.
  - `public` → aparece em `/explorar` para busca e ajuda da comunidade.

---

## Como Configurar o Banco Neon (PostgreSQL Serverless)

> **Segurança:** o app, celular e extensão **nunca** falam diretamente com o Neon. Apenas o `bugbrief-server` conecta ao banco usando a `DATABASE_URL` guardada no `.env` do servidor (com TLS `sslmode=require`).

1. Crie um projeto gratuito em [neon.tech](https://neon.tech) e copie a **Connection String** PostgreSQL.
2. Copie o modelo de variáveis e preencha sua `DATABASE_URL` e um `JWT_SECRET` forte:
   ```bash
   cp .env.example .env
   ```
   Exemplo de `.env`:
   ```env
   DATABASE_URL=postgresql://USER:PASSWORD@ep-seu-projeto.aws.neon.tech/neondb?sslmode=require
   BIND_ADDR=0.0.0.0:8787
   PUBLIC_BASE_URL=http://localhost:8787
   JWT_SECRET=gere-com-openssl-rand-hex-32
   STORAGE_DIR=./data/media
   MAX_UPLOAD_MB=100
   ```
3. Para o **App Desktop (AppImage / Windows `.exe`)**, salve o mesmo `.env` em:
   - **Linux:** `~/.bugbrief/.env`
   - **Windows:** na mesma pasta do `BugBrief.exe` ou em `C:\Users\<usuario>\.bugbrief\.env`
4. Na primeira execução, as migrations (`0001_initial.sql` e `0002_comments.sql`) são aplicadas automaticamente no Neon.

### Opção 100% Self-Hosted (Docker na rede interna)

Se quiser rodar na intranet/VPN sem banco em nuvem:

```bash
docker compose --profile local-db up --build
```

---

## Guia de Build e Uso por Plataforma

### 1. App Desktop Linux (`.AppImage`)

```bash
./scripts/build-appimage.sh
# Gera: target/BugBrief_0.1.0_amd64.AppImage (~3.5 MB)
```

Dê duplo clique no `.AppImage` — ele sobe o servidor embutido em `0.0.0.0:8787`, conecta ao seu Neon e abre a janela nativa (compatível com **Wayland** e **X11**).

### 2. App Desktop Windows (`x64`)

Pré-requisitos de cross-compilation no Linux: `rustup target add x86_64-pc-windows-msvc`, `cargo-xwin` e ferramentas LLVM (`clang`, `lld-link`, `llvm-rc`).

```bash
./scripts/build-windows.sh
# Gera:
#   target/BugBrief_0.1.0_windows_x64.exe
#   target/BugBrief_0.1.0_windows_x64.zip (portátil com LEIA-ME.txt e .env.example)
```

No Windows 10/11, coloque seu `.env` ao lado do `BugBrief.exe` e dê duplo clique (usa o Edge WebView2 nativo, sem abrir terminal CMD).

### 3. App Celular Android (`.apk`)

Pré-requisitos: Android SDK (`platforms/android-35`, `build-tools/35.0.0`) e JDK 11+.

```bash
./scripts/build-apk.sh
# Gera e assina (v2+v3): target/BugBrief_0.1.0_android.apk (~121 KB)
```

- Transfira o `.apk` para o celular Android e instale.
- Toque no ícone de engrenagem (`⚙`) para apontar para o IP do seu PC no mesmo Wi-Fi (ex.: `http://192.168.x.x:8787`) ou para sua URL online, **ou** use o **Modo Offline (Local)** para salvar vídeos e explicações direto no celular.

### 4. Extensão Chrome / Edge / Brave (Manifest V3)

```bash
cd extension && npm install && cd ..
./scripts/build-all.sh
# Gera: extension/dist/ (com bugbrief_wasm.wasm embutido)
```

1. Abra `chrome://extensions` (ou `edge://extensions` / `brave://extensions`).
2. Ative o **Modo do desenvolvedor** → **Carregar sem compactação** → selecione `extension/dist`.
3. Fluxo em **≤ 5 cliques**:
   1. Ícone da extensão → **Iniciar gravação**.
   2. Reproduza o bug (cliques, navegações, inputs seguros, erros JS e falhas `fetch`/`XHR` são registrados).
   3. Ícone → **Parar e revisar** (com opções de pausar, retomar, descartar e capturar screenshot).
   4. Revise título, descrição, *esperado vs. obtido*, marque/desmarque seções e logs individuais.
   5. Exporte para **GitHub** (URL pré-preenchida ou API REST), **Discord** (`≤ 2000` chars + anexo `.md` automático se exceder), **Markdown** ou envie ao **Servidor BugBrief**.

> **Nota técnica (`fetch`/`XHR` hook vs. `chrome.debugger`):** a extensão usa injeção leve (`MAIN` + `ISOLATED`) com permissões estritamente mínimas (`activeTab`, `scripting`, `storage`, `tabs`), evitando o aviso intrusivo de depuração do Chrome. Trade-off: não captura 404 de sub-recursos estáticos (`<img>`/`<script>`).

### 5. CLI (`bugbrief`)

```bash
cargo install --path crates/bugbrief-cli
```

```bash
# Configurar padrões (~/.bugbrief/config.json)
bugbrief config --repo minha-org/meu-app

# Iniciar sessão local (captura SO, arquitetura, idioma e git SHA)
bugbrief start \
  --title "Erro 500 ao aplicar cupom" \
  --description "A tela trava ao aplicar cupom no checkout." \
  --expected "Desconto aplicado e total recalculado." \
  --actual "API retorna 500 e spinner trava." \
  --url "https://loja.exemplo.com/checkout"

# Passos manuais e anexos (logs recebem redaction automática; vídeos ficam em ~/.bugbrief/media/)
bugbrief note "Abriu o carrinho e clicou em Aplicar cupom"
bugbrief attach ./server-error.log
bugbrief attach ./reproducao.mp4

# Exportar usando o mesmo motor da extensão
bugbrief export --to md
bugbrief export --to github --repo minha-org/meu-app
bugbrief export --to discord

# Envio opcional (exige mudança explícita de visibilidade para private ou public)
bugbrief visibility private --allow dev@empresa.com,qa@empresa.com
bugbrief config --server-url "http://localhost:8787" --api-token "<SEU_TOKEN>"
bugbrief sync
```

---

## Endpoints da API (`bugbrief-server`)

| Método | Rota | Descrição |
|---|---|---|
| `GET` | `/health` | Status do servidor e conexão Neon |
| `GET` | `/app` | Interface principal (PC AppImage, Windows `.exe`, Android e PWA) |
| `GET` | `/explorar` | Página pública de busca de bugs (com filtros *Todos / Com vídeo / Resolvidos*) |
| `GET` | `/r/:id` | Visualizador do bug com player de vídeo, logs e comentários da comunidade |
| `POST` | `/api/auth/register` / `login` | Cadastro e autenticação (Argon2id + token HMAC-SHA256) |
| `GET` | `/api/public/reports?q=` | Lista e pesquisa **somente** relatórios públicos (inclui `comment_count` e `has_solution`) |
| `POST` / `GET` | `/api/reports` | Cria relatório (rejeita `local`) / lista relatórios do usuário ou compartilhados |
| `GET` | `/api/reports/:id` | Detalhes do relatório + Markdown (valida permissão ou `?invite=`) |
| `POST` | `/api/reports/:id/access` | Atualiza visibilidade e lista de e-mails autorizados (somente dono) |
| `POST` / `GET` | `/api/reports/:id/media` | Upload multipart de vídeo/imagem e streaming com **HTTP 206 Range** |
| `GET` / `POST` | `/api/reports/:id/comments` | Lista e publica comentários (com `video_timestamp_sec` opcional + redaction) |
| `POST` | `/api/reports/:id/comments/:cid/solution` | Marca/desmarca comentário como **Solução ✓** (somente dono) |
| `DELETE` | `/api/reports/:id/comments/:cid` | Exclui comentário (autor ou dono) |

---

## Exemplo de Relatório Gerado (CLI & Extensão idênticos)

```markdown
# Falha 500 no checkout ao aplicar cupom

## Descrição

Ao aplicar o cupom NATAL20, o servidor retorna 500 para [REDACTED_EMAIL].

- **Resultado esperado:** Desconto aplicado e total recalculado.
- **Resultado obtido:** Erro 500 exibido e spinner travado.

## Passos para reproduzir

1. `[12:00:05]` Navegou para `https://loja.exemplo.com/checkout?access_token=[REDACTED]`
2. `[12:00:10]` Clicou em "Aplicar cupom" (`button#apply-coupon`)

## Ambiente

| Campo | Valor |
| --- | --- |
| URL | https://loja.exemplo.com/checkout?token=[REDACTED]&coupon=NATAL20 |
| Navegador | Chrome 131.0.0.0 |
| Sistema Operacional | Linux |
| Viewport | 1440x900 |
| Idioma | pt-BR |
| Versão do app | 2.4.1 |
| Commit | 9f8e7d6 |

## Logs

```text
[2026-12-31T12:00:11Z] [ERROR] [network] POST https://api.exemplo.com/coupons?api_key=[REDACTED] -> 500 (385ms) Internal Server Error Authorization: Bearer [REDACTED]
```

## Evidências

- **Vídeo:** `checkout-bug.webm` (1.8 MB) *(armazenado localmente)*

---
_Gerado por BugBrief_
```

---

## Testes Automatizados

```bash
# 17 testes unitários Rust (redaction idempotente, templates, Discord <= 2000, passos, SQLite local, auth e controle de acesso)
cargo test --workspace --exclude bugbrief-desktop

# 4 testes de paridade byte-a-byte entre CLI nativa e Extensão WASM
node --test tests/parity.test.mjs
```

---

## Roadmap (v2)

1. **Integrações nativas de issue trackers:** Jira, Linear e GitLab Issues.
2. **Storage de vídeo em nuvem (Cloudflare R2 / Amazon S3):** backend `S3MediaStorage` com URLs pré-assinadas curtas para vídeos privados em escala.
3. **Times / Organizações no Neon:** controle de acesso por grupo/departamento além de e-mails individuais.
4. **Modo avançado `chrome.debugger` opt-in:** captura opcional de HAR sanitizado e falhas de sub-recursos estáticos.
5. **Empacotamento Tauri 2 completo (iOS + macOS + instalador `.msi` Windows)** e wrapper `npx bugbrief` para distribuição rápida da CLI.

---

## Créditos e Licença

- Ícones de interface: **Coolicons** (Kryston Schwarze, licença MIT), embutidos como SVG *offline*.
- Projeto licenciado sob **MIT**.
