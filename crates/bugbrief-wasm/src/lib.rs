//! Minimal, self-contained linear-memory WASM ABI over `bugbrief-core`.
//!
//! Compiles directly with `cargo build -p bugbrief-wasm --target wasm32-unknown-unknown --release`
//! without requiring `wasm-pack` or `wasm-bindgen-cli`, and runs identically in Chrome MV3
//! (`wasm-unsafe-eval`), Tauri WebViews, and Node.js tests.

use bugbrief_core::{
    build_github_issue_url, build_step, redact_session, redact_text, redact_url,
    render_discord_export, render_markdown, BugSession, RawStepInput,
};
use serde::{Deserialize, Serialize};
use std::alloc::{alloc as std_alloc, dealloc as std_dealloc, Layout};
use std::cell::Cell;

thread_local! {
    static LAST_LEN: Cell<usize> = const { Cell::new(0) };
}

#[derive(Serialize)]
struct WasmResponse<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRequest {
    session: BugSession,
    repo: String,
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let size = len.max(1);
    let layout = Layout::from_size_align(size, 1).expect("valid layout");
    unsafe { std_alloc(layout) }
}

#[no_mangle]
pub extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    let size = len.max(1);
    let layout = Layout::from_size_align(size, 1).expect("valid layout");
    unsafe { std_dealloc(ptr, layout) }
}

#[no_mangle]
pub extern "C" fn last_result_len() -> usize {
    LAST_LEN.with(|c| c.get())
}

fn read_utf8(ptr: *const u8, len: usize) -> Result<String, String> {
    if ptr.is_null() && len > 0 {
        return Err("null input pointer".into());
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes)
        .map(|s| s.to_string())
        .map_err(|e| format!("invalid utf-8: {e}"))
}

fn write_output(bytes: &[u8]) -> *mut u8 {
    LAST_LEN.with(|c| c.set(bytes.len()));
    let ptr = alloc(bytes.len());
    if !bytes.is_empty() {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        }
    }
    ptr
}

fn write_json_ok<T: Serialize>(data: T) -> *mut u8 {
    let resp = WasmResponse {
        ok: true,
        data: Some(data),
        error: None,
    };
    let json = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{\"ok\":false,\"error\":\"serialize\"}".to_vec());
    write_output(&json)
}

fn write_json_err(err: impl Into<String>) -> *mut u8 {
    let resp: WasmResponse<()> = WasmResponse {
        ok: false,
        data: None,
        error: Some(err.into()),
    };
    let json = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{\"ok\":false,\"error\":\"serialize\"}".to_vec());
    write_output(&json)
}

#[no_mangle]
pub extern "C" fn wasm_redact_text(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len) {
        Ok(input) => write_json_ok(redact_text(&input)),
        Err(e) => write_json_err(e),
    }
}

#[no_mangle]
pub extern "C" fn wasm_redact_url(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len) {
        Ok(input) => write_json_ok(redact_url(&input)),
        Err(e) => write_json_err(e),
    }
}

#[no_mangle]
pub extern "C" fn wasm_redact_session(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len).and_then(|s| serde_json::from_str::<BugSession>(&s).map_err(|e| e.to_string())) {
        Ok(session) => write_json_ok(redact_session(&session)),
        Err(e) => write_json_err(e),
    }
}

#[no_mangle]
pub extern "C" fn wasm_build_step(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len).and_then(|s| serde_json::from_str::<RawStepInput>(&s).map_err(|e| e.to_string())) {
        Ok(raw) => write_json_ok(build_step(&raw)),
        Err(e) => write_json_err(e),
    }
}

#[no_mangle]
pub extern "C" fn wasm_render_markdown(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len).and_then(|s| serde_json::from_str::<BugSession>(&s).map_err(|e| e.to_string())) {
        Ok(session) => write_json_ok(render_markdown(&session)),
        Err(e) => write_json_err(e),
    }
}

#[no_mangle]
pub extern "C" fn wasm_render_github(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len).and_then(|s| serde_json::from_str::<GitHubRequest>(&s).map_err(|e| e.to_string())) {
        Ok(req) => match build_github_issue_url(&req.session, &req.repo) {
            Ok(exported) => write_json_ok(exported),
            Err(e) => write_json_err(e),
        },
        Err(e) => write_json_err(e),
    }
}

#[no_mangle]
pub extern "C" fn wasm_render_discord(ptr: *const u8, len: usize) -> *mut u8 {
    match read_utf8(ptr, len).and_then(|s| serde_json::from_str::<BugSession>(&s).map_err(|e| e.to_string())) {
        Ok(session) => write_json_ok(render_discord_export(&session)),
        Err(e) => write_json_err(e),
    }
}
