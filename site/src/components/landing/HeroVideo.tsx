import { useEffect, useRef, useState } from "react";
import { SpeakerHigh, SpeakerSlash } from "@phosphor-icons/react";

// The 22-second launch video: muted and looping on load (a still with a play button when the visitor prefers reduced motion), with a button for sound.
export default function HeroVideo({ base }: { base: string }) {
  const ref = useRef<HTMLVideoElement>(null);
  const [muted, setMuted] = useState(true);
  const [still, setStill] = useState(false);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setStill(true);
      ref.current?.pause();
    }
  }, []);

  function toggleSound() {
    const v = ref.current;
    if (!v) return;
    if (muted) {
      v.muted = false;
      v.currentTime = 0;
      void v.play();
      setStill(false);
    } else {
      v.muted = true;
    }
    setMuted(!muted);
  }

  return (
    <figure className="shot hero-shot hero-video">
      <video
        ref={ref}
        autoPlay
        loop
        muted
        playsInline
        preload="metadata"
        poster={`${base}/media/launch-poster.jpg`}
        width={1280}
        height={720}
        aria-label="Tracewise in 22 seconds: who changed that line, why, the desktop app, Zed, and undo"
      >
        <source src={`${base}/media/launch.webm`} type="video/webm" />
        <source src={`${base}/media/launch.mp4`} type="video/mp4" />
      </video>
      <button type="button" className="hv-sound" onClick={toggleSound} aria-pressed={!muted}>
        {muted ? <SpeakerSlash size={20} weight="duotone" aria-hidden /> : <SpeakerHigh size={20} weight="duotone" aria-hidden />}
        {muted ? (still ? "Play with sound" : "Sound on") : "Sound off"}
      </button>
    </figure>
  );
}
