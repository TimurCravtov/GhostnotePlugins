#!/usr/bin/env node
// Draws the pictures that chats and social networks show for a link: site/public/og.png for the home
// page and plugins/*/page/og.png for each plugin, from their covers and texts. Needs Chrome, Edge or
// Chromium (CHROME=/path if it isn't found). Run it after a change to either: npm run og
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { plugins, root, run } from "./lib.mjs";

const chrome = [
  process.env.CHROME,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
].find((path) => path && existsSync(path));
if (!chrome) throw new Error("No Chrome, Edge or Chromium found. Set CHROME to its path.");

const data = (path, type) => `data:${type};base64,${readFileSync(path).toString("base64")}`;
const font = data(join(root, "node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2"), "font/woff2");
const logo = data(join(root, "site/public/logo.png"), "image/png");
const esc = (text) => text.replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]);
const temp = join(root, "build", "og");
mkdirSync(temp, { recursive: true });

/** One 1200x630 card. The windows' own colours light it from behind. */
function draw(out, { title, text, note, covers }) {
  const pictures = covers.map((path) => data(path, "image/png"));
  const html = `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:Inter;src:url(${font}) format("woff2");font-weight:100 900}
*{box-sizing:border-box;margin:0}
body{width:1200px;height:630px;overflow:hidden;background:#0c0c0d;color:#eee;font-family:Inter;position:relative}
.glow{position:absolute;width:900px;height:620px;object-fit:cover;filter:blur(80px) saturate(2.6) brightness(2.1);opacity:.6}
.glow.a{right:-160px;top:-40px}.two .glow.a{right:-260px;top:-240px}.glow.b{right:120px;top:270px}
.shade{position:absolute;inset:0;background:linear-gradient(90deg,#0c0c0d 26%,rgba(12,12,13,.6) 48%,rgba(12,12,13,.05))}
.stage{position:absolute;inset:0;perspective:1700px}
.win{position:absolute;border-radius:14px;box-shadow:0 0 0 1px rgba(255,255,255,.16),0 40px 90px rgba(0,0,0,.75);transform:rotateY(-17deg) rotateX(5deg) rotateZ(1.5deg)}
.one .win{width:690px;left:548px;top:104px}
.two .win.a{width:640px;left:640px;top:16px}.two .win.b{width:640px;left:520px;top:232px}
.text{position:absolute;left:64px;top:0;bottom:0;width:470px;display:flex;flex-direction:column;justify-content:center;gap:22px}
.brand{display:flex;align-items:center;gap:14px;font-size:25px;font-weight:600;color:#d8d8d8;letter-spacing:-.01em}
.brand img{width:44px;height:44px}
h1{font-size:${title.length > 24 ? 58 : 80}px;line-height:1.02;letter-spacing:-.045em;font-weight:750;text-wrap:balance}
p{font-size:29px;line-height:1.3;color:#cfcfcf;letter-spacing:-.015em;text-wrap:balance}
.note{align-self:flex-start;font-size:21px;font-weight:600;color:#0f0f0f;background:#b8aef5;border-radius:99px;padding:9px 20px;margin-top:6px}
</style><body class="${pictures.length > 1 ? "two" : "one"}">
${pictures.map((src, i) => `<img class="glow ${"ab"[i]}" src="${src}">`).join("")}<div class="shade"></div>
<div class="stage">${pictures.map((src, i) => `<img class="win ${"ab"[i]}" src="${src}">`).join("")}</div>
<div class="text"><div class="brand"><img src="${logo}">Ghostnote Plugins</div><h1>${esc(title)}</h1><p>${esc(text)}</p><div class="note">${esc(note)}</div></div>`;
  const page = join(temp, "card.html");
  writeFileSync(page, html);
  run(chrome, ["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--window-size=1200,630", `--user-data-dir=${join(temp, "profile")}`, "--virtual-time-budget=3000", `--screenshot=${out}`, pathToFileURL(page).href], { stdio: "ignore" });
}

const all = plugins();
const cover = (p) => join(p.dir, "page", "cover.png");
for (const p of all) {
  draw(join(p.dir, "page", "og.png"), { title: p.name.replace(/^Ghostnote /, ""), text: p.tagline, note: "Free · Play it in your browser", covers: [cover(p)] });
}
// Two windows fit on the home page's card.
draw(join(root, "site/public/og.png"), { title: "Free plugins you can play in your browser", text: "Open-source VST3 instruments for any DAW", note: "Try before you install", covers: all.slice(0, 2).map(cover) });
