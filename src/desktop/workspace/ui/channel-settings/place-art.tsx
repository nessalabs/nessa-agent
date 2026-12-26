export type PlaceMarkKind = "on" | "off" | "working" | "again"

export function DeviceArt() {
  return (
    <svg aria-hidden="true" viewBox="30 4 180 108" fill="none">
      <rect className="art-screen" x="52" y="10" width="136" height="86" rx="8" />
      <path className="art-pane" d="M53 18a7 7 0 0 1 7-7h27v84H60a7 7 0 0 1-7-7z" />
      <path
        className="art-line"
        strokeWidth="4"
        d="M63 26h14M63 35h10M63 44h13M99.5 26.5h47M99.5 37.5h67M99.5 48.5h35"
      />
      <rect className="art-pane" x="97" y="72" width="80" height="14" rx="5" />
      <circle className="art-ink" cx="169" cy="79" r="3.5" />
      <path className="art-base" d="M36 99h168l-4 6a5 5 0 0 1-4 2H44a5 5 0 0 1-4-2z" />
    </svg>
  )
}

export function CloudArt({ lit, step }: { lit: boolean; step: string | null }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="50 6 150 96"
      fill="none"
      data-lit={lit ? "" : undefined}
      data-step={step ?? undefined}
    >
      <path
        className="art-cloud"
        d="M84 98a27 27 0 0 1-3-53.8A42 42 0 0 1 161 38a30 30 0 0 1 3 60z"
      />
      {[42, 69].map((y) => (
        <g key={y} className="art-machine">
          <rect className="art-screen" x="80" y={y} width="80" height="22" rx="7" />
          <circle className="art-lamp" cx="93" cy={y + 11} r="5" />
          <path className="art-line" strokeWidth="6" d={`M110 ${y + 11}h36`} />
          <path className="art-fill" strokeWidth="6" d={`M110 ${y + 11}h36`} />
        </g>
      ))}
    </svg>
  )
}

export function PlaceMark({ kind }: { kind: PlaceMarkKind }) {
  return (
    <svg
      className="project-place-mark"
      data-mark={kind}
      viewBox="0 0 18 18"
      fill="none"
      aria-hidden="true"
    >
      <g className="mark-wait">
        <circle className="mark-track" cx="9" cy="9" r="7.5" />
        <circle className="mark-arc" cx="9" cy="9" r="7.5" />
      </g>
      <g className="mark-tick">
        <circle cx="9" cy="9" r="9" />
        <path d="M5.2 9.3 7.9 12l5-5.6" />
      </g>
      <path className="mark-again" d="M15 9a6 6 0 1 1-1.8-4.3L15 6.4M15 3v3.4h-3.4" />
    </svg>
  )
}
