import { useRef, useState } from "react";
import gsap from "gsap";
import { useGSAP } from "@gsap/react";
import { Pause, Play } from "@phosphor-icons/react";
import "../../styles/film.css";

gsap.registerPlugin(useGSAP);

// The launch film, played in the page: one GSAP timeline of eight scenes on a 1280x720 stage that is scaled to fit.
// What it says comes from the project's own docs (README, how it works, sharing); nothing here is measured or invented.
// The captions under the stage are real text, so the film reads at any size; the stage itself is decoration for the eye.

const W = 1280;
const SCENES = [
  { id: "gap", label: "The gap", start: 0, caption: "Agents edit many files fast. Git only sees the result when someone commits." },
  { id: "what", label: "What it is", start: 5, caption: "Tracewise is a flight recorder for your code: who changed every line, when, and why." },
  { id: "ask", label: "Ask a line", start: 9.5, caption: "Ask any line who wrote it, and why. In the terminal, it is one command." },
  { id: "app", label: "Desktop app", start: 16.5, caption: "The desktop app shows every change live, with its author, its reason and its diff." },
  { id: "editors", label: "Editors", start: 23, caption: "In Zed and VS Code the answer is on the line, and a save can ask for the reason." },
  { id: "undo", label: "Undo", start: 28.5, caption: "Take back what an agent did, by author. Your own edits stay." },
  { id: "share", label: "Share", start: 35, caption: "The history stays on your machine. Turn sharing on and it travels through git, signed." },
  { id: "go", label: "Install", start: 41, caption: "One command to install it. Free and open source." },
] as const;
const END = 46;

const CODE = [
  { who: "base", t: "fn parse(input: &str) -> Result<Ast> {" },
  { who: "claude", t: "    let tokens = lex(input)?;" },
  { who: "base", t: "    build(tokens)" },
  { who: "base", t: "}" },
  { who: "you", t: "#[test]" },
  { who: "you", t: "fn empty_input_is_an_empty_tree() {" },
  { who: "you", t: '    assert!(parse("").is_ok());' },
  { who: "you", t: "}" },
];

const fmt = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

// typewriter: writes the first n characters of `text` as the tween runs, so it also plays backwards when scrubbed
function typed(tl: gsap.core.Timeline, el: Element | null, text: string, at: number, cps = 30) {
  if (!el) return;
  const o = { n: 0 };
  tl.fromTo(
    o,
    { n: 0 },
    {
      n: text.length,
      duration: text.length / cps,
      ease: "none",
      onUpdate: () => {
        el.textContent = text.slice(0, Math.round(o.n));
      },
    },
    at,
  );
}

