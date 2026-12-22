#!/usr/bin/env node
// Prints which plugins still have to be built for which platforms, as a matrix for release.yml.
// Reads build/releases.json, which scripts/releases.mjs writes.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { plugins, root } from "./lib.mjs";

const systems = {
  windows: { os: "windows-latest", targets: "x86_64-pc-windows-msvc" },
  macos: { os: "macos-latest", targets: "aarch64-apple-darwin,x86_64-apple-darwin" },
  linux: { os: "ubuntu-22.04", targets: "x86_64-unknown-linux-gnu" }, // an older glibc runs on more systems
};
const released = JSON.parse(readFileSync(join(root, "build", "releases.json"), "utf8"));
const builds = plugins().flatMap((p) =>
  Object.entries(p.files)
    .filter(([, files]) => files.some((f) => !released[p.slug]?.[f]))
    .map(([platform]) => ({ plugin: p.slug, name: p.name, platform, ...systems[platform] })),
);
console.log(`builds=${JSON.stringify(builds)}`);
