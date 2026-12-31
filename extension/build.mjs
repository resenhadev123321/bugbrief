import esbuild from "esbuild";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const distDir = path.join(__dirname, "dist");

fs.rmSync(distDir, { recursive: true, force: true });
fs.mkdirSync(distDir, { recursive: true });

// Bundle extension entry points cleanly without heavy frameworks
await esbuild.build({
  entryPoints: {
    background: path.join(__dirname, "src/background/sw.ts"),
    content: path.join(__dirname, "src/content/content.ts"),
    hook: path.join(__dirname, "src/content/hook.ts"),
    popup: path.join(__dirname, "src/popup/popup.ts"),
    review: path.join(__dirname, "src/review/review.ts"),
  },
  bundle: true,
  outdir: distDir,
  format: "iife",
  target: ["chrome116"],
  sourcemap: false,
  minify: false,
});

// Copy static MV3 manifest and UI HTML/CSS
const staticFiles = [
  ["manifest.json", "manifest.json"],
  ["src/popup/popup.html", "popup.html"],
  ["src/popup/popup.css", "popup.css"],
  ["src/review/review.html", "review.html"],
  ["src/review/review.css", "review.css"],
];

for (const [srcRel, dstRel] of staticFiles) {
  fs.copyFileSync(path.join(__dirname, srcRel), path.join(distDir, dstRel));
}

// Copy extension logo icons
const iconsSrcDir = path.join(__dirname, "icons");
const iconsDistDir = path.join(distDir, "icons");
if (fs.existsSync(iconsSrcDir)) {
  fs.mkdirSync(iconsDistDir, { recursive: true });
  for (const file of fs.readdirSync(iconsSrcDir)) {
    fs.copyFileSync(path.join(iconsSrcDir, file), path.join(iconsDistDir, file));
  }
}

// Copy compiled Rust WASM core binary
const wasmSrc = path.join(
  rootDir,
  "target/wasm32-unknown-unknown/release/bugbrief_wasm.wasm"
);
const wasmDst = path.join(distDir, "bugbrief_wasm.wasm");

if (fs.existsSync(wasmSrc)) {
  fs.copyFileSync(wasmSrc, wasmDst);
  const kb = (fs.statSync(wasmDst).size / 1024).toFixed(1);
  console.log(`[build] Extensão compilada em extension/dist/ (bugbrief_wasm.wasm: ${kb} KB)`);
} else {
  console.warn(
    `[build] Aviso: ${wasmSrc} não encontrado. Rode: cargo build -p bugbrief-wasm --target wasm32-unknown-unknown --release`
  );
}
