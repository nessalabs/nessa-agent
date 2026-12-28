import type { ReactNode } from "react"
import { MarkTile } from "../../ui/mark-tile"
import type { AwsGlyph, AwsHue } from "../model/aws-stack"

const glyphs: Readonly<Record<AwsGlyph, ReactNode>> = {
  server: (
    <>
      <rect x="6" y="6" width="12" height="12" rx="1.5" />
      <path d="M9.500 6V3.500M14.500 6V3.500M9.500 20.500V18M14.500 20.500V18M6 9.500H3.500M6 14.500H3.500M20.500 9.500H18M20.500 14.500H18" />
    </>
  ),
  template: (
    <>
      <rect x="4" y="7" width="12" height="13" rx="1.500" />
      <path d="M8 7V4h12v13h-4" />
    </>
  ),
  address: (
    <>
      <circle cx="12" cy="9.500" r="2.500" />
      <path d="M12 20.500c4-4.500 6.500-7.600 6.500-11a6.500 6.500 0 0 0-13 0c0 3.400 2.500 6.500 6.500 11z" />
    </>
  ),
  network: (
    <>
      <rect x="9" y="3.500" width="6" height="5" rx="1" />
      <rect x="3.500" y="15.500" width="6" height="5" rx="1" />
      <rect x="14.500" y="15.500" width="6" height="5" rx="1" />
      <path d="M12 8.500V12M6.500 15.500V12h11v3.500" />
    </>
  ),
  route: (
    <>
      <path d="M4 7h11l-3-3M20 17H9l3 3" />
    </>
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M4 12h16M12 4c2.500 2.300 3.600 5 3.600 8s-1.100 5.700-3.600 8c-2.500-2.300-3.600-5-3.600-8S9.500 6.300 12 4z" />
    </>
  ),
  shield: (
    <>
      <path d="M12 3.500 19 6v5.500c0 4.300-2.800 7.300-7 9-4.200-1.700-7-4.700-7-9V6z" />
    </>
  ),
  bucket: (
    <>
      <ellipse cx="12" cy="6" rx="7" ry="2.500" />
      <path d="m5 6 2 12.500c.3 1 2.300 1.800 5 1.800s4.700-.8 5-1.800L19 6" />
    </>
  ),
  database: (
    <>
      <ellipse cx="12" cy="6" rx="7" ry="2.600" />
      <path d="M5 6v12c0 1.400 3.100 2.600 7 2.600s7-1.200 7-2.600V6M5 12c0 1.400 3.100 2.600 7 2.600s7-1.200 7-2.600" />
    </>
  ),
  key: (
    <>
      <circle cx="8.500" cy="15.500" r="4" />
      <path d="m11.500 12.500 8-8M16 8l3 3" />
    </>
  ),
  lock: (
    <>
      <rect x="5.500" y="11" width="13" height="9.500" rx="1.500" />
      <path d="M8.500 11V7.500a3.500 3.500 0 0 1 7 0V11" />
    </>
  ),
  person: (
    <>
      <circle cx="12" cy="8" r="3.500" />
      <path d="M5 20c.6-3.700 3.300-6 7-6s6.400 2.300 7 6" />
    </>
  ),
  role: (
    <>
      <rect x="4" y="5" width="16" height="14" rx="2" />
      <circle cx="9" cy="11" r="2" />
      <path d="M6.500 16c.4-1.400 1.300-2 2.500-2s2.100.6 2.500 2M14 10h3.500M14 14h3.500" />
    </>
  ),
  log: (
    <>
      <path d="M6 3.500h8.500L19 8v12.500H6zM9 11h7M9 14.500h7" />
    </>
  ),
  bell: (
    <>
      <path d="M12 4v16M15.500 7.200C14.800 6.300 13.600 6 12 6c-2 0-3.500 1-3.500 2.800 0 4 7.300 2 7.300 6.200 0 1.900-1.700 3-3.800 3-1.800 0-3.200-.6-4-1.800" />
    </>
  ),
  box: (
    <>
      <path d="M12 3.500 19.500 7.700v8.600L12 20.500l-7.500-4.200V7.700zM4.500 7.700 12 12l7.500-4.300M12 12v8.500" />
    </>
  ),
}

export const awsHue = (hue: AwsHue): string => `var(--aws-${hue})`

export function AwsResourceTile({
  glyph,
  hue,
  size,
}: {
  glyph: AwsGlyph
  hue: AwsHue
  size?: "sm" | "md"
}) {
  return (
    <MarkTile tint={awsHue(hue)} size={size}>
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {glyphs[glyph]}
      </svg>
    </MarkTile>
  )
}
