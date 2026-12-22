#!/usr/bin/env node
// Builds a plugin and packs it for the platform this runs on.
//
//   npm run package -- guitar                      this computer's platform, into dist/
//   npm run package -- guitar --platform windows   cross-build from Linux (needs mingw-w64 and nsis)
//   npm run package -- guitar --bundle-only        only build/<platform>/<Name>.vst3
//
// The installers are not signed: that needs certificates, which would go in here.
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { plugin, root, run, targetDir } from "./lib.mjs";

const args = process.argv.slice(2);
const slug = args.find((a, i) => !a.startsWith("--") && args[i - 1] !== "--platform");
if (!slug) {
  console.error("usage: npm run package -- <plugin> [--platform windows|macos|linux] [--bundle-only]");
  process.exit(2);
}
const here = { win32: "windows", darwin: "macos", linux: "linux" }[process.platform];
const platform = args.includes("--platform") ? args[args.indexOf("--platform") + 1] : here;
const p = plugin(slug);
const lib = p.crate.replaceAll("-", "_");

const targets = {
  windows: [here === "windows" ? "x86_64-pc-windows-msvc" : "x86_64-pc-windows-gnu"],
  macos: ["aarch64-apple-darwin", "x86_64-apple-darwin"],
  linux: ["x86_64-unknown-linux-gnu"],
}[platform];
if (!targets) throw new Error(`Unknown platform ${platform}`);
const built = { windows: `${lib}.dll`, macos: `lib${lib}.dylib`, linux: `lib${lib}.so` }[platform];

// ---- build ----
const env = { ...process.env };
if (platform === "windows") {
  // The C runtime goes into the plugin, so nobody has to install Microsoft's redistributable.
  env.RUSTFLAGS = `${env.RUSTFLAGS ?? ""} -C target-feature=+crt-static`.trim();
}
if (platform === "macos") env.MACOSX_DEPLOYMENT_TARGET = "11.0";
for (const target of targets) {
  run("cargo", ["build", "--release", "--locked", "-p", p.crate, "--lib", "--target", target], { env });
}
const libraries = targets.map((t) => join(targetDir, t, "release", built));

// ---- bundle: the folder layout every VST3 host expects ----
const bundle = join(root, "build", platform, `${p.name}.vst3`);
rmSync(bundle, { recursive: true, force: true });
const contents = join(bundle, "Contents");
const binary = {
  windows: join(contents, "x86_64-win", `${p.name}.vst3`),
  macos: join(contents, "MacOS", p.name),
  linux: join(contents, "x86_64-linux", `${p.name}.so`),
}[platform];
mkdirSync(dirname(binary), { recursive: true });
if (platform === "macos") {
  run("lipo", ["-create", ...libraries, "-output", binary]);
  writeFileSync(join(contents, "Info.plist"), infoPlist());
  writeFileSync(join(contents, "PkgInfo"), "BNDL????");
} else {
  copyFileSync(libraries[0], binary);
}
// The licenses travel inside the plugin, so they are there however it is passed on.
const resources = join(contents, "Resources");
mkdirSync(resources, { recursive: true });
for (const f of ["LICENSE", "NOTICE"]) copyFileSync(join(root, f), join(resources, `${f}.txt`));
writeFileSync(join(resources, "Third-party licenses.txt"), thirdParty());
if (platform === "macos") run("codesign", ["--force", "--sign", "-", bundle]); // "-": valid, but by nobody in particular
console.log(`Built ${bundle}`);
if (args.includes("--bundle-only")) process.exit(0);

// ---- pack ----
const dist = join(root, "dist-plugins");
mkdirSync(dist, { recursive: true });
const [main, archive] = p.files[platform].map((f) => join(dist, f));
for (const f of [main, archive]) if (f) rmSync(f, { force: true });
const folder = dirname(bundle);

