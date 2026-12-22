#!/usr/bin/env node
// Redraws the pictures in plugins/*/page/media with the plugin's own drawing code, no host needed.
// Run it after changing how a window looks: npm run media
import { mkdirSync, mkdtempSync, readdirSync, copyFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { plugins, run } from "./lib.mjs";

for (const p of plugins()) {
  const temp = mkdtempSync(join(tmpdir(), "ghostnote-media-"));
  run("cargo", ["run", "--release", "--locked", "-p", p.crate, "--example", "screenshot", "--", temp, "2"]);
  const media = join(p.dir, "page", "media");
  mkdirSync(media, { recursive: true });
  for (const f of readdirSync(temp)) copyFileSync(join(temp, f), join(media, f.toLowerCase().replaceAll(" ", "-")));
  copyFileSync(join(media, `${p.cover}.png`), join(p.dir, "page", "cover.png"));
  rmSync(temp, { recursive: true });
}
