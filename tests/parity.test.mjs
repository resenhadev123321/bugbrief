import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");

const wasmPath = path.join(
  rootDir,
  "target/wasm32-unknown-unknown/release/bugbrief_wasm.wasm"
);
const cliBin = path.join(rootDir, "target/debug/bugbrief");
const fixturePath = path.join(__dirname, "fixtures/sample-session.json");

async function loadWasmHelper() {
  const bytes = fs.readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const exports = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  function call(fnName, inputStr) {
    const encoded = encoder.encode(inputStr);
    const inPtr = exports.alloc(encoded.length);
    new Uint8Array(exports.memory.buffer, inPtr, encoded.length).set(encoded);
    const outPtr = exports[fnName](inPtr, encoded.length);
    exports.dealloc(inPtr, encoded.length);
    const outLen = exports.last_result_len();
    const outBytes = new Uint8Array(exports.memory.buffer, outPtr, outLen).slice();
    exports.dealloc(outPtr, outLen);
    const resp = JSON.parse(decoder.decode(outBytes));
    assert.equal(resp.ok, true, `WASM ${fnName} failed: ${resp.error}`);
    return resp.data;
  }

  return {
    renderMarkdown: (s) => call("wasm_render_markdown", JSON.stringify(s)),
    renderGitHub: (s, repo) =>
      call("wasm_render_github", JSON.stringify({ session: s, repo })),
    renderDiscord: (s) => call("wasm_render_discord", JSON.stringify(s)),
    buildStep: (raw) => call("wasm_build_step", JSON.stringify(raw)),
  };
}

test("CLI e Extensão (WASM) produzem Markdown byte-a-byte idêntico e sem vazamento de segredos", async () => {
  const wasm = await loadWasmHelper();
  const fixture = JSON.parse(fs.readFileSync(fixturePath, "utf8"));

  const wasmMd = wasm.renderMarkdown(fixture);
  const cliMd = execFileSync(cliBin, ["export", "--to", "md", "--from-json", fixturePath], {
    encoding: "utf8",
  });

  // Critério de aceite: CLI reproduz exatamente o mesmo Markdown que a extensão
  assert.equal(cliMd, wasmMd);

  // Critério de aceite: nenhum token, cookie, senha ou e-mail aparece no relatório exportado
  const forbidden = [
    "segredo_url_123",
    "abc999secret",
    "chave_secreta_99",
    "eyJhbGciOiJIUzI1NiJ9",
    "secretSig123",
    "super_secret_header_tok",
    "cookie_secreto_xyz",
    "usuario@empresa.com",
    "Aviso irrelevante excluído",
  ];
  for (const secret of forbidden) {
    assert.equal(
      cliMd.includes(secret),
      false,
      `Dado sensível/excluído vazou no relatório: ${secret}`
    );
  }

  assert.match(cliMd, /# Falha 500 no checkout ao aplicar cupom/);
  assert.match(cliMd, /## Descrição/);
  assert.match(cliMd, /## Passos para reproduzir/);
  assert.match(cliMd, /## Ambiente/);
  assert.match(cliMd, /## Logs/);
  assert.match(cliMd, /## Evidências/);
  assert.match(cliMd, /checkout-bug\.webm/);
});

test("Exportação GitHub gera URL issues/new pré-preenchida com título e corpo", async () => {
  const wasm = await loadWasmHelper();
  const fixture = JSON.parse(fs.readFileSync(fixturePath, "utf8"));

  const gh = wasm.renderGitHub(fixture, "acme/loja-web");
  assert.ok(gh.issue_url.startsWith("https://github.com/acme/loja-web/issues/new?title="));
  assert.ok(gh.issue_url.includes("&body="));
  assert.equal(gh.issue_url.includes("segredo_url_123"), false);
});

test("Exportação Discord respeita <= 2000 caracteres e gera anexo .md quando exceder", async () => {
  const wasm = await loadWasmHelper();
  const fixture = JSON.parse(fs.readFileSync(fixturePath, "utf8"));

  // Inflar logs para exceder 2000 chars
  for (let i = 0; i < 45; i++) {
    fixture.logs.push({
      id: `extra-${i}`,
      timestamp: "2026-12-31T12:01:00Z",
      kind: "exception",
      level: "error",
      message: `Error #${i}: Falha inesperada ao processar item Authorization: Bearer secret_${i}`,
      included: true,
    });
  }

  const discord = wasm.renderDiscord(fixture);
  assert.equal(discord.truncated, true);
  assert.ok([...discord.content].length <= 2000);
  assert.equal(discord.attachment_filename, "bugbrief-sess-parity-001.md");
  assert.ok(discord.attachment_content.includes("Error #44"));
  assert.equal(discord.content.includes("secret_"), false);
  assert.equal(discord.attachment_content.includes("secret_"), false);
});

test("Captura de passo omite valores de password e email", async () => {
  const wasm = await loadWasmHelper();
  const step = wasm.buildStep({
    id: "st-pwd",
    timestamp: "2026-12-31T12:05:00Z",
    kind: "input",
    label: "Senha de acesso",
    selector: "input[type=password]",
    input_type: "password",
    input_name: "password",
    value: "SuperSecretPass!987",
  });
  assert.equal(step.summary.includes("SuperSecretPass"), false);
  assert.ok(step.summary.includes("valor omitido"));
});
