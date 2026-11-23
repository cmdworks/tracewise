import type { APIRoute } from "astro";
import data from "../data/changelog.json";

// An Atom feed of the releases, built from the same data as the changelog page.
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export const GET: APIRoute = ({ site }) => {
  const base = import.meta.env.BASE_URL.replace(/\/$/, "");
  const home = new URL(`${base}/changelog/`, site).href;
  const releases = data.releases.filter((r) => !r.unreleased && r.date);
  const entries = releases
    .map((r) => {
      const body = r.sections.map((s) => `<h3>${esc(s.kind)}</h3><ul>${s.items.map((i) => `<li>${esc(i.text)}</li>`).join("")}</ul>`).join("");
      return `<entry><title>Tracewise ${esc(r.version)}</title><id>${esc(r.url)}</id><link href="${esc(r.url)}"/><updated>${r.date}T00:00:00Z</updated><content type="html">${esc(body)}</content></entry>`;
    })
    .join("");
  const updated = releases[0]?.date ?? "2026-01-01";
  const xml = `<?xml version="1.0" encoding="utf-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Tracewise changelog</title><id>${esc(home)}</id><link href="${esc(home)}"/><updated>${updated}T00:00:00Z</updated>${entries}</feed>`;
  return new Response(xml, { headers: { "Content-Type": "application/atom+xml; charset=utf-8" } });
};
