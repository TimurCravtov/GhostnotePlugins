#!/usr/bin/env node
// Asks GitHub which files the current version of each plugin was released with and writes
// build/releases.json, so the website only offers downloads that exist. Needs `gh` signed in.
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { plugins, REPO, root } from "./lib.mjs";

const found = {};
for (const p of plugins()) {
  const res = spawnSync("gh", ["release", "view", p.tag, "--repo", REPO, "--json", "assets"], { encoding: "utf8" });
  if (res.error) throw res.error;
  if (res.status !== 0) {
    if (!/not found/i.test(res.stderr)) throw new Error(res.stderr);
    console.log(`${p.tag}: not released yet`);
    continue;
  }
  found[p.slug] = Object.fromEntries(JSON.parse(res.stdout).assets.map((a) => [a.name, a.size]));
  console.log(`${p.tag}: ${Object.keys(found[p.slug]).length} files`);
}
mkdirSync(join(root, "build"), { recursive: true });
writeFileSync(join(root, "build", "releases.json"), JSON.stringify(found, null, 2));
