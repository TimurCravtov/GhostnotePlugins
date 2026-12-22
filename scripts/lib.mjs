// What the scripts and the website know about the plugins in this repository.
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const REPO = "TimurCravtov/GhostnotePlugins";

/**
 * Every folder in plugins/ with a plugin.json. The version comes from its Cargo.toml. `slug` is the
 * short name in web addresses, release tags and commands; the folder may be called something else.
 */
export function plugins() {
  const dir = join(root, "plugins");
  return readdirSync(dir)
    .filter((folder) => existsSync(join(dir, folder, "plugin.json")))
    .map((folder) => {
      const info = JSON.parse(readFileSync(join(dir, folder, "plugin.json"), "utf8"));
      const version = readFileSync(join(dir, folder, "Cargo.toml"), "utf8").match(/^version = "(.+)"$/m)?.[1];
      if (!info.slug) throw new Error(`plugins/${folder}/plugin.json has no slug`);
      if (!version) throw new Error(`plugins/${folder}/Cargo.toml has no version`);
      return { ...info, folder, version, dir: join(dir, folder), tag: `${info.slug}-v${version}`, files: files(info.name, version) };
    });
}

export function plugin(slug) {
  const found = plugins().find((p) => p.slug === slug || p.folder === slug);
  if (!found) throw new Error(`There is no plugin "${slug}". Known: ${plugins().map((p) => p.slug).join(", ")}`);
  return found;
}

/** Names of the files in a release, per platform: the installer first, then the plain archive. */
function files(name, version) {
  const base = `${name.replaceAll(" ", "-")}-${version}`;
  return {
    windows: [`${base}-windows-x64-setup.exe`, `${base}-windows-x64.zip`],
    macos: [`${base}-macos.pkg`, `${base}-macos.zip`],
    linux: [`${base}-linux-x64.tar.gz`],
  };
}

export function run(cmd, args, options = {}) {
  console.log(`> ${[cmd, ...args].join(" ")}`);
  const res = spawnSync(cmd, args, { cwd: root, stdio: "inherit", ...options });
  if (res.error) throw res.error;
  if (res.status !== 0) {
    console.error(`${cmd} failed (${res.status ?? res.signal})`);
    process.exit(1);
  }
  return res.stdout?.toString() ?? "";
}

export const targetDir = resolve(root, process.env.CARGO_TARGET_DIR ?? "target");
