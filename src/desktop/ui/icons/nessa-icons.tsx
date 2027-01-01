import { useId, type ReactNode } from "react"
import { agentCursor } from "./agent-cursor"
import { commentBubble } from "./comment-bubble"
import { textMessages } from "./text-messages"
import type { DesktopIconComponent, DesktopIconFamily } from "./icon-contract"

const microphone = (
  <path d="M10 3.5a2.25 2.25 0 0 1 2.25 2.25v3.5a2.25 2.25 0 0 1-4.5 0v-3.5A2.25 2.25 0 0 1 10 3.5zM5.5 9.25a4.5 4.5 0 0 0 9 0M10 13.75v2.75" />
)
const speaker = <path d="M3.75 8v4h2.75L10 15V5L6.5 8z" />

function drawn(art: ReactNode, stroke = 1.4): DesktopIconComponent {
  return function NessaIcon(props) {
    return paint(art, stroke, props)
  }
}

function paint(
  art: ReactNode,
  stroke: number,
  { size = 20, ...props }: Parameters<DesktopIconComponent>[0],
) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 20 20"
      width={size}
      height={size}
      fill="none"
      {...props}
    >
      <g
        fill="none"
        stroke="currentColor"
        strokeWidth={stroke}
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {art}
      </g>
    </svg>
  )
}

function Dot({ x, y, r = 1 }: { x: number; y: number; r?: number }) {
  return <circle cx={x} cy={y} r={r} fill="currentColor" stroke="none" />
}

const pullEnds = (
  <>
    <circle cx="5.5" cy="4.9" r="1.9" />
    <circle cx="5.5" cy="15.1" r="1.9" />
    <path d="M5.5 6.8v6.4" />
  </>
)
const pane = <rect x="3" y="4" width="14" height="12" rx="3" />
const sheet = (
  <path d="M11.25 3.75H7a2 2 0 0 0-2 2v8.5a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2V7.5zM11.25 3.75V6.5a1 1 0 0 0 1 1H15" />
)
const square = <rect x="3.5" y="3.5" width="13" height="13" rx="3" />
const shield = (
  <path d="M10 3.5l5.5 2v4.25c0 3.35-2.3 5.7-5.5 6.75-3.2-1.05-5.5-3.4-5.5-6.75V5.5z" />
)
const arrow = (
  <path
    d={agentCursor.outline}
    transform="translate(-4.7 -3.45) scale(0.0304)"
    strokeWidth={1.4 / 0.0304}
  />
)
const calendar = (
  <>
    <rect x="3.75" y="4.75" width="12.5" height="11.5" rx="2.5" />
    <path d="M3.75 8.5h12.5M7.25 3.25v3M12.75 3.25v3" />
  </>
)
const pin = (
  <g transform="translate(1 1)">
    <path d="M3.081 14.919l3.328-3.328" />
    <path d="M10.371 15.553c.432-.557 1.02-1.47 1.348-2.718.169-.642.23-1.224.243-1.701l3.005-3.005c.781-.781.781-2.047 0-2.828l-2.268-2.268c-.781-.781-2.047-.781-2.828 0l-3.005 3.005c-.478.013-1.059.074-1.701.243-1.248.328-2.161.916-2.718 1.348z" />
  </g>
)
function Struck({ through, children }: { through: string; children: ReactNode }) {
  const cut = useId()
  return (
    <>
      <mask id={cut} maskUnits="userSpaceOnUse">
        <rect width="20" height="20" fill="#fff" stroke="none" />
        <path d={through} stroke="#000" strokeWidth="4" />
      </mask>
      <g mask={`url(#${cut})`}>{children}</g>
      <path d={through} />
    </>
  )
}
const folder = (
  <path d="M3.5 6.25c0-.97.78-1.75 1.75-1.75h2.9l1.75 1.75h4.85c.97 0 1.75.78 1.75 1.75v5.75c0 .97-.78 1.75-1.75 1.75h-9.5c-.97 0-1.75-.78-1.75-1.75z" />
)

