import type {
  BugSession,
  DiscordExport,
  GitHubExport,
  RawStepInput,
  Step,
} from "../types";

interface WasmExports extends WebAssembly.Exports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  dealloc(ptr: number, len: number): void;
  last_result_len(): number;
  wasm_redact_text(ptr: number, len: number): number;
  wasm_redact_url(ptr: number, len: number): number;
  wasm_redact_session(ptr: number, len: number): number;
  wasm_build_step(ptr: number, len: number): number;
  wasm_render_markdown(ptr: number, len: number): number;
  wasm_render_github(ptr: number, len: number): number;
  wasm_render_discord(ptr: number, len: number): number;
}

interface WasmEnvelope<T> {
  ok: boolean;
  data?: T;
  error?: string;
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export class BugBriefWasm {
  private readonly exports: WasmExports;

  private constructor(exports: WasmExports) {
    this.exports = exports;
  }

  static async loadFromBytes(bytes: BufferSource): Promise<BugBriefWasm> {
    const { instance } = await WebAssembly.instantiate(bytes, {});
    return new BugBriefWasm(instance.exports as WasmExports);
  }

  static async loadInExtension(): Promise<BugBriefWasm> {
    const url = chrome.runtime.getURL("bugbrief_wasm.wasm");
    const response = await fetch(url);
    const bytes = await response.arrayBuffer();
    return BugBriefWasm.loadFromBytes(bytes);
  }

  private invoke<T>(
    fn: (ptr: number, len: number) => number,
    input: string
  ): T {
    const encoded = encoder.encode(input);
    const inPtr = this.exports.alloc(encoded.length);
    new Uint8Array(this.exports.memory.buffer, inPtr, encoded.length).set(
      encoded
    );

    const outPtr = fn(inPtr, encoded.length);
    this.exports.dealloc(inPtr, encoded.length);

    const outLen = this.exports.last_result_len();
    const outBytes = new Uint8Array(
      this.exports.memory.buffer,
      outPtr,
      outLen
    ).slice();
    this.exports.dealloc(outPtr, outLen);

    const text = decoder.decode(outBytes);
    const parsed = JSON.parse(text) as WasmEnvelope<T>;
    if (!parsed.ok) {
      throw new Error(parsed.error || "Erro desconhecido no bugbrief-wasm");
    }
    return parsed.data as T;
  }

  redactText(input: string): string {
    return this.invoke<string>(this.exports.wasm_redact_text, input);
  }

  redactUrl(input: string): string {
    return this.invoke<string>(this.exports.wasm_redact_url, input);
  }

  redactSession(session: BugSession): BugSession {
    return this.invoke<BugSession>(
      this.exports.wasm_redact_session,
      JSON.stringify(session)
    );
  }

  buildStep(raw: RawStepInput): Step {
    return this.invoke<Step>(this.exports.wasm_build_step, JSON.stringify(raw));
  }

  renderMarkdown(session: BugSession): string {
    return this.invoke<string>(
      this.exports.wasm_render_markdown,
      JSON.stringify(session)
    );
  }

  renderGitHub(session: BugSession, repo: string): GitHubExport {
    return this.invoke<GitHubExport>(
      this.exports.wasm_render_github,
      JSON.stringify({ session, repo })
    );
  }

  renderDiscord(session: BugSession): DiscordExport {
    return this.invoke<DiscordExport>(
      this.exports.wasm_render_discord,
      JSON.stringify(session)
    );
  }
}
