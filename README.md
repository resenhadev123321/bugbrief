<p align="center">
  <img src="assets/logo.png" alt="BugBrief Logo" width="128" />
</p>

<h1 align="center">BugBrief</h1>

<p align="center">
  <strong>Transforme a coleta de contexto de bugs em relatórios completos com vídeo, privacidade <em>local-first</em>, redaction automática, tradução em 7 idiomas e ajuda da comunidade.</strong>
</p>

<p align="center">
  Rust · Linux AppImage · Windows x64 · Android APK · CLI · Neon PostgreSQL · Coolicons · 7 Idiomas
</p>

---

## Atualizações pelo GitHub

O aplicativo nativo verifica automaticamente a release estável mais recente do repositório oficial ao iniciar e periodicamente enquanto aberto (a cada 30 minutos). Em **Configurações → Atualizações**, consulte a versão instalada ou verifique manualmente. No Android offline, o botão aparece na interface local; a consulta requer internet, mas não exige conta nem token.

Quando houver uma versão superior com o arquivo correspondente ao sistema, o app mostra a opção de download. O arquivo oficial é aberto no navegador para instalação autorizada pelo usuário; o aplicativo não executa binários ou substitui arquivos silenciosamente. O Android também exige a assinatura compatível do APK para atualizar a instalação existente.

Para distribuir novas versões, incremente `workspace.package.version` em `Cargo.toml`, alinhe `versionName` e incremente `versionCode` no manifesto Android, compile as plataformas e publique uma release estável `vX.Y.Z` no GitHub com os nomes gerados pelos scripts. Não reutilize tags de versões anteriores para distribuir atualizações.

## Downloads (Release `v0.1.2`)

