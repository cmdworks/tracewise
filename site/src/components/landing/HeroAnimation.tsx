import { useEffect, useState } from "react";
import { Pause, Play } from "@phosphor-icons/react";
import "../../styles/animation.css";

// What Tracewise does, in four steps that loop: two authors edit one file, every line keeps who and why,
// undo takes back one author's lines, the other's stay. The text is the project's own example (README, docs); nothing is measured.
// Each step is a state; the motion inside it is CSS (see animation.css), so a step change restarts it.

const STEPS = [
  { title: "Agents and people edit the same file", sub: "Claude Code and you, in Zed, in one afternoon." },
  { title: "Every line keeps who wrote it, and why", sub: "Hover a line, or run tracewise blame." },
  { title: "Take back the agent's work", sub: "One command, by author. Your edits are not touched." },
  { title: "Your own edits stay", sub: "The history keeps both, and the undo is recorded too." },
];
const STEP_MS = 4600;

const CODE: { n: number; who: "base" | "claude" | "you"; text: string; label: string }[] = [
  { n: 1, who: "base", text: "fn parse(input: &str) -> Result<Ast> {", label: "baseline" },
  { n: 2, who: "claude", text: "    let tokens = lex(input)?;", label: "claude" },
  { n: 3, who: "base", text: "    build(tokens)", label: "baseline" },
  { n: 4, who: "base", text: "}", label: "baseline" },
  { n: 5, who: "you", text: "#[test]", label: "you via Zed" },
  { n: 6, who: "you", text: "fn empty_input_is_an_empty_tree() {", label: "you via Zed" },
  { n: 7, who: "you", text: '    assert!(parse("").is_ok());', label: "you via Zed" },
  { n: 8, who: "you", text: "}", label: "you via Zed" },
];

export default function HeroAnimation() {
  const [step, setStep] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [reduced, setReduced] = useState(false);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setReduced(true);
      setPlaying(false);
    }
  }, []);

  useEffect(() => {
    if (!playing) return;
    const t = setInterval(() => setStep((s) => (s + 1) % STEPS.length), STEP_MS);
    return () => clearInterval(t);
  }, [playing]);

  return (
    <div className={`anim${reduced ? " still" : ""}`} data-step={step} role="group" aria-label="What Tracewise does, in four steps">
      <div className="anim-stage" aria-hidden="true">
        <div className="anim-code">
          <div className="anim-bar"><i /><i /><i /><span>src/parser.rs</span></div>
          <div className="anim-lines">
            {CODE.map((l) => (
              <div key={l.n} className={`ln ln-${l.n} who-${l.who}`}>
                <span className="n" />
                <code>{l.text}</code>
                <span className="tag">{l.label}</span>
              </div>
            ))}
            <div className="pop">
              <b>claude</b> · 4 min ago
              <span>handle empty input without panicking</span>
            </div>
          </div>
          <div className="anim-term">
            <span className="p">$</span> <span className="cmd">tracewise undo --actor claude</span>
            <div className="out">reverted: src/parser.rs</div>
          </div>
        </div>
        <ol className="anim-ledger">
          <li className="e1"><b>claude</b> modify src/parser.rs<span>"handle empty input without panicking"</span></li>
          <li className="e2"><b>you via Zed</b> modify src/parser.rs<span>"add a test for the empty input case"</span></li>
          <li className="e3"><b>you</b> undo<span>claude's changes in src/parser.rs</span></li>
        </ol>
      </div>
      <div className="anim-foot">
        <div className="anim-cap" aria-live="polite">
          <strong>{STEPS[step].title}</strong>
          <span>{STEPS[step].sub}</span>
        </div>
        <div className="anim-ctl">
          {STEPS.map((s, i) => (
            <button key={s.title} type="button" className={i === step ? "on" : ""} aria-label={`Step ${i + 1}: ${s.title}`} aria-current={i === step} onClick={() => { setStep(i); setPlaying(false); }}>
              <span />
            </button>
          ))}
          <button type="button" className="pp" onClick={() => setPlaying(!playing)} aria-label={playing ? "Pause the animation" : "Play the animation"}>
            {playing ? <Pause size={18} weight="bold" aria-hidden /> : <Play size={18} weight="bold" aria-hidden />}
          </button>
        </div>
      </div>
    </div>
  );
}
