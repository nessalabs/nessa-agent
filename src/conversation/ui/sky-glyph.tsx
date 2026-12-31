import type { Sky } from "../model/weather"

const CLOUD = "M9.5 27a7.5 7.5 0 0 1-.6-15A10.5 10.5 0 0 1 29 10.6 8.3 8.3 0 0 1 29 27z"

const falls: Readonly<Partial<Record<Sky, string>>> = {
  drizzle: "M20 28.5l-1.2 3.6",
  rain: "M13 28.5l-1.6 5M20 28.5l-1.6 5M27 28.5l-1.6 5",
  heavy_rain: "M11 28.5l-2 6M17 28.5l-2 6M23 28.5l-2 6M29 28.5l-2 6",
  snow: "M12 31v.01M20 33v.01M28 31v.01",
}

export function SkyGlyph({ sky, isNight }: { sky: Sky; isNight: boolean }) {
  const falling = falls[sky]
  return (
    <svg aria-hidden="true" viewBox="0 0 40 36" className="sky-glyph" data-sky={sky}>
      {sky === "clear" ? (
        isNight ? (
          <path d="M29 23.5A12.5 12.5 0 0 1 16.500 6a12.500 12.500 0 1 0 12.500 17.500z" />
        ) : (
          <circle cx="20" cy="18" r="10" className="sky-glyph-sun" />
        )
      ) : (
        <path d={CLOUD} transform={falling ? "translate(0,-3)" : undefined} />
      )}
      {falling ? <path d={falling} className="sky-glyph-falls" /> : null}
    </svg>
  )
}