Baixe a versão pronta para o seu sistema em [**Releases**](https://github.com/resenhadev123321/bugbrief/releases/tag/v0.1.2):

| Plataforma | Arquivo | Observação |
|---|---|---|
| **Linux (64-bit)** | [`BugBrief_0.1.2_amd64.AppImage`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.2/BugBrief_0.1.2_amd64.AppImage) | App nativo GTK/WebKit2GTK (Wayland e X11) |
| **Windows (64-bit)** | [`BugBrief_0.1.2_windows_x64.exe`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.2/BugBrief_0.1.2_windows_x64.exe) / [`.zip`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.2/BugBrief_0.1.2_windows_x64.zip) | Executável GUI nativo (Edge WebView2, sem CMD) |
| **Android (7.0–15)** | [`BugBrief_0.1.2_android.apk`](https://github.com/resenhadev123321/bugbrief/releases/download/v0.1.2/BugBrief_0.1.2_android.apk) | Modo online (Neon/comunidade) + modo offline local |

---

## O que é o BugBrief?

Reportar bugs bem costuma ser lento e frustrante: lembrar passos de reprodução, coletar sistema operacional, versão do app, erros, logs, gravar vídeo e ainda mascarar tokens ou senhas antes de postar.

O **BugBrief** elimina esse atrito fechando o ciclo completo — **capturar → revisar → exportar ou compartilhar com vídeo** — em um único ecossistema nativo construído em **Rust**:

- **App Desktop Linux (`BugBrief_0.1.2_amd64.AppImage`)** — janela nativa (GTK / WebKit2GTK) com servidor local embutido (`127.0.0.1` por padrão) e zero terminal.
- **App Desktop Windows (`BugBrief_0.1.2_windows_x64.exe` / `.zip`)** — executável nativo GUI (Edge WebView2, sem janela preta de CMD) com ícone `.ico` embutido.
- **App Celular Android (`BugBrief_0.1.2_android.apk`)** — funciona **100% offline** no aparelho (salvando vídeos e explicações localmente) ou conectado ao seu servidor BugBrief para enviar ao **Neon** e participar da comunidade.
- **Tradução integrada (7 idiomas + detecção automática por país)** — Português (`PT`), English (`EN`), Español (`ES`), Français (`FR`), Deutsch (`DE`), Italiano (`IT`) e 日本語 (`JA`) nas 3 versões do app.
- **CLI (`bugbrief`)** — salva sessões em **SQLite local** (`~/.bugbrief/bugbrief.db`) e espelha em `~/.bugbrief/sessions/*.json`, com exportação para GitHub Issues, Discord (`≤ 2000` chars + anexo `.md`) e Markdown genérico.
- **Servidor & Comunidade (`bugbrief-server`)** — backend **Axum + Neon PostgreSQL** com controle de acesso estrito (`local` / `private` / `public`), streaming de vídeo **HTTP 206 Range**, página pública de busca **`/explorar`** e **comentários da comunidade com marcação de segundo no vídeo e selo de solução**.

---

## Arquitetura do Monorepo

```mermaid
flowchart TB
    Core["crates/bugbrief-core (Rust puro)<br/>Schema único · Redaction · Passos · MD / GitHub / Discord"]

    CLI["crates/bugbrief-cli (Rust)<br/>SQLite local · ~/.bugbrief/sessions · Export · Sync HTTPS"]
    Server["crates/bugbrief-server (Axum + Neon)<br/>API · Vídeos HTTP 206 · /app · /explorar · /r/:id · Comentários · i18n"]
    Desktop["crates/bugbrief-desktop (tao + wry)<br/>Linux AppImage & Windows .exe"]
    Android["android/ (Java + WebView blindada)<br/>APK Android (Online + Offline local)"]

    Neon[("Neon PostgreSQL<br/>users · reports · report_access<br/>media_assets · report_comments")]
    Media[("Storage de Vídeos<br/>Disco local / Volume Docker")]

    Core --> CLI
    Core --> Server
    Server --> Desktop
    Server -.->|HTTPS ou Wi-Fi local| Android
    CLI -.->|sync opcional| Server
    Server --> Neon
    Server --> Media
```

---

## Estrutura de Pastas

```text
bugbrief/
├── Cargo.toml                             # Cargo workspace (4 crates Rust)
├── SPEC.md                                # Spec técnica (escopo, arquitetura, segurança e decisões)
├── Dockerfile                             # Imagem de produção do bugbrief-server (usuário não-root)
├── docker-compose.yml                     # Deploy com Neon OU 100% self-hosted (Postgres local)
├── .env.example                           # Modelo de variáveis (DATABASE_URL, JWT_SECRET, STORAGE_DIR)
├── assets/
│   ├── logo.png                           # Logo oficial arredondada (512x512)
│   └── logo.ico                           # Ícone multi-resolução Windows (16..256px)
├── crates/
│   ├── bugbrief-core/                     # Schema BugSession, redaction, passos, MD/GitHub/Discord
│   ├── bugbrief-cli/                      # CLI `bugbrief` (SQLite 0600 + JSON + export + sync)
│   ├── bugbrief-server/                   # Axum + SQLx (Neon) + migrations + UI verde/preto + Coolicons + i18n
│   │   └── migrations/
│   │       ├── 0001_initial.sql           # users, reports, report_access, media_assets
│   │       └── 0002_comments.sql          # report_comments (timestamps de vídeo + soluções)
│   └── bugbrief-desktop/                  # App nativo Linux (AppImage) & Windows (.exe)
├── android/                               # Projeto Android nativo (MainActivity + modo offline local + i18n)
├── app/tauri-config/                      # Configuração complementar para empacotamento desktop/mobile
├── scripts/
│   ├── build-all.sh                       # Testes completos do workspace + build release CLI & Server
│   ├── build-appimage.sh                  # Gera target/BugBrief_0.1.2_amd64.AppImage
│   ├── build-windows.sh                   # Gera target/BugBrief_0.1.2_windows_x64.exe e .zip (cargo-xwin)
│   └── build-apk.sh                       # Gera e assina target/BugBrief_0.1.2_android.apk
└── tests/
    └── fixtures/sample-session.json       # Fixture de sessão para validação de templates e redaction
```

---

## Segurança, Privacidade & Hardening

- **Local-first por padrão:** toda sessão nasce como **`local`** — nada sai do dispositivo automaticamente. O comando `bugbrief sync` e a API remota **rejeitam** sessões marcadas como `local`.
- **Redaction automática em duas camadas** (na captura e antes de persistir/renderizar — inclusive em comentários da comunidade e logs anexados):
  - Headers `Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-Api-Key`, `X-Auth-Token`.
  - Query params sensíveis (`token`, `access_token`, `api_key`, `secret`, `password`, `jwt`, `session`, `email`, etc.) e credenciais em URLs (`user:pass@host`).
  - Campos de formulário `password`, `email`, `hidden` e nomes sensíveis (`senha`, `cpf`, `card`, `cvv`, `otp`) têm seus valores **nunca gravados** (`valor omitido`).
  - Padrões inline de JWT (`eyJ...`), tokens (`ghp_`, `github_pat_`, `sk-`, `xoxb-`, `AIza`, `AKIA`) e e-mails (`[REDACTED_EMAIL]`).
- **Hardening do Servidor (`bugbrief-server`):**
  - **Prevenção de Stored XSS em uploads de mídia e foto de perfil:** allowlist estrita de MIME types de vídeo/imagem raster, verificação de **assinatura binária (*magic bytes*)** para fotos de perfil (bloqueando SVG/HTML/JS disfarçados de PNG/JPG), `Content-Disposition: attachment` para binários não listados, `X-Content-Type-Options: nosniff` e `Content-Security-Policy: default-src 'none'; sandbox`.
  - **Segredos criptográficos CSPRNG (256 bits) & revogação real de sessões:** remoção de qualquer fallback estático de `JWT_SECRET`, geração via `OsRng`, controle de `token_version` no Neon (alterar senha ou clicar em *Encerrar todas as sessões* revoga imediatamente tokens antigos).
  - **Proteção de autenticação anti-spoofing:** rate limiting por conta + IP em `/api/auth/login`, `/api/auth/register` e `/api/auth/password` (`429 Too Many Requests`, resistente a falsificação de `X-Forwarded-For`), limite de tamanho de senha contra DoS de CPU no Argon2id e verificação dummy para mitigar enumeração de e-mails por tempo de resposta.
  - **Sanitização de perfil (Nome, Bio e Site):** validação estrita de URLs (`https://`/`http://`, bloqueando `javascript:`, `data:` e credenciais embutidas), redaction automática na bio e renderização segura sem `innerHTML`.
  - **Headers HTTP & CORS restrito:** `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` (impede vazamento de `?invite=` via header `Referer`), `Permissions-Policy`, `CSP` e CORS restrito a origens autorizadas (`PUBLIC_BASE_URL` e lista explícita em `CORS_ORIGINS`).
  - **Higiene de banco e limites de payload:** erros internos do PostgreSQL/SQLx nunca vazam para o cliente; wildcards `LIKE` são escapados; payloads JSON são limitados a 2 MiB (mantendo `MAX_UPLOAD_MB` apenas na rota multipart de mídia).
- **Hardening Desktop, CLI, Android e Docker:**
  - **Desktop (Linux/Windows):** servidor embutido faz bind apenas em **`127.0.0.1`** por padrão (expondo na LAN somente se `BUGBRIEF_ALLOW_LAN=1` for definido explicitamente) e persiste segredo único por máquina em `~/.bugbrief/jwt_secret` (`0600`).
  - **CLI (`bugbrief`):** permissões `0700`/`0600` em `~/.bugbrief`, `config.json`, `bugbrief.db` e `sessions/*.json`; validação anti-*path traversal* em IDs de sessão; exigência de `https://` para servidores fora de `localhost`/LAN e validação de domínio oficial em webhooks do Discord.
  - **Android (`.apk`):** `android:allowBackup="false"`, `setAllowFileAccess(false)`, bloqueio de mixed content (`MIXED_CONTENT_NEVER_ALLOW`), exigência de `https://` fora da rede Wi-Fi local e ações nativas limitadas à página principal do servidor configurado ou à interface local, sem expor objetos Java às páginas.
  - **Docker:** execução sob usuário de sistema não-root (`UID 10001`).

---

## Como Configurar o Banco Neon (PostgreSQL Serverless)

> **Segurança:** os clientes nunca conectam diretamente ao banco quando hospedado na web — apenas o `bugbrief-server` usa a `DATABASE_URL` guardada no `.env` (com TLS `sslmode=require`).

1. Crie um projeto gratuito em [neon.tech](https://neon.tech) e copie a **Connection String** PostgreSQL.
2. Copie o modelo de variáveis e preencha sua `DATABASE_URL` e um `JWT_SECRET` forte (mínimo 32 caracteres):
   ```bash
   cp .env.example .env
   ```
   Exemplo de `.env`:
   ```env
   DATABASE_URL=postgresql://USER:PASSWORD@ep-seu-projeto.aws.neon.tech/neondb?sslmode=require
   BIND_ADDR=127.0.0.1:8787
   PUBLIC_BASE_URL=http://localhost:8787
   # Preencha com a saída de openssl rand -hex 32
   JWT_SECRET=
   STORAGE_DIR=./data/media
   MAX_UPLOAD_MB=100
   ```
3. Para o **App Desktop (AppImage / Windows `.exe`)**, salve o `.env` em:
   - **Linux:** `~/.bugbrief/.env` (`chmod 600 ~/.bugbrief/.env`)
   - **Windows:** na mesma pasta do `BugBrief.exe` ou em `C:\Users\<usuario>\.bugbrief\.env`
4. Na primeira execução, as migrations (`0001_initial.sql` e `0002_comments.sql`) são aplicadas automaticamente no Neon.

### Opção 100% Self-Hosted (Docker na rede interna)

No perfil `local-db`, deixe `DATABASE_URL` vazia e defina `POSTGRES_PASSWORD` e `JWT_SECRET` no `.env` com valores independentes gerados por `openssl rand -hex 32`. Para volumes existentes, use a senha atual do PostgreSQL. Alterar apenas o arquivo não troca a senha no banco. A troca da chave JWT invalida as sessões existentes.

O Compose publica o app apenas em `127.0.0.1:8787` por padrão e mantém a porta do banco dentro da rede Docker. Para acesso pela intranet, configure o IP de publicação em `BUGBRIEF_PUBLISH_ADDR`, ajuste `PUBLIC_BASE_URL` e use HTTPS. Para clientes web em outras origens, defina `CORS_ORIGINS` com origens completas separadas por vírgula, incluindo a porta quando necessária.

```bash
docker compose --profile local-db up --build
```

---

## Guia de Build e Uso por Plataforma

### 1. App Desktop Linux (`.AppImage`)

Instale uma cópia confiável de `appimagetool` no PATH ou defina `APPIMAGETOOL` com seu caminho. Para empacotar sem rede, use `APPIMAGE_RUNTIME` com um runtime tipo 2 x86-64 previamente validado e instale `mksquashfs`. O script não baixa nem executa ferramentas automaticamente da internet.

```bash
./scripts/build-appimage.sh
# Gera: target/BugBrief_0.1.2_amd64.AppImage
```

Dê duplo clique no `.AppImage` — ele sobe o servidor local seguro em `127.0.0.1:8787`, conecta ao seu Neon e abre a janela nativa (compatível com **Wayland** e **X11**).
> Para permitir que o seu celular Android conecte ao app Desktop via Wi-Fi local, inicie com `BUGBRIEF_ALLOW_LAN=1 ./BugBrief_0.1.2_amd64.AppImage`.

### 2. App Desktop Windows (`x64`)

Pré-requisitos de cross-compilation no Linux: `rustup target add x86_64-pc-windows-msvc`, `cargo-xwin` e ferramentas LLVM (`clang`, `lld-link`, `llvm-rc`).

```bash
./scripts/build-windows.sh
# Gera:
#   target/BugBrief_0.1.2_windows_x64.exe
#   target/BugBrief_0.1.2_windows_x64.zip (portátil com LEIA-ME.txt e .env.example)
```

No Windows 10/11, coloque seu `.env` ao lado do `BugBrief.exe` e dê duplo clique (usa o Edge WebView2 nativo, sem abrir terminal CMD).

### 3. App Celular Android (`.apk`)

O app inicia no modo local se nenhum servidor foi escolhido. Use **Servidor** para informar a origem HTTPS. HTTP local só deve ser configurado explicitamente em uma rede de testes confiável.

Para assinar, use a chave original em `~/.bugbrief/bugbrief-android.jks` ou indique seu caminho em `ANDROID_KEYSTORE`. O script solicita a senha sem eco. Em CI, forneça `ANDROID_KEYSTORE_PASS` por um gerenciador de segredos. A criação de uma chave exige `ANDROID_CREATE_KEYSTORE=1` e destina-se apenas a um aplicativo novo. Se a senha anterior era a padrão, faça backup seguro e altere a senha da chave existente com as ferramentas do JDK, preservando o certificado.

Pré-requisitos: Android SDK (`platforms/android-35`, `build-tools/35.0.0`) e JDK 11+.

```bash
./scripts/build-apk.sh
# Gera e assina (v2+v3): target/BugBrief_0.1.2_android.apk
```

- Transfira o `.apk` para o celular Android e instale.
- Toque no botão **Servidor** para apontar para sua URL `https://...` online (ou para o IP do seu PC no mesmo Wi-Fi `http://192.168.x.x:8787`), **ou** use o **Modo Offline (Local)** para salvar vídeos e explicações direto no celular.

### 4. CLI (`bugbrief`)

```bash
cargo install --path crates/bugbrief-cli
```

```bash
# Configurar padrões (~/.bugbrief/config.json criado com permissão 0600)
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

# Exportar relatórios formatados
bugbrief export --to md
bugbrief export --to github --repo minha-org/meu-app
bugbrief export --to discord

# Envio opcional (exige mudança explícita de visibilidade para private ou public)
bugbrief visibility private --allow dev@empresa.com,qa@empresa.com
bugbrief config --server-url "https://bugs.sua-empresa.com" --api-token "<SEU_TOKEN>"
bugbrief sync
```

---

## Busca e limites de uso

Use **Ctrl+K** ou **⌘K** no aplicativo para pesquisar páginas, relatórios locais, itens compartilhados com sua conta e publicações da comunidade. As setas percorrem os resultados, **Enter** abre a seleção e **Esc** fecha a busca. Marque **Somente local** antes de digitar para manter a consulta no dispositivo. No Android offline, a busca fica na lista de relatórios salvos.

Na busca online, `GET /api/reports?q=` e `GET /api/public/reports?q=` retornam até 60 relatórios cada, do mais recente para o mais antigo. A busca considera até 12 termos e inclui passos, resultados, ambiente, logs, nomes dos anexos e comentários.

Cada instância do servidor limita, por conta, as tentativas de criar relatórios a 10 e de publicar comentários a 20 em uma janela móvel de 60 segundos. Login, cadastro e troca de senha têm limites independentes de 10 tentativas por minuto. Em caso de HTTP 429, o cabeçalho `Retry-After` indica o tempo restante em segundos. O app mostra uma contagem regressiva e mantém o conteúdo digitado.

## Endpoints da API (`bugbrief-server`)

| Método | Rota | Descrição |
|---|---|---|
| `GET` | `/health` | Status do servidor e conexão Neon |
| `GET` | `/app` | Interface principal (Desktop Linux, Windows `.exe`, Android e Web) |
| `GET` | `/explorar` | Página pública de busca de bugs (com filtros *Todos / Com vídeo / Resolvidos*) |
| `GET` | `/r/:id` | Visualizador do bug com player de vídeo, logs e comentários da comunidade |
| `POST` | `/api/auth/register` / `login` | Cadastro e autenticação por e-mail e senha (Argon2id + token HMAC-SHA256 + rate limit) |
| `POST` | `/api/auth/password` / `logout-all` | Troca de senha e revogação global de sessões (`token_version`) |
| `GET` / `PATCH` | `/api/account/me` / `profile` | Lê e atualiza perfil da conta (nome, bio e site validado) |
| `POST` / `DELETE` | `/api/account/avatar` | Upload (máx. 2 MB, validação por *magic bytes*) e remoção de foto de perfil |
| `GET` | `/api/users/:id/avatar` | Entrega segura da foto de perfil (`nosniff` + `CSP sandbox`) |
| `GET` | `/api/public/reports?q=` | Lista e pesquisa **somente** relatórios públicos (inclui `comment_count` e `has_solution`) |
| `POST` / `GET` | `/api/reports` | Cria relatório (rejeita `local`) / lista relatórios do usuário ou compartilhados |
| `GET` | `/api/reports/:id` | Detalhes do relatório + Markdown (valida permissão ou `?invite=`) |
| `POST` | `/api/reports/:id/access` | Atualiza visibilidade e lista de e-mails autorizados (somente dono) |
| `POST` / `GET` | `/api/reports/:id/media` | Upload multipart seguro de vídeo/imagem e streaming com **HTTP 206 Range** |
| `GET` / `POST` | `/api/reports/:id/comments` | Lista e publica comentários (com `video_timestamp_sec` opcional + redaction) |
| `POST` | `/api/reports/:id/comments/:cid/solution` | Marca/desmarca comentário como **Solução** (somente dono) |
| `DELETE` | `/api/reports/:id/comments/:cid` | Exclui comentário (autor ou dono) |

---

## Exemplo de Relatório Gerado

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
| Sistema Operacional | Linux (x86_64) |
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
# Executa todos os testes unitários e de segurança (redaction, templates, Discord <= 2000, SQLite 0600, anti-XSS, rate limit, auth e controle de acesso)
./scripts/build-all.sh
```

---

## Roadmap (v2)

1. **Integrações nativas de issue trackers:** Jira, Linear e GitLab Issues.
2. **Storage de vídeo em nuvem (Cloudflare R2 / Amazon S3):** backend `S3MediaStorage` com URLs pré-assinadas curtas para vídeos privados em escala.
3. **Times / Organizações no Neon:** controle de acesso por grupo/departamento além de e-mails individuais.
4. **Instaladores adicionais:** macOS (`.dmg`), iOS e instalador `.msi` assinado para Windows.

---

## Créditos e Licença

- Ícones de interface: **Coolicons** (Kryston Schwarze, licença MIT), embutidos como SVG *offline*.
- Projeto licenciado sob **MIT**.

## Chamar IA no chat do relatório (OpenRouter)

O botão **Chamar IA** aparece ao lado de **Publicar comentário** no chat de cada
relatório. Escreva uma pergunta (opcional quando o resumo puder ser enviado) e
clique no botão. A resposta é publicada no próprio chat como comentário
identificado como BugBrief IA, com o nome do modelo e, se houver, a pergunta
que motivou a resposta. Não há diálogo separado, botão de nova conversa ou
histórico de conversa enviado ao modelo. É necessário estar autenticado e
conectado ao servidor; o modo Android offline não faz chamadas de IA.

A chamada exige acesso ao relatório. O título, a descrição e os resultados
esperado e observado são enviados apenas para relatórios públicos ou quando
o dono de um relatório privado chama a IA. Nos relatórios privados, outros
participantes autorizados podem enviar exclusivamente a pergunta que digitaram.
Não são anexados automaticamente logs, arquivos, links de acesso, comentários
anteriores nem outros dados de contexto. O texto enviado é filtrado para ocultar
segredos reconhecíveis. A resposta fica visível para quem tem acesso ao relatório.
Não envie dados confidenciais; revise as respostas antes de aplicar sugestões.

Configure `OPENROUTER_API_KEY` no ambiente privado do servidor ou
`OPENROUTER_API_KEY_FILE` apontando para um arquivo de chave protegido (0600 no
Linux). Nunca inclua a credencial em instaladores, código JavaScript ou Git.
O backend usa apenas `openrouter/free`, com filtro de preço zero e sem plugins
pagos nem fallback para modelos pagos. A OpenRouter seleciona automaticamente o
modelo gratuito disponível. A cota é compartilhada; o servidor limita a 3
solicitações por minuto por conta, 15 por minuto globalmente por instância e 3
solicitações simultâneas.

A migration 0008 adiciona ao chat existente os metadados da pergunta e do modelo
usado pela IA, sem criar outra tabela de conversas.

## Login por senha e confirmação inicial de e-mail (Resend)

Contas com e-mail confirmado entram diretamente com e-mail e senha, sem segundo
fator por e-mail ou aplicativo autenticador. A confirmação inicial de propriedade
do e-mail continua obrigatória no cadastro para proteger convites privados
vinculados ao endereço. Contas ainda não confirmadas completam essa confirmação
ao entrar novamente. O código tem validade de dez minutos e reenvio com intervalo
mínimo de 60 segundos; cinco erros consecutivos bloqueiam a confirmação por 15 minutos.

Configure no ambiente do servidor, nunca nos clientes públicos:

- `RESEND_API_KEY`: chave da conta Resend com permissão de envio.
- `RESEND_FROM`: endereço de um domínio verificado no painel do Resend.
- `RESEND_ALLOW_TEST_SENDER=false`: habilite somente para testes locais com o remetente de teste.

O endereço `*.pages.dev` não permite configurar os registros DNS de autenticação
exigidos pelo Resend. Sem um remetente configurado, a confirmação de novas contas
pode falhar, mas o login de contas confirmadas não depende de e-mail.

A migration 0007 elimina desafios de segundo fator e os segredos do autenticador,
revogando sessões de contas que usavam TOTP. Faça backup seguro antes de aplicar.
Não é necessário configurar a antiga chave de criptografia TOTP. Mantenha o
`JWT_SECRET` e as credenciais do banco e do remetente exclusivamente no servidor.
Use HTTPS no servidor público.

A compilação atual requer Rust 1.94 ou superior (SQLx 0.9); o Dockerfile usa
Rust 1.94 em Debian Bookworm. A atualização de dependências também inclui
rusqlite 0.41, tao 0.37 e wry 0.57.
