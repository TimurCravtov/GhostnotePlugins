// The website. The pages about each plugin live in plugins/*/page, everything shared in site/.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig } from "astro/config";
import { plugins, REPO, root } from "./scripts/lib.mjs";

const json = (...path) => (existsSync(join(root, ...path)) ? JSON.parse(readFileSync(join(root, ...path), "utf8")) : null);
const releases = json("build", "releases.json") ?? {};

const data = plugins().map(({ dir, ...p }) => ({
  ...p,
  demo: json("build", "demo", `${p.slug}.json`),
  downloads: Object.fromEntries(
    Object.entries(p.files).map(([platform, files]) => [
      platform,
      files
        .filter((name) => releases[p.slug]?.[name])
        .map((name) => ({ name, size: releases[p.slug][name], url: `https://github.com/${REPO}/releases/download/${p.tag}/${name}` })),
    ]),
  ),
}));

// GitHub Pages says where it puts the site: on our own domain, or under github.io without one.
const site = new URL((process.env.SITE_URL || "https://plugins.ghostnotedaw.com").replace(/^http:/, "https:"));

export default defineConfig({
  site: site.origin,
  base: site.pathname,
  trailingSlash: "always",
  srcDir: "./site/src",
  publicDir: "./site/public",
  outDir: "./dist",
  devToolbar: { enabled: false },
  vite: {
    define: { __PLUGINS__: JSON.stringify(data), __REPO__: JSON.stringify(`https://github.com/${REPO}`) },
    server: { fs: { allow: [root] } },
  },
});
