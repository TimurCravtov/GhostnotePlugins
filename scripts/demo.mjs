#!/usr/bin/env node
// Builds the browser demo of every plugin that has one (src/web.rs) into site/public/demo, and
// writes down its presets for the pages. Needs: rustup target add wasm32-unknown-unknown
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { plugins, root, run, targetDir } from "./lib.mjs";

const out = join(root, "site", "public", "demo");
const notes = join(root, "build", "demo");
mkdirSync(out, { recursive: true });
mkdirSync(notes, { recursive: true });

for (const p of plugins().filter((p) => existsSync(join(p.dir, "src", "web.rs")))) {
  run("cargo", ["build", "--locked", "--profile", "web", "-p", p.crate, "--lib", "--target", "wasm32-unknown-unknown"]);
  const wasm = join(targetDir, "wasm32-unknown-unknown", "web", `${p.crate.replaceAll("-", "_")}.wasm`);
  const bytes = readFileSync(wasm);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const x = instance.exports;
  const [at, length] = [x.presets(), x.presets_len()]; // first: these calls can move the memory
  const presets = JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, at, length)));
  writeFileSync(join(notes, `${p.slug}.json`), JSON.stringify({ width: x.window_width(), height: x.window_height(), presets }));
  copyFileSync(wasm, join(out, `${p.slug}.wasm`));
  console.log(`${p.name}: ${(bytes.length / 1024).toFixed(0)} KB, ${presets.length} presets`);
}
