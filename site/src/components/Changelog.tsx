import { useMemo, useState } from "react";
import "../styles/changelog.css";

type Item = { text: string; children: string[] };
type Section = { kind: string; items: Item[] };
type Release = { version: string; date: string | null; unreleased: boolean; prerelease: boolean; url: string; summary: string; sections: Section[] };
type Data = { repository: string; releases: Release[] };

// the few inline forms the changelog uses: `code`, **bold** and [text](url); everything else is escaped
function inline(text: string): string {
  const esc = text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return esc
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, '<a href="$2">$1</a>');
}

export default function Changelog({ data }: { data: Data }) {
  const kinds = useMemo(() => [...new Set(data.releases.flatMap((r) => r.sections.map((s) => s.kind)))], [data]);
  const [kind, setKind] = useState<string>("All");
  const releases = data.releases.filter((r) => !r.unreleased || r.sections.some((s) => s.items.length));
  const latest = releases.find((r) => !r.unreleased);

  return (
    <div className="changelog">
      <div className="cl-top">
        <div className="cl-filters" role="group" aria-label="Filter by kind of change">
          {["All", ...kinds].map((k) => (
            <button key={k} type="button" aria-pressed={kind === k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{k}</button>
          ))}
        </div>
        <a className="cl-feed" href={`${import.meta.env.BASE_URL.replace(/\/$/, "")}/changelog.xml`}>Subscribe (Atom feed)</a>
      </div>
      {releases.map((r) => {
        const sections = r.sections.filter((s) => kind === "All" || s.kind === kind);
        if (!sections.length) return null;
        const id = r.unreleased ? "unreleased" : `v${r.version}`;
        return (
          <article key={r.version} id={id} className="cl-release">
            <header>
              <h2><a href={`#${id}`}>{r.unreleased ? "Unreleased" : r.version}</a></h2>
              <div className="cl-meta">
                {r === latest ? <span className="cl-badge latest">Latest</span> : null}
                {r.prerelease && !r.unreleased ? <span className="cl-badge">Pre-release</span> : null}
                {r.date ? <time dateTime={r.date}>{r.date}</time> : null}
                <a href={r.url}>{r.unreleased ? "Commits" : "Release and downloads"}</a>
              </div>
            </header>
            {r.summary ? <p className="cl-summary" dangerouslySetInnerHTML={{ __html: inline(r.summary) }} /> : null}
            {sections.map((s) => (
              <section key={s.kind}>
                <h3>{s.kind}</h3>
                <ul>
                  {s.items.map((it, i) => (
                    <li key={i}>
                      <span dangerouslySetInnerHTML={{ __html: inline(it.text) }} />
                      {it.children.length ? (
                        <ul>
                          {it.children.map((c, j) => (
                            <li key={j} dangerouslySetInnerHTML={{ __html: inline(c) }} />
                          ))}
                        </ul>
                      ) : null}
                    </li>
                  ))}
                </ul>
              </section>
            ))}
          </article>
        );
      })}
    </div>
  );
}