if (platform === "windows") {
  const local = "C:\\Program Files (x86)\\NSIS\\makensis.exe";
  const defines = { NAME: p.name, VERSION: p.version, SLUG: p.slug, BUNDLE: bundle, OUTFILE: main };
  run(here === "windows" && existsSync(local) ? local : "makensis", [
    "-V2",
    ...Object.entries(defines).map(([k, v]) => `-D${k}=${v}`),
    join(root, "installer", "windows.nsi"),
  ]);
  // Windows' own tar writes ZIP files; Git Bash would find its GNU tar first, which can't.
  const tar = join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe");
  if (here === "windows") run(tar, ["-a", "-c", "-f", archive, "-C", folder, basename(bundle)]);
  else run("zip", ["-qr", archive, basename(bundle)], { cwd: folder });
} else if (platform === "macos") {
  const payload = join(root, "build", "macos-payload");
  rmSync(payload, { recursive: true, force: true });
  cpSync(bundle, join(payload, basename(bundle)), { recursive: true });
  // Without this macOS would "update" another copy of the plugin wherever it finds one.
  const components = join(root, "build", "components.plist");
  run("pkgbuild", ["--analyze", "--root", payload, components]);
  run("plutil", ["-replace", "0.BundleIsRelocatable", "-bool", "NO", components]);
  run("pkgbuild", [
    "--root", payload, "--component-plist", components, "--identifier", p.bundleId, "--version", p.version,
    "--install-location", "/Library/Audio/Plug-Ins/VST3", main,
  ]);
  run("ditto", ["-c", "-k", "--keepParent", bundle, archive]);
} else {
  const name = basename(main, ".tar.gz");
  const stage = join(root, "build", name);
  rmSync(stage, { recursive: true, force: true });
  cpSync(bundle, join(stage, basename(bundle)), { recursive: true });
  copyFileSync(join(root, "installer", "linux-install.sh"), join(stage, "install.sh"));
  chmodSync(join(stage, "install.sh"), 0o755);
  run("tar", ["-czf", main, "--owner=0", "--group=0", "-C", dirname(stage), name]);
}
for (const f of [main, archive]) if (f) console.log(`Packed ${f}`);

function infoPlist() {
  const entries = {
    CFBundleDevelopmentRegion: "English",
    CFBundleExecutable: p.name,
    CFBundleIdentifier: p.bundleId,
    CFBundleInfoDictionaryVersion: "6.0",
    CFBundleName: p.name,
    CFBundlePackageType: "BNDL",
    CFBundleShortVersionString: p.version,
    CFBundleSignature: "????",
    CFBundleVersion: p.version,
    LSMinimumSystemVersion: "11.0",
  };
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
${Object.entries(entries).map(([k, v]) => `  <key>${k}</key>\n  <string>${v}</string>`).join("\n")}
</dict>
</plist>
`;
}

/** The license texts of everything that is compiled into the plugin. */
function thirdParty() {
  const meta = JSON.parse(
    run("cargo", ["metadata", "--locked", "--format-version", "1", "--filter-platform", targets[0]], {
      stdio: ["ignore", "pipe", "inherit"],
      maxBuffer: 1 << 28,
    }),
  );
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const packages = new Map(meta.packages.map((x) => [x.id, x]));
  const seen = new Set();
  const visit = (id) => {
    if (seen.has(id)) return;
    seen.add(id);
    // Build and test tools are not in the finished plugin.
    for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) visit(d.pkg);
  };
  const own = meta.packages.find((x) => x.name === p.crate).id;
  visit(own);
  seen.delete(own);
  const parts = [...seen]
    .map((id) => packages.get(id))
    .sort((a, b) => a.name.localeCompare(b.name))
    .map((x) => {
      const dir = dirname(x.manifest_path);
      const texts = readdirSync(dir)
        .filter((f) => /^(licen[sc]e|copying|copyright|notice)/i.test(f))
        .map((f) => join(dir, f))
        .filter((f) => !f.endsWith(".rs"))
        .map((f) => { try { return readFileSync(f, "utf8").trim(); } catch { return ""; } })
        .filter(Boolean);
      return `${"=".repeat(78)}\n${x.name} ${x.version} (${x.license ?? "see below"})\n${x.repository ?? ""}\n${"=".repeat(78)}\n\n${texts.join("\n\n---\n\n") || "Its license text is at the address above."}`;
    });
  const font = join(p.dir, "assets", "fonts", "OFL.txt");
  if (existsSync(font)) parts.push(`${"=".repeat(78)}\nInter font\n${"=".repeat(78)}\n\n${readFileSync(font, "utf8").trim()}`);
  return `${p.name} contains the following software.\n\n${parts.join("\n\n\n")}\n`;
}