export default function LaunchFilm({ base }: { base: string }) {
  const root = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const range = useRef<HTMLInputElement>(null);
  const clock = useRef<HTMLSpanElement>(null);
  const tlRef = useRef<gsap.core.Timeline | null>(null);
  const wantPlay = useRef(true); // false once the visitor pauses it
  const visible = useRef(false);
  const [scene, setScene] = useState(0);
  const [playing, setPlaying] = useState(false);
  const sceneRef = useRef(0);

  useGSAP(
    () => {
      const q = (s: string) => root.current!.querySelector(s);
      const all = (s: string) => gsap.utils.toArray<HTMLElement>(s, root.current!);
      const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      if (reduced) wantPlay.current = false;

      // fit the 1280x720 stage to its box
      const fit = () => {
        const w = frame.current!.clientWidth;
        gsap.set(".f-stage", { scale: w / W, transformOrigin: "0 0" });
      };
      fit();
      const ro = new ResizeObserver(fit);
      ro.observe(frame.current!);

      const tl = gsap.timeline({ paused: true, repeat: -1, repeatDelay: 1.2, defaults: { ease: "power2.out", duration: 0.5 } });
      tlRef.current = tl;

      // every scene fades in at its start and out just before the next
      const scs = SCENES.map((s) => q(`.f-s-${s.id}`));
      SCENES.forEach((s, i) => {
        const end = i + 1 < SCENES.length ? SCENES[i + 1].start : END;
        tl.addLabel(s.id, s.start);
        tl.fromTo(scs[i], { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.4 }, s.start);
        tl.to(scs[i], { autoAlpha: 0, duration: 0.35 }, end - 0.35);
      });

      // 1. the gap: edits by different authors pile up, git has no commit for them
      {
        const t0 = SCENES[0].start;
        tl.fromTo(".f-file", { opacity: 0, x: -24 }, { opacity: 1, x: 0, stagger: 0.18 }, t0 + 0.4);
        tl.fromTo(".f-badge", { opacity: 0, scale: 0.6 }, { opacity: 1, scale: 1, stagger: 0.16, ease: "back.out(2)", duration: 0.35 }, t0 + 0.9);
        tl.fromTo(".f-commit", { opacity: 0 }, { opacity: 1 }, t0 + 0.8);
        const n = { v: 0 };
        tl.fromTo(n, { v: 0 }, { v: 14, duration: 3, ease: "none", onUpdate: () => { const e = q(".f-count"); if (e) e.textContent = String(Math.round(n.v)); } }, t0 + 1);
        tl.fromTo(".f-gap", { opacity: 0, y: 12 }, { opacity: 1, y: 0 }, t0 + 2.4);
      }

      // 2. what it is
      {
        const t0 = SCENES[1].start;
        tl.fromTo(".f-logo", { scale: 0.5, opacity: 0 }, { scale: 1, opacity: 1, ease: "back.out(1.6)", duration: 0.6 }, t0 + 0.2);
        tl.fromTo(".f-name", { y: 24, opacity: 0 }, { y: 0, opacity: 1 }, t0 + 0.5);
        tl.fromTo(".f-tag", { y: 18, opacity: 0 }, { y: 0, opacity: 1, stagger: 0.25 }, t0 + 1.1);
        tl.fromTo(".f-trio span", { y: 14, opacity: 0 }, { y: 0, opacity: 1, stagger: 0.3 }, t0 + 2.2);
      }

      // 3. ask a line (terminal)
      {
        const t0 = SCENES[2].start;
        tl.fromTo(".f-term", { y: 30, opacity: 0 }, { y: 0, opacity: 1 }, t0 + 0.3);
        typed(tl, q(".f-c1"), "tracewise blame src/parser.rs", t0 + 0.9, 34);
        tl.fromTo(".f-b", { opacity: 0, x: -12 }, { opacity: 1, x: 0, stagger: 0.14, duration: 0.3 }, t0 + 2.1);
        typed(tl, q(".f-c2"), "tracewise why src/parser.rs:2", t0 + 3.4, 34);
        tl.fromTo(".f-why", { opacity: 0, y: 8 }, { opacity: 1, y: 0, stagger: 0.25 }, t0 + 4.5);
      }

      // 4. the desktop app, with the menu bar
      {
        const t0 = SCENES[3].start;
        tl.fromTo(".f-win", { y: 40, opacity: 0, scale: 0.96 }, { y: 0, opacity: 1, scale: 1, duration: 0.7 }, t0 + 0.2);
        tl.fromTo(".f-shot1", { scale: 1, transformOrigin: "30% 28%" }, { scale: 1.55, duration: 2.2, ease: "power1.inOut" }, t0 + 1.2);
        tl.to(".f-shot1", { opacity: 0, duration: 0.5 }, t0 + 3.6);
        tl.fromTo(".f-shot2", { opacity: 0 }, { opacity: 1, duration: 0.5 }, t0 + 3.6);
        tl.fromTo(".f-menu", { y: -20, opacity: 0 }, { y: 0, opacity: 1, duration: 0.5 }, t0 + 4.4);
        tl.fromTo(".f-menu li", { opacity: 0, x: 10 }, { opacity: 1, x: 0, stagger: 0.18, duration: 0.3 }, t0 + 4.8);
      }

      // 5. editors
      {
        const t0 = SCENES[4].start;
        tl.fromTo(".f-ed1", { x: -60, opacity: 0 }, { x: 0, opacity: 1, duration: 0.7 }, t0 + 0.3);
        tl.fromTo(".f-ed2", { x: 60, opacity: 0 }, { x: 0, opacity: 1, duration: 0.7 }, t0 + 1.2);
        tl.fromTo(".f-edl", { y: 10, opacity: 0 }, { y: 0, opacity: 1, stagger: 0.4 }, t0 + 1.6);
      }

      // 6. undo by author
      {
        const t0 = SCENES[5].start;
        tl.fromTo(".f-code", { y: 24, opacity: 0 }, { y: 0, opacity: 1 }, t0 + 0.3);
        tl.fromTo(".f-ln", { opacity: 0, x: -16 }, { opacity: 1, x: 0, stagger: 0.1, duration: 0.3 }, t0 + 0.7);
        typed(tl, q(".f-c3"), "tracewise undo --actor claude --since 1h", t0 + 2.0, 32);
        tl.to(".f-ln.claude", { backgroundColor: "rgba(240,113,106,0.28)", duration: 0.3 }, t0 + 3.4);
        tl.to(".f-ln.claude", { height: 0, opacity: 0, duration: 0.5, ease: "power2.in" }, t0 + 3.8);
        tl.fromTo(".f-out", { opacity: 0 }, { opacity: 1 }, t0 + 4.0);
        tl.fromTo(".f-ln.you", { backgroundColor: "rgba(122,167,240,0.07)" }, { backgroundColor: "rgba(122,167,240,0.24)", yoyo: true, repeat: 1, duration: 0.45 }, t0 + 4.3);
      }

      // 7. sharing through git
      {
        const t0 = SCENES[6].start;
        tl.fromTo(".f-node", { y: 20, opacity: 0, scale: 0.9 }, { y: 0, opacity: 1, scale: 1, stagger: 0.25 }, t0 + 0.3);
        tl.fromTo(".f-link", { scaleX: 0 }, { scaleX: 1, transformOrigin: "0 50%", stagger: 0.3, duration: 0.6 }, t0 + 1.2);
        tl.fromTo(".f-dot", { opacity: 0, x: 0 }, { opacity: 1, x: 150, stagger: 0.25, duration: 1.1, ease: "none", repeat: 1 }, t0 + 1.8);
        tl.fromTo(".f-ref", { opacity: 0, y: 10 }, { opacity: 1, y: 0 }, t0 + 2.4);
        tl.fromTo(".f-note", { opacity: 0, y: 10 }, { opacity: 1, y: 0, stagger: 0.3 }, t0 + 3.2);
      }

      // 8. install
      {
        const t0 = SCENES[7].start;
        tl.fromTo(".f-go-logo", { scale: 0.6, opacity: 0 }, { scale: 1, opacity: 1, ease: "back.out(1.6)" }, t0 + 0.2);
        tl.fromTo(".f-go-h", { y: 20, opacity: 0 }, { y: 0, opacity: 1 }, t0 + 0.5);
        tl.fromTo(".f-go-cmd", { opacity: 0 }, { opacity: 1 }, t0 + 1.0);
        typed(tl, q(".f-c4"), "curl -fsSL https://raw.githubusercontent.com/cmdworks/tracewise/main/scripts/install.sh | sh", t0 + 1.2, 48);
        tl.fromTo(".f-go-sub", { opacity: 0, y: 8 }, { opacity: 1, y: 0 }, t0 + 3.2);
      }

      tl.addLabel("end", END);
      tl.set({}, {}, END); // the timeline lasts exactly END seconds

      // keep the scene chips, the scrubber and the clock in step with the playhead
      tl.eventCallback("onUpdate", () => {
        const t = tl.time();
        let i = 0;
        SCENES.forEach((s, k) => { if (t >= s.start) i = k; });
        if (i !== sceneRef.current) {
          sceneRef.current = i;
          setScene(i);
        }
        if (range.current) range.current.value = String(t);
        if (clock.current) clock.current.textContent = `${fmt(t)} / ${fmt(END)}`;
      });

      // play while it is on screen, unless the visitor paused it or prefers reduced motion
      const io = new IntersectionObserver(
        ([e]) => {
          visible.current = e.isIntersecting;
          if (e.isIntersecting && wantPlay.current) {
            tl.play();
            setPlaying(true);
          } else {
            tl.pause();
            setPlaying(false);
          }
        },
        { threshold: 0.35 },
      );
      io.observe(root.current!);

      if (reduced) tl.time(SCENES[1].start + 2.8); // a still that already says what it is

      return () => {
        io.disconnect();
        ro.disconnect();
      };
    },
    { scope: root },
  );

  function toggle() {
    const tl = tlRef.current;
    if (!tl) return;
    if (tl.paused()) {
      wantPlay.current = true;
      tl.play();
      setPlaying(true);
    } else {
      wantPlay.current = false;
      tl.pause();
      setPlaying(false);
    }
  }
  function seek(t: number, keep = false) {
    const tl = tlRef.current;
    if (!tl) return;
    tl.time(t);
    if (!keep) {
      wantPlay.current = false;
      tl.pause();
      setPlaying(false);
    }
  }

  const s = (p: string) => `${base}/screens/${p}`;
  return (
    <div className="film" ref={root}>
      <div className="f-frame" ref={frame}>
        <div className="f-stage" aria-hidden="true">
          {/* 1 */}
          <section className="f-sc f-s-gap">
            <div className="f-files">
              {[
                ["src/parser.rs", "claude", "claude"],
                ["src/lexer.rs", "codex", "codex"],
                ["src/errors.rs", "claude", "claude"],
                ["tests/parser.rs", "you", "you via Zed"],
                ["build.sh", "script", "script"],
              ].map(([f, c, l]) => (
                <div className="f-file" key={f}>
                  <code>{f}</code>
                  <span className={`f-badge a-${c}`}>{l}</span>
                </div>
              ))}
            </div>
            <div className="f-git">
              <div className="f-commit"><b>git log</b><br />a3f9c1e  baseline<br /><span>3 hours ago</span></div>
              <div className="f-gap-note"><span className="f-count">0</span> changes since<span className="f-gap2">, and no commit for any of them</span></div>
              <div className="f-gap"><span>The gap between commits</span></div>
            </div>
          </section>

          {/* 2 */}
          <section className="f-sc f-s-what">
            <img className="f-logo" src={`${base}/favicon.svg`} width="120" height="120" alt="" />
            <div className="f-name">Tracewise</div>
            <div className="f-tag">A flight recorder for your code</div>
            <div className="f-tag f-tag2">Who changed every line, when, and why.</div>
            <div className="f-trio"><span>Recorded</span><span>Explained</span><span>Reversible</span></div>
          </section>

          {/* 3 */}
          <section className="f-sc f-s-ask">
            <div className="f-term">
              <div className="f-bar"><i /><i /><i /><em>parser — zsh</em></div>
              <pre>
                <span className="p">$</span> <span className="f-c1" />
{"\n"}
                <span className="f-b a-base">   1 baseline  | fn parse(input: &amp;str) -&gt; Result&lt;Ast&gt; {"{"}</span>{"\n"}
                <span className="f-b a-claude">   2 claude    | {"    "}let tokens = lex(input)?;   &lt;- "handle empty input without panicking"</span>{"\n"}
                <span className="f-b a-base">   3 baseline  | {"    "}build(tokens)</span>{"\n"}
                <span className="f-b a-you">   4 you       | {"    "}assert!(parse("").is_ok());   &lt;- "add a test for the empty input case"</span>{"\n\n"}
                <span className="p">$</span> <span className="f-c2" />
{"\n"}
                <span className="f-why">Line 2 in src/parser.rs changed by claude</span>{"\n"}
                <span className="f-why a-claude">Why: handle empty input without panicking</span>
              </pre>
            </div>
          </section>

          {/* 4 */}
          <section className="f-sc f-s-app">
            <div className="f-win">
              <div className="f-bar"><i /><i /><i /><em>Tracewise</em></div>
              <div className="f-shotbox">
                <img className="f-shot1" src={s("app-timeline.png")} alt="" />
                <img className="f-shot2" src={s("app-inspector.png")} alt="" />
              </div>
            </div>
            <ul className="f-menu">
              <li><b className="dotg" /> Recording · balanced</li>
              <li>Last change: you via Zed</li>
              <li>Stop watcher</li>
              <li>Open Tracewise…</li>
            </ul>
          </section>

          {/* 5 */}
          <section className="f-sc f-s-editors">
            <figure className="f-ed1"><img src={s("editor-zed.png")} alt="" /></figure>
            <figure className="f-ed2"><img src={s("editor-vscode.png")} alt="" /></figure>
            <div className="f-edl f-edl1">Zed: hover, and a popup asks why after a save</div>
            <div className="f-edl f-edl2">VS Code: who and why on every line</div>
          </section>

          {/* 6 */}
          <section className="f-sc f-s-undo">
            <div className="f-code">
              <div className="f-bar"><i /><i /><i /><em>src/parser.rs</em></div>
              <div className="f-lines">
                {CODE.map((l, i) => (
                  <div key={i} className={`f-ln ${l.who}`}><code>{l.t}</code></div>
                ))}
              </div>
              <div className="f-cmd"><span className="p">$</span> <span className="f-c3" /><div className="f-out">reverted: src/parser.rs</div></div>
            </div>
          </section>

          {/* 7 */}
          <section className="f-sc f-s-share">
            <div className="f-row">
              <div className="f-node">Your Mac<small>history stays here</small></div>
              <div className="f-linkbox"><div className="f-link" /><i className="f-dot" /><i className="f-dot d2" /></div>
              <div className="f-node f-remote">Git remote<small>your repo, or a separate one</small></div>
              <div className="f-linkbox"><div className="f-link" /><i className="f-dot" /><i className="f-dot d2" /></div>
              <div className="f-node">Teammate's Mac<small>sees the same history</small></div>
            </div>
            <code className="f-ref">refs/tracewise/device/&lt;id&gt; · hidden refs, signed batches</code>
            <div className="f-notes"><span className="f-note">Off until you turn it on</span><span className="f-note">Never in your branches</span><span className="f-note">tracewise doctor --verify checks it</span></div>
          </section>

          {/* 8 */}
          <section className="f-sc f-s-go">
            <img className="f-go-logo" src={`${base}/favicon.svg`} width="96" height="96" alt="" />
            <div className="f-go-h">Install it in one line</div>
            <div className="f-go-cmd"><span className="p">$</span> <span className="f-c4" /></div>
            <div className="f-go-sub">macOS now · Linux and Windows planned · GPL v3 or later</div>
          </section>
        </div>
      </div>

      <p className="f-caption" aria-live="polite"><span className="f-step">{scene + 1} of {SCENES.length}</span> {SCENES[scene].caption}</p>

      <div className="f-ctl">
        <button type="button" className="f-pp" onClick={toggle} aria-label={playing ? "Pause the film" : "Play the film"}>
          {playing ? <Pause size={20} weight="bold" aria-hidden /> : <Play size={20} weight="bold" aria-hidden />}
        </button>
        <input ref={range} className="f-range" type="range" min={0} max={END} step={0.05} defaultValue={0} aria-label="Position in the film" onInput={(e) => seek(Number((e.target as HTMLInputElement).value))} />
        <span ref={clock} className="f-clock">0:00 / {fmt(END)}</span>
      </div>
      <div className="f-chips" role="group" aria-label="Jump to a scene">
        {SCENES.map((sc, i) => (
          <button key={sc.id} type="button" className={i === scene ? "on" : ""} aria-current={i === scene} onClick={() => seek(sc.start + 0.2, true)}>
            {sc.label}
          </button>
        ))}
      </div>
    </div>
  );
}
