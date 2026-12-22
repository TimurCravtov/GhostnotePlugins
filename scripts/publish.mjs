#!/usr/bin/env node
// Puts the files that release.yml built and tested (one folder per plugin and platform) into the
// GitHub release of each plugin's current version, creating it if needed.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { plugins, REPO, root, run } from "./lib.mjs";

const built = resolve(process.argv[2] ?? "built");
let count = 0;
for (const p of plugins()) {
  const files = Object.entries(p.files)
    .flatMap(([platform, names]) => names.map((n) => join(built, `${p.slug}-${platform}`, n)))
    .filter((f) => existsSync(f));
  if (!files.length) continue;
  const exists = spawnSync("gh", ["release", "view", p.tag, "--repo", REPO]).status === 0;
  if (!exists) {
    const notes = join(root, "notes.md");
    writeFileSync(notes, changes(p));
    run("gh", ["release", "create", p.tag, "--repo", REPO, "--target", process.env.GITHUB_SHA ?? "main", "--title", `${p.name} ${p.version}`, "--notes-file", notes]);
  }
  run("gh", ["release", "upload", p.tag, "--repo", REPO, "--clobber", ...files]);
  count += files.length;
}
if (!count) {
  console.error("Nothing to publish: every platform failed.");
  process.exit(1);
}

/** The part of the plugin's changelog about this version. */
function changes(p) {
  const text = readFileSync(join(p.dir, "CHANGELOG.md"), "utf8");
  const part = text.split(/^## /m).find((s) => s.startsWith(p.version));
  if (!part) throw new Error(`plugins/${p.folder}/CHANGELOG.md says nothing about ${p.version}`);
  return part.slice(part.indexOf("\n")).trim() + "\n";
}