export const nessaIcons: DesktopIconFamily = {
  copy: drawn(
    <>
      <rect x="6" y="3" width="11.5" height="10.5" rx="2.25" />
      <path d="M2.75 7.25v7A2.25 2.25 0 0 0 5 16.5h8.25" />
    </>,
  ),
  check: drawn(<path d="M5.25 10.25l3.25 3.25 6.25-6.5" />),
  close: drawn(<path d="M6 6l8 8M14 6l-8 8" />),
  chevronDown: drawn(<path d="M6.25 8.25 10 12l3.75-3.75" />),
  chevronUp: drawn(<path d="M6.25 11.75 10 8l3.75 3.75" />),
  chevronLeft: drawn(<path d="M11.75 6.25 8 10l3.75 3.75" />),
  chevronRight: drawn(<path d="M8.25 6.25 12 10l-3.75 3.75" />),
  moreHorizontal: drawn(
    <>
      <Dot x={5} y={10} r={1.15} />
      <Dot x={10} y={10} r={1.15} />
      <Dot x={15} y={10} r={1.15} />
    </>,
  ),

  sidebar: drawn(
    <>
      {pane}
      <path d="M8 4v12" />
    </>,
  ),
  panelRight: drawn(
    <>
      {pane}
      <path d="M12 4v12" />
    </>,
  ),
  chatContext: drawn(
    <>
      <path d="M8 6.5h8.5" />
      <path d="M8 10h6M8 13.5h7" opacity={0.55} />
      <Dot x={4.5} y={6.5} r={1.05} />
      <g opacity={0.55}>
        <Dot x={4.5} y={10} r={1.05} />
        <Dot x={4.5} y={13.5} r={1.05} />
      </g>
    </>,
  ),
  device: drawn(
    <path d="M4.5 5.5a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1V13h-11zM2.75 15.5h14.5" />,
  ),
  phone: drawn(
    <>
      <rect x="6" y="2.75" width="8" height="14.5" rx="1.75" />
      <path d="M9 14.5h2" />
    </>,
  ),
  tablet: drawn(
    <>
      <rect x="3.75" y="2.75" width="12.5" height="14.5" rx="1.75" />
      <path d="M9 14.5h2" />
    </>,
  ),
  rotatePhone: drawn(
    <>
      <rect x="4" y="6.75" width="8" height="10.5" rx="1.75" />
      <path d="M10.5 3.25a5.5 5.5 0 0 1 5.75 5.75M14.25 7.5l2 2 2-2" />
    </>,
  ),
  screenshot: drawn(
    <>
      <path d="M3.25 7.5c0-.83.67-1.5 1.5-1.5h1.9l1.1-1.75h4.5L13.35 6h1.9c.83 0 1.5.67 1.5 1.5v7c0 .83-.67 1.5-1.5 1.5H4.75c-.83 0-1.5-.67-1.5-1.5z" />
      <circle cx="10" cy="10.75" r="2.5" />
    </>,
  ),
  record: drawn(
    <>
      <circle cx="10" cy="10" r="6.75" />
      <circle cx="10" cy="10" r="3" fill="currentColor" stroke="none" />
    </>,
  ),
  foldClosed: drawn(<rect x="5.75" y="3.75" width="8.5" height="12.5" rx="1.75" />),
  foldBook: drawn(
    <path d="M10 5.5v11M10 5.5 4.6 3.6c-.42-.15-.85.16-.85.6v9.9c0 .27.17.5.42.6L10 16.5l5.83-1.8c.25-.1.42-.33.42-.6V4.2c0-.44-.43-.75-.85-.6z" />,
  ),
  foldOpen: drawn(
    <>
      <rect x="2.75" y="4.25" width="14.5" height="11.5" rx="1.75" />
      <path d="M10 4.25v11.5" />
    </>,
  ),
  cloudDevice: drawn(
    <path d="M6 15.5a3.25 3.25 0 0 1-.35-6.48 4.6 4.6 0 0 1 8.85 1.02A2.75 2.75 0 0 1 14.25 15.5z" />,
  ),
  server: drawn(
    <>
      <rect x="3.5" y="3.75" width="13" height="5.5" rx="1.75" />
      <rect x="3.5" y="10.75" width="13" height="5.5" rx="1.75" />
      <path d="M6.5 6.5h.01M6.5 13.5h.01" />
    </>,
  ),
  key: drawn(
    <g transform="translate(1 1) scale(.75)" strokeWidth="1.87">
      <path d="M2.59 17.41A2 2 0 0 0 2 18.83V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.17a2 2 0 0 0 1.42-.59l.81-.81a6.5 6.5 0 1 0-4-4Z" />
      <path d="M16.5 7.5h.01" />
    </g>,
  ),
  database: drawn(
    <>
      <ellipse cx="10" cy="5" rx="6" ry="2.25" />
      <path d="M4 5v10c0 1.24 2.69 2.25 6 2.25s6-1.01 6-2.25V5M4 10c0 1.24 2.69 2.25 6 2.25s6-1.01 6-2.25" />
    </>,
  ),
  api: drawn(<path d="M3.75 7.25h10.5l-2.75-2.75M16.25 12.75H5.75l2.75 2.75" />),
  update: drawn(<path d="M10 13V4.5M6.75 7.75 10 4.5l3.25 3.25M4.5 15.5h11" />),
  downloads: drawn(<path d="M10 3.75v8.5M6.5 8.75L10 12.25l3.5-3.5M4.25 15.75h11.5" />),
  desktopPlace: drawn(
    <path d="M4.2 3.7h11.6c1.1 0 1.7.6 1.7 1.7v9.2c0 1.1-.6 1.7-1.7 1.7H4.2c-1.1 0-1.7-.6-1.7-1.7V5.4c0-1.1.6-1.7 1.7-1.7ZM5.7 13.2h8.6" />,
  ),
  documentsPlace: drawn(
    <path d="M6 2.5h5.3l4.2 4.2v9.1c0 1.1-.6 1.7-1.7 1.7H6.2c-1.1 0-1.7-.6-1.7-1.7V4.2c0-1.1.6-1.7 1.7-1.7ZM11.3 2.5v3.2c0 .7.3 1 1 1h3.2" />,
  ),
  downloadsPlace: drawn(
    <path d="M10 2.5a7.5 7.5 0 1 1 0 15 7.5 7.5 0 0 1 0-15ZM10 6.3v7M7.2 10.7l2.8 2.8 2.8-2.8" />,
  ),
  history: drawn(
    <path d="M3.75 10a6.25 6.25 0 1 0 1.83-4.42M3.75 3.5v2.25H6M10 6.75V10l2.25 1.5" />,
  ),
  privateBrowsing: drawn(
    <>
      <path d="M3.5 10.5c1.2-.8 3.6-1.25 6.5-1.25s5.3.45 6.5 1.25" />
      <path d="M5.5 9.6l1.3-4.1c.15-.45.6-.7 1.05-.6L10 5.4l2.15-.5c.45-.1.9.15 1.05.6l1.3 4.1" />
      <circle cx="6.75" cy="14" r="1.9" />
      <circle cx="13.25" cy="14" r="1.9" />
      <path d="M8.65 14h2.7" />
    </>,
  ),
  openInBrowser: drawn(
    <path d="M11.5 4h4.5v4.5M16 4l-6.5 6.5M14 11.5v3c0 .83-.67 1.5-1.5 1.5h-7c-.83 0-1.5-.67-1.5-1.5v-7c0-.83.67-1.5 1.5-1.5h3" />,
  ),
  sessionList: drawn(
    <>
      <path d="M8 6.5h8M8 10h8M8 13.5h5" />
      <Dot x={4.5} y={6.5} r={0.95} />
      <Dot x={4.5} y={10} r={0.95} />
      <Dot x={4.5} y={13.5} r={0.95} />
    </>,
  ),
  splitRight: drawn(
    <>
      {pane}
      <path d="M10 4v12" />
    </>,
  ),
  splitDown: drawn(
    <>
      {pane}
      <path d="M3 10h14" />
    </>,
  ),
  maximize: drawn(
    <path d="M11.75 4.25h4v4M15.75 4.25 11.5 8.5M8.25 15.75h-4v-4M4.25 15.75 8.5 11.5" />,
  ),
  restore: drawn(
    <path d="M8.5 4.5v4h-4M8.5 8.5 4.25 4.25M11.5 15.5v-4h4M11.5 11.5l4.25 4.25" />,
  ),
  back: drawn(<path d="M15.5 10h-11M8.75 5.75 4.5 10l4.25 4.25" />),
  forward: drawn(<path d="M4.5 10h11M11.25 5.75 15.5 10l-4.25 4.25" />),
  home: drawn(
    <>
      <path d="M3.75 9 10 3.75 16.25 9" />
      <path d="M5.5 7.75v6.75c0 .83.67 1.5 1.5 1.5h6c.83 0 1.5-.67 1.5-1.5V7.75" />
      <path d="M8.5 16v-2.75a1.5 1.5 0 0 1 3 0V16" />
    </>,
  ),
  search: drawn(
    <>
      <circle cx="8.75" cy="8.75" r="5" />
      <path d="M12.5 12.5 16 16" />
    </>,
  ),

  newSession: drawn(
    <>
      <path d="M9.25 4H6.75A2.75 2.75 0 0 0 4 6.75v6.5A2.75 2.75 0 0 0 6.75 16h6.5A2.75 2.75 0 0 0 16 13.25v-2.5" />
      <path d="M8.75 11.25l.35-2.1 5.4-5.4a1.24 1.24 0 0 1 1.75 1.75l-5.4 5.4z" />
    </>,
  ),
  add: drawn(<path d="M10 4.5v11M4.5 10h11" />),
  channel: drawn(
    <path d="M8.25 4 6.75 16M13.25 4l-1.5 12M4.5 7.75h11.25M4.25 12.25H15.5" />,
  ),
  privateChannel: drawn(
    <>
      <rect x="4.75" y="8.75" width="10.5" height="7.5" rx="2.25" />
      <path d="M7 8.75V7a3 3 0 0 1 6 0v1.75" />
    </>,
  ),
  agentUses: drawn(arrow),
  agentLooks: drawn(
    <>
      <path d="M2.75 10S5.25 5.25 10 5.25 17.25 10 17.25 10 14.75 14.75 10 14.75 2.75 10 2.75 10z" />
      <circle cx="10" cy="10" r="2.25" />
    </>,
  ),
  agentKeptOut: drawn(<Struck through="M16.25 3.75 3.75 16.25">{arrow}</Struck>),
  needsYou: drawn(
    <>
      {shield}
      <path d="M10 7.25v3.25" />
      <Dot x={10} y={12.9} r={0.95} />
    </>,
  ),
  ownWords: drawn(
    <path d="M4 4.5h12a1 1 0 0 1 1 1v7.5a1 1 0 0 1-1 1H9l-3.5 2.75V14H4a1 1 0 0 1-1-1V5.5a1 1 0 0 1 1-1z" />,
  ),
  rethink: drawn(<path d="M3.5 10a6.5 6.5 0 1 0 2-4.7M3.5 3.5v3.25h3.25" />),
  failed: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M10 6.75v3.75" />
      <Dot x={10} y={13.1} r={0.95} />
    </>,
  ),
  archive: drawn(
    <>
      <rect x="3.5" y="4" width="13" height="3.5" rx="1.25" />
      <path d="M4.75 7.5v6.75c0 .97.78 1.75 1.75 1.75h7c.97 0 1.75-.78 1.75-1.75V7.5M8.5 10.5h3" />
    </>,
  ),
  delete: drawn(
    <>
      <path d="M4 6h12M8.25 6V4.75c0-.41.34-.75.75-.75h2c.41 0 .75.34.75.75V6" />
      <path d="M5.5 6l.7 8.6c.07.8.74 1.4 1.54 1.4h4.52c.8 0 1.47-.6 1.54-1.4L14.5 6M8.5 9v4M11.5 9v4" />
    </>,
  ),

  comment: commentBubble,
  pickElement: drawn(
    <>
      <path d="M8 15.5H6.25A1.75 1.75 0 0 1 4.5 13.75M4.5 10.75v-1.5M4.5 6.25c0-.97.78-1.75 1.75-1.75M9.25 4.5h1.5M13.75 4.5c.97 0 1.75.78 1.75 1.75V8" />
      <path d="M9.6 9.1l6.3 2.35c.4.15.38.72-.03.84l-2.6.75-.75 2.6c-.12.41-.69.43-.84.03L9.1 9.6c-.13-.32.18-.63.5-.5z" />
    </>,
  ),
  quote: drawn(
    <>
      <path d="M8.5 6.5H6.25c-.69 0-1.25.56-1.25 1.25v2c0 .69.56 1.25 1.25 1.25H8.5v1c0 1.1-.9 2-2 2" />
      <path d="M15 6.5h-2.25c-.69 0-1.25.56-1.25 1.25v2c0 .69.56 1.25 1.25 1.25H15v1c0 1.1-.9 2-2 2" />
    </>,
  ),

  send: drawn(<path d="M10 15.5v-11M5.5 9 10 4.5 14.5 9" />, 1.6),
  stop: drawn(<rect x="6" y="6" width="8" height="8" rx="2" fill="currentColor" />),
  timer: drawn(
    <>
      <circle cx="10" cy="10" r="6.25" />
      <path d="M10 6.5V10h2.75" />
    </>,
  ),
  pause: drawn(<path d="M7.5 5.5v9M12.5 5.5v9" />, 1.8),
  resume: drawn(<path d="M7 5.25v9.5L14.5 10z" fill="currentColor" />),
  attach: drawn(<path d="M10 4.5v11M4.5 10h11" />),
  folder: drawn(folder),
  library: drawn(<path d="M4.75 4v12M8.75 4v12M12.25 4.5l3.5 11.25" />),
  studentWorkspace: drawn(
    <>
      <path d="M10 4.75 16.5 8 10 11.25 3.5 8z" />
      <path d="M6 9.5V13c0 1.25 1.75 2.25 4 2.25s4-1 4-2.25V9.5M16.5 8v4.25" />
    </>,
  ),
  experiments: drawn(
    <>
      <path d="M10.93 3.82l5.25 5.25" />
      <path d="M11.88 4.77 4.53 12.12a2.35 2.35 0 0 0 0 3.35 2.35 2.35 0 0 0 3.35 0L15.23 8.12M6.98 9.67h6.7" />
    </>,
  ),
  textMessages,
  folderAdd: drawn(
    <>
      {folder}
      <path d="M10 8.75v4M8 10.75h4" />
    </>,
  ),
  thinking: drawn(
    <>
      <path d="M4.5 15.500v-2.500M8.170 15.500V10M11.830 15.500V7" />
      <path d="M15.500 15.500V4" opacity="0.4" />
    </>,
  ),
  fast: drawn(<path d="M11.25 3.5 5 11.25h4.75L8.75 16.5 15 8.75h-4.75z" />),
  access: drawn(shield),
  voice: drawn(<path d="M4 8.5v3M7 6v8M10 3.75v12.5M13 6v8M16 8.5v3" />),
  microphone: drawn(microphone),
  microphoneOff: drawn(
    <>
      {microphone}
      <path d="M4 4l12 12" />
    </>,
  ),
  speaker: drawn(
    <>
      {speaker}
      <path d="M13.25 7.5a3.5 3.5 0 0 1 0 5M15.25 5.5a6.4 6.4 0 0 1 0 9" />
    </>,
  ),
  speakerOff: drawn(
    <>
      {speaker}
      <path d="M13 8l4 4M17 8l-4 4" />
    </>,
  ),
  call: drawn(
    <path d="M7.4 4.1 5.6 4a1.6 1.6 0 0 0-1.6 1.7A11.2 11.2 0 0 0 14.300 16a1.6 1.6 0 0 0 1.7-1.6l-.1-1.8a1.200 1.200 0 0 0-.9-1.100l-1.900-.5a1.200 1.200 0 0 0-1.200.4l-.6.7a8.500 8.500 0 0 1-3.400-3.400l.7-.6a1.200 1.200 0 0 0 .4-1.200L8.500 5a1.200 1.200 0 0 0-1.100-.9z" />,
  ),
  endCall: drawn(
    <path d="M3 11.500c4.200-3.700 9.800-3.700 14 0l-1.500 2.250-3-1.150v-1.900a8.200 8.200 0 0 0-5 0v1.900l-3 1.150z" />,
  ),
  enter: drawn(
    <path d="M15.5 4.5v4.75a2.25 2.25 0 0 1-2.25 2.25H4.75M8 8.25 4.75 11.5 8 14.75" />,
  ),

  customize: drawn(
    <>
      <path d="M15.75 4.25 10.1 9.9" />
      <path d="M8.9 10.4c-1.55-.3-3 .7-3.25 2.3-.15 1-.6 1.75-1.4 2.3 2.1.7 4.65.35 5.55-1.35.55-1.05.35-2.35-.9-3.25z" />
    </>,
  ),
  zoomIn: drawn(<path d="M5.5 10h9M10 5.5v9" />),
  zoomOut: drawn(<path d="M5.5 10h9" />),

  file: drawn(
    <>
      <path d="M11.25 3.75H7a2 2 0 0 0-2 2v8.5a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2V7.5z" />
      <path d="M11.25 3.75V6.5a1 1 0 0 0 1 1H15" />
      <path d="M7.75 11h4.5M7.75 13.5h3" />
    </>,
  ),
  edit: drawn(
    <>
      <path d="M4.5 15.5l.55-2.75 8.2-8.2a1.56 1.56 0 0 1 2.2 2.2l-8.2 8.2z" />
      <path d="M11.75 6.25l2 2" />
    </>,
  ),
  terminal: drawn(
    <>
      {pane}
      <path d="M6.5 8l2 2-2 2M10.5 12.25h3" />
    </>,
  ),
  details: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M10 9.25v4M10 6.75v.01" />
    </>,
  ),
  site: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M3.5 10h13M10 3.5c-3.6 3.6-3.6 9.4 0 13M10 3.5c3.6 3.6 3.6 9.4 0 13" />
    </>,
  ),

  tools: drawn(
    <>
      <rect x="4" y="4" width="5" height="5" rx="1.5" />
      <rect x="11" y="4" width="5" height="5" rx="1.5" />
      <rect x="4" y="11" width="5" height="5" rx="1.5" />
      <path d="M13.5 11v5M11 13.5h5" />
    </>,
  ),
  preferences: drawn(
    <>
      <path d="M4 7h5.5M13.5 7H16M4 13h2.5M10.5 13H16" />
      <circle cx="11.5" cy="7" r="2" />
      <circle cx="8.5" cy="13" r="2" />
    </>,
  ),
  appearance: drawn(
    <>
      <circle cx="10" cy="10" r="6.25" />
      <path d="M10 3.75a6.25 6.25 0 0 1 0 12.5z" fill="currentColor" stroke="none" />
    </>,
  ),
  workspace: drawn(
    <>
      <rect x="3.75" y="3.75" width="5.25" height="5.25" rx="1.5" />
      <rect x="11" y="3.75" width="5.25" height="5.25" rx="1.5" />
      <rect x="3.75" y="11" width="5.25" height="5.25" rx="1.5" />
      <rect x="11" y="11" width="5.25" height="5.25" rx="1.5" />
    </>,
  ),
  model: drawn(
    <path d="M10 3.5l5.75 3.25v6.5L10 16.5l-5.75-3.25v-6.5zM4.5 6.9 10 10l5.5-3.1M10 10v6.25" />,
  ),
  connections: drawn(
    <>
      <path d="M8 12l4-4" />
      <circle cx="6.25" cy="13.75" r="2.25" />
      <circle cx="13.75" cy="6.25" r="2.25" />
    </>,
  ),
  chatSettings: drawn(
    <>
      <path d="M4 4.5h12a1 1 0 0 1 1 1v7.5a1 1 0 0 1-1 1H9l-3.5 2.75V14H4a1 1 0 0 1-1-1V5.5a1 1 0 0 1 1-1z" />
      <path d="M6.5 8h7M6.5 10.75h4.5" />
    </>,
  ),
  privacy: drawn(
    <>
      {shield}
      <path d="M7.75 10.1l1.6 1.6 3-3.2" />
    </>,
  ),
  steps: drawn(
    <path d="M3.5 5.5 4.75 6.75 7 4.25M3.5 10.5l1.25 1.25L7 9.25M3.5 15.5l1.25 1.25L7 14.25M10 5.5h6.5M10 10.5h6.5M10 15.5h6.5" />,
  ),
  teams: drawn(
    <>
      <circle cx="8" cy="7" r="2.75" />
      <path d="M3.25 16.25c0-2.6 2.1-4.5 4.75-4.5s4.75 1.9 4.75 4.5" />
      <path d="M12.6 4.6a2.6 2.6 0 0 1 0 4.8M14.25 11.9c1.55.6 2.5 2.1 2.5 4.35" />
    </>,
  ),
  advanced: drawn(
    <>
      <path d="M8.5 3.75v4L4.6 14.2a1.4 1.4 0 0 0 1.2 2.05h8.4a1.4 1.4 0 0 0 1.2-2.05L11.5 7.75v-4" />
      <path d="M7.5 3.75h5M6.25 11.5h7.5" />
    </>,
  ),
  about: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M10 9.25v4.25" />
      <Dot x={10} y={6.9} r={0.95} />
    </>,
  ),

  repositories: drawn(
    <>
      <path d="M5.25 15.25V5a1.5 1.5 0 0 1 1.5-1.5h8v10H6.75a1.5 1.5 0 0 0-1.5 1.5 1.5 1.5 0 0 0 1.5 1.5h8" />
      <path d="M8.25 6.5h3.5" />
    </>,
  ),
  disconnect: drawn(
    <>
      <circle cx="6.25" cy="13.75" r="2.25" />
      <circle cx="13.75" cy="6.25" r="2.25" />
      <path d="M7.9 12.1l.85-.85M11.25 8.75l.85-.85M9 4.5V3.5M16.5 11h-1M4.25 9.25l-.75-.75M11 16.5v-1" />
    </>,
  ),

  openWindow: drawn(
    <>
      <rect x="3.125" y="4.375" width="13.75" height="11.25" rx="2.5" />
      <path d="M3.125 7.5h13.75" />
    </>,
  ),
  installApp: drawn(
    <>
      <rect x="3.75" y="3.125" width="12.5" height="10" rx="1.875" />
      <path d="M1.875 16.875h16.25" />
    </>,
  ),
  refresh: drawn(
    <path d="M16.25 10a6.25 6.25 0 1 1-1.875-4.5M16.25 3.125v3.125h-3.125" />,
  ),

  open: drawn(
    <path d="M11 4h5v5M16 4l-6.5 6.5M14 11.5v2.75c0 .97-.78 1.75-1.75 1.75h-6.5C4.78 16 4 15.22 4 14.25v-6.5C4 6.78 4.78 6 5.75 6H8.5" />,
  ),
  newTab: drawn(
    <path d="M4.25 7.5v-.75A2.5 2.5 0 0 1 6.75 4.25h.75M12.5 4.25h.75a2.5 2.5 0 0 1 2.5 2.5v.75M15.75 12.5v.75a2.5 2.5 0 0 1-2.5 2.5h-.75M7.5 15.75h-.75a2.5 2.5 0 0 1-2.5-2.5v-.75M4.25 10v0M10 4.25v0M15.75 10v0M10 15.75v0" />,
  ),
  openBeside: drawn(
    <>
      {pane}
      <path d="M10 4v12M13.5 8.25v3.5M11.75 10h3.5" />
    </>,
  ),
  closePane: drawn(
    <>
      {pane}
      <path d="M8.25 8.25l3.5 3.5M11.75 8.25l-3.5 3.5" />
    </>,
  ),
  park: drawn(
    <>
      {pane}
      <path d="M10.75 7.5h2.5M13.25 7.5a.75.75 0 0 1 0 1.5h-2.5a.75.75 0 0 1 0-1.5" />
    </>,
  ),
  moveLeft: drawn(<path d="M4.5 4.5v11M15.5 10H8M11.25 6.75 8 10l3.25 3.25" />),
  moveRight: drawn(<path d="M15.5 4.5v11M4.5 10H12M8.75 6.75 12 10l-3.25 3.25" />),
  moveUp: drawn(<path d="M4.5 4.5h11M10 15.5V8M6.75 11.25 10 8l3.25 3.25" />),
  moveDown: drawn(<path d="M4.5 15.5h11M10 4.5V12M6.75 8.75 10 12l3.25-3.25" />),
  evenOut: drawn(
    <>
      {pane}
      <path d="M10 4v12M5.75 10h1.5M12.75 10h1.5" />
    </>,
  ),
  transcriptDetailed: drawn(<path d="M4 5h12M7 8.5h9M7 12h9M4 15.5h8" />),
  transcriptCompact: drawn(<path d="M4 6h12M4 10h12M4 14h8" />),
  picture: drawn(
    <>
      {pane}
      <circle cx="7.5" cy="8" r="1.25" />
      <path d="M17 13l-3.5-3.5L6 16" />
    </>,
  ),
  night: drawn(<path d="M15.5 12.25A6 6 0 1 1 7.75 4.5a4.75 4.75 0 0 0 7.75 7.75z" />),
  daylight: drawn(
    <>
      <circle cx="10" cy="10" r="3" />
      <path d="M10 3.25v1.500M10 15.250v1.500M3.250 10h1.500M15.250 10h1.500M5.225 5.225l1.060 1.060M13.715 13.715l1.060 1.060M5.225 14.775l1.060-1.060M13.715 6.285l1.060-1.060" />
    </>,
  ),
  position: drawn(
    <path d="M10 3.75v12.5M3.75 10h12.5M8.25 5.5 10 3.75l1.75 1.75M8.25 14.5 10 16.25l1.75-1.75M5.5 8.25 3.75 10l1.75 1.75M14.5 8.25 16.25 10l-1.75 1.75" />,
  ),
  rename: drawn(
    <path d="M11.5 6.5h-6a2 2 0 0 0-2 2v3a2 2 0 0 0 2 2h6M14.5 5v10M13 5h3M13 15h3" />,
  ),
  pin: drawn(pin),
  unpin: drawn(<Struck through="M3.5 3.5l13 13">{pin}</Struck>),
  bookmark: drawn(
    <path d="M6.25 3.5h7.5a1 1 0 0 1 1 1v12L10 13.25 5.25 16.5v-12a1 1 0 0 1 1-1z" />,
  ),
  fork: drawn(
    <>
      <circle cx="6" cy="5" r="1.75" />
      <circle cx="14" cy="5" r="1.75" />
      <circle cx="10" cy="15" r="1.75" />
      <path d="M6 6.75v.75A2.5 2.5 0 0 0 8.5 10h3A2.5 2.5 0 0 0 14 7.5v-.75M10 10v3.25" />
    </>,
  ),
  sideChat: drawn(
    <>
      {pane}
      <path d="M11.5 4v12M14 7.5h.5M14 10h.5" />
    </>,
  ),
  share: drawn(
    <path d="M10 12V3.75M7 6.75l3-3 3 3M5.5 10v4.5c0 .83.67 1.5 1.5 1.5h6c.83 0 1.5-.67 1.5-1.5V10" />,
  ),
  handOff: drawn(
    <path d="M12.25 4.5 16.5 8.75 12.25 13M16.5 8.75H8a4.5 4.5 0 0 0-4.5 4.5v2.25" />,
  ),
  handBack: drawn(
    <path d="M7.75 4.5 3.5 8.75 7.75 13M3.5 8.75H12a4.5 4.5 0 0 1 4.5 4.5v2.25" />,
  ),
  ongoing: drawn(
    <>
      <circle cx="10" cy="10" r="6.25" />
      <path d="M10 10V3.75A6.25 6.25 0 0 1 16.25 10z" fill="currentColor" stroke="none" />
    </>,
  ),
  anyTime: drawn(
    <>
      <circle cx="10" cy="10" r="6.25" />
      <path d="M10 6.75V10l2.25 1.5" />
    </>,
  ),
  today: drawn(
    <>
      {calendar}
      <Dot x={10} y={12.25} r={1.1} />
    </>,
  ),
  lastWeek: drawn(
    <>
      {calendar}
      <path d="M7 12.25h6" />
    </>,
  ),
  lastMonth: drawn(
    <>
      {calendar}
      <path d="M7 11.25h6M7 13.75h4" />
    </>,
  ),
  tag: drawn(
    <>
      <path d="M3.75 10.25v-5.5c0-.55.45-1 1-1h5.5l6 6-6.5 6.5z" />
      <Dot x={7.25} y={7.25} r={1} />
    </>,
  ),
  decision: drawn(
    <>
      <circle cx="10" cy="10" r="7" />
      <path d="m7 10.1 2.1 2.1 4-4.2" />
    </>,
  ),
  scorecard: drawn(
    <>
      <path d="M4.4 14.25a6.5 6.5 0 1 1 11.2 0M10.6 10.9l2.65-3.4" />
      <Dot x={10} y={11.75} r={1.25} />
    </>,
  ),
  steer: drawn(<path d="M4 15.5v-3a4 4 0 0 1 4-4h8M12.5 5 16 8.5 12.5 12" />),
  toolCalls: drawn(
    <path d="M10 3.5 16.5 7 10 10.5 3.5 7zM3.5 10.25 10 13.75l6.5-3.5M3.5 13.25l6.5 3.5 6.5-3.5" />,
  ),
  cost: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M12 7.9c-.35-.65-1.05-1-2-1-1.2 0-2 .55-2 1.45 0 2.1 4.1 1.15 4.1 3.25 0 .95-.9 1.5-2.1 1.5-1 0-1.8-.4-2.2-1.1M10 5.6v8.8" />
    </>,
  ),
  notUsed: drawn(<circle cx="10" cy="10" r="6.5" strokeDasharray="1.6 2.48" />),
  branch: drawn(
    <>
      <circle cx="5.6" cy="4.4" r="1.9" />
      <circle cx="5.6" cy="15.6" r="1.9" />
      <circle cx="14.4" cy="6.9" r="1.9" />
      <path d="M5.6 6.3v7.4M14.4 8.8c0 3.1-2.5 3.7-8.8 4.4" />
    </>,
  ),
  pullRequest: drawn(
    <>
      {pullEnds}
      <circle cx="14.5" cy="15.1" r="1.9" />
      <path d="M14.5 13.2V7.5A2.5 2.5 0 0 0 12 5h-2M11.75 3l-2 2 2 2" />
    </>,
  ),
  pullRequestDraft: drawn(
    <>
      {pullEnds}
      <circle cx="14.5" cy="15.1" r="1.9" />
      <path d="M14.5 11v.05M14.5 8v.05M14.5 5v.05" />
    </>,
  ),
  pullRequestMerged: drawn(
    <>
      {pullEnds}
      <circle cx="14.5" cy="10.6" r="1.9" />
      <path d="M5.5 6.8c.4 2.55 3 3.8 7.1 3.8" />
    </>,
  ),
  passed: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M7.25 10.2l1.95 1.95 3.7-4.1" />
    </>,
  ),
  sort: drawn(<path d="M6.5 4v12M3.5 13l3 3 3-3M13.5 16V4M10.5 7l3-3 3 3" />),
  dashboardKind: drawn(
    <>
      {square}
      <path d="M7 13.25v-2.5M10 13.25v-6M13 13.25v-4" />
    </>,
  ),
  investigationKind: drawn(
    <>
      <circle cx="9" cy="9" r="5" />
      <path d="M12.75 12.75l3.5 3.5M7 9.1l1.4 1.4 2.6-2.9" />
    </>,
  ),
  textKind: drawn(<path d="M4.5 5.5h11M4.5 8.5h11M4.5 11.5h11M4.5 14.5h6.5" />),
  wordKind: drawn(
    <>
      {sheet}
      <path d="M7.25 10.25l.9 3.5L10 11l1.85 2.75.9-3.5" />
    </>,
  ),
  spreadsheetKind: drawn(
    <>
      {square}
      <path d="M3.5 8h13M3.5 12h13M8.25 8v8.5" />
    </>,
  ),
  slidesKind: drawn(
    <path d="M3.5 4.5h13M4.75 4.5V11a1.5 1.5 0 0 0 1.5 1.5h7.5a1.5 1.5 0 0 0 1.5-1.5V4.5M10 12.5v3.75M7.75 16.25h4.5" />,
  ),
  pdfKind: drawn(
    <>
      {sheet}
      <path d="M7.75 13.75c1.25-1.75 2-3.5 2.25-5.25.25 1.75 1 3.5 2.25 5.25" />
    </>,
  ),
  videoKind: drawn(
    <>
      {pane}
      <path d="M8.75 7.75v4.5L12.5 10z" />
    </>,
  ),
  audioKind: drawn(
    <>
      <path d="M8 14.25V5.5l7-1.5v8.75" />
      <circle cx="6.25" cy="14.25" r="1.75" />
      <circle cx="13.25" cy="12.75" r="1.75" />
    </>,
  ),
  codeKind: drawn(
    <path d="M7 6.5 3.75 10 7 13.5M13 6.5l3.25 3.5L13 13.5M11.25 5.25l-2.5 9.5" />,
  ),
  dataKind: drawn(
    <>
      <ellipse cx="10" cy="5.75" rx="5.5" ry="2.25" />
      <path d="M4.5 5.75v8.5c0 1.25 2.45 2.25 5.5 2.25s5.5-1 5.5-2.25v-8.5M4.5 10c0 1.25 2.45 2.25 5.5 2.25s5.5-1 5.5-2.25" />
    </>,
  ),
  archiveKind: drawn(
    <>
      {sheet}
      <path d="M7.75 6.25h1M8.75 7.75h1M7.75 9.25h1M7.75 11h2v2.25h-2z" />
    </>,
  ),
  otherKind: drawn(sheet),
}
