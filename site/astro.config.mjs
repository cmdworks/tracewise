import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";
import react from "@astrojs/react";

// GitHub Pages serves a project at /<repository>/; SITE_BASE and SITE_URL override it (a custom domain uses "/")
const base = process.env.SITE_BASE ?? "/tracewise";
const site = process.env.SITE_URL ?? "https://cmdworks.github.io";

export default defineConfig({
  site,
  base,
  integrations: [
    react(),
    starlight({
      title: "Tracewise",
      description: "A flight recorder for code changes by people and coding agents: who changed every line, when and why. Recorded, explained, reversible.",
      logo: { src: "./src/assets/logo.svg", alt: "" },
      favicon: "/favicon.svg",
      social: [{ icon: "github", label: "GitHub", href: "https://github.com/cmdworks/tracewise" }],
      customCss: ["./src/styles/custom.css"],
      components: { SocialIcons: "./src/components/HeaderLinks.astro" },
      lastUpdated: true,
      editLink: { baseUrl: "https://github.com/cmdworks/tracewise/edit/main/" },
      head: [{ tag: "meta", attrs: { name: "theme-color", content: "#e06324" } }],
      sidebar: [
        {
          label: "Install",
          items: [
            { label: "Install", slug: "install" },
            { label: "Command line", slug: "install/cli" },
            { label: "Desktop app", slug: "install/desktop" },
            { label: "VS Code", slug: "install/vscode" },
            { label: "Zed", slug: "install/zed" },
            { label: "Other editors", slug: "install/other-editors" },
          ],
        },
        {
          label: "Guide",
          items: [
            { label: "Getting started", slug: "docs/getting-started" },
            { label: "How it works", slug: "docs/how-it-works" },
            { label: "Desktop app", slug: "docs/desktop-app" },
            { label: "Editors", slug: "docs/editors" },
            { label: "Agents in an editor", slug: "docs/ide-agents" },
          ],
        },
        {
          label: "Reference",
          items: [
            { label: "Commands", slug: "docs/commands" },
            { label: "Configuration", slug: "docs/configuration" },
            { label: "Sharing", slug: "docs/sharing" },
            { label: "JSON output", slug: "docs/json" },
            { label: "Entry points", slug: "docs/internals" },
          ],
        },
        {
          label: "Project",
          items: [
            { label: "Roadmap", slug: "docs/roadmap" },
            { label: "Changelog", slug: "changelog" },
            { label: "Contributing", slug: "docs/contributing" },
          ],
        },
      ],
    }),
  ],
});
