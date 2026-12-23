import { useId } from "react"
import { back, front } from "./icon-lab"

export type FolderStyle = "pages" | "tab" | "glass" | "cover" | "outline"

const shortFront =
  "M4 50.500C4 44.700 6.700 42 12.500 42h95c5.800 0 8.500 2.700 8.500 8.500v25c0 6.300-2.900 9.500-9.500 9.500h-93C6.900 85 4 81.800 4 75.500Z"

export function StyledFolder({
  style,
  hue,
  src,
}: {
  style: FolderStyle
  hue: number
  src: string | null
}) {
  const id = useId()
  const tone = (l: number, c: number, turn = 0) => `oklch(${l} ${c} ${hue + turn})`
  const grey = (l: number) => `oklch(${l} 0.004 260)`
  const url = (name: string) => `url(#${id}${name})`
  const fade = (name: string, from: string, to: string) => (
    <linearGradient id={id + name} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor={from} />
      <stop offset="1" stopColor={to} />
    </linearGradient>
  )
  const edge = (
    <linearGradient id={`${id}edge`} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor="#fff" stopOpacity=".3" />
      <stop offset=".4" stopColor="#fff" stopOpacity="0" />
    </linearGradient>
  )
  const frontPath = style === "pages" ? shortFront : front
  const rim = (
    <path
      d={frontPath}
      fill="none"
      stroke={url("edge")}
      strokeWidth="1.6"
      clipPath={url("clip")}
    />
  )
  const page = (
    x: number,
    y: number,
    turn: number,
    kind: "text" | "chart" | "picture",
  ) => (
    <g transform={`translate(${x} ${y}) rotate(${turn})`}>
      <rect
        x="-16"
        y="0"
        width="32"
        height="44"
        rx="3.500"
        fill={kind === "picture" ? tone(0.93, 0.03) : "#ececef"}
        stroke="rgb(0 0 0 / 14%)"
        strokeWidth=".6"
      />
      {kind === "text" ? (
        <path
          d="M-10 8h13M-10 14h20M-10 19h20M-10 24h20"
          stroke="#a9a9b1"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : kind === "chart" ? (
        <path
          d="M-8 25v-8M0 25V10M8 25V14"
          stroke={tone(0.68, 0.14)}
          strokeWidth="4"
          strokeLinecap="round"
        />
      ) : (
        <rect x="-11.500" y="5" width="23" height="20" rx="2" fill={tone(0.72, 0.13)} />
      )}
    </g>
  )
  return (
    <svg viewBox="0 0 120 90" aria-hidden="true">
      <defs>
        {edge}
        <clipPath id={`${id}clip`}>
          <path d={frontPath} />
        </clipPath>
        <clipPath id={`${id}top`}>
          <rect width="120" height="33" />
        </clipPath>
        {fade("back", grey(0.32), grey(0.25))}
        {fade("front", grey(0.45), grey(0.35))}
        {fade("colour", tone(0.78, 0.13), tone(0.62, 0.13))}
        {fade("glass", "rgb(255 255 255 / 16%)", "rgb(255 255 255 / 5%)")}
        {fade("cover", tone(0.78, 0.13), tone(0.6, 0.14))}
        <filter id={`${id}blur`} x="-30%" y="-30%" width="160%" height="160%">
          <feGaussianBlur stdDeviation="6" />
        </filter>
        <filter id={`${id}far`} x="-50%" y="-50%" width="200%" height="200%">
          <feGaussianBlur stdDeviation="13" />
        </filter>
      </defs>
      {style === "pages" ? (
        <>
          <path d={back} fill={url("back")} />
          {page(33, 17, -7, "text")}
          {page(88, 17, 7, "chart")}
          {page(60, 11, 0, "picture")}
          <path d={frontPath} fill={url("front")} />
          {rim}
        </>
      ) : null}
      {style === "tab" ? (
        <>
          <path d={back} fill={url("colour")} clipPath={url("top")} />
          <path d={front} transform="translate(0 -6.500)" fill="rgb(0 0 0 / 22%)" />
          <path
            d="M4 32.500C4 26.700 6.700 24 12.500 24h95c5.800 0 8.500 2.700 8.500 8.500v43c0 6.300-2.900 9.500-9.500 9.500h-93C6.900 85 4 81.800 4 75.500Z"
            fill={url("front")}
          />
        </>
      ) : null}
      {style === "glass" ? (
        <>
          <path d={back} fill={grey(0.24)} />
          <rect x="14" y="17" width="92" height="60" rx="5" fill={url("colour")} />
          <path d={front} fill={grey(0.27)} />
          <g clipPath={url("clip")}>
            <rect
              x="14"
              y="12"
              width="92"
              height="58"
              rx="8"
              fill={tone(0.66, 0.12)}
              opacity=".72"
              filter={url("blur")}
            />
          </g>
          <path d={front} fill={url("glass")} />
          {rim}
        </>
      ) : null}
      {style === "cover" ? (
        <>
          <path d={back} fill={tone(0.4, 0.07)} />
          <rect x="12" y="23" width="96" height="40" rx="4" fill="#dcdce1" />
          <path d={front} fill={url("cover")} />
          <g clipPath={url("clip")}>
            {src ? (
              <image
                href={src}
                x="-6"
                y="-8"
                width="132"
                height="132"
                preserveAspectRatio="xMidYMid slice"
                filter={url("blur")}
              />
            ) : (
              <g filter={url("far")}>
                <circle cx="22" cy="34" r="26" fill={tone(0.88, 0.09, 18)} />
                <circle cx="104" cy="82" r="30" fill={tone(0.52, 0.14, -18)} />
              </g>
            )}
          </g>
          {rim}
        </>
      ) : null}
      {style === "outline" ? (
        <g fill="none" strokeWidth="2.200" strokeLinejoin="round" strokeLinecap="round">
          <path d={back} stroke={grey(0.55)} fill={grey(0.19)} />
          <path d="M17 26h86" stroke={tone(0.74, 0.13)} strokeWidth="3" />
          <path d={front} stroke={grey(0.72)} fill={grey(0.24)} />
        </g>
      ) : null}
    </svg>
  )
}
