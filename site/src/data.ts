// Filled in by astro.config.mjs from plugins/*/plugin.json.
declare const __PLUGINS__: Plugin[];
declare const __REPO__: string;

export type Platform = "windows" | "macos" | "linux";

export interface Plugin {
  /** The short name in web addresses. */
  slug: string;
  /** Its folder in plugins/. */
  folder: string;
  name: string;
  kind: string;
  formats: string[];
  tagline: string;
  summary: string;
  version: string;
  tag: string;
  /** Systems where the plugin draws its own window. */
  window: Platform[];
  demo: { width: number; height: number; presets: { name: string; group: string }[] } | null;
  downloads: Record<Platform, { name: string; size: number; url: string }[]>;
}

export const plugins = __PLUGINS__;
export const repo = __REPO__;
export const platformNames: Record<Platform, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };

/** A path on this site, with the base it is served under. */
export const path = (to = "") => `${import.meta.env.BASE_URL.replace(/\/$/, "")}/${to}`;
export const megabytes = (bytes: number) => `${(bytes / 1e6).toFixed(1)} MB`;
