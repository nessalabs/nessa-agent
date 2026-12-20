import { useId } from "react"

const width = 440
const height = 206
const centreX = 228
const centreY = 142
const tile = 19

type Point = readonly [number, number]
type Tone = "ground" | "block" | "org" | "you"

interface Face {
  readonly points: readonly Point[]
  readonly className: string
  readonly opacity?: number
}

interface Edge {
  readonly from: Point
  readonly to: Point
  readonly className: string
}

function at(gx: number, gy: number, z = 0): Point {
  return [centreX + (gx - gy) * tile, centreY + (gx + gy) * tile * 0.5 - z]
}

function box(
  gx: number,
  gy: number,
  w: number,
  d: number,
  h: number,
  tone: Tone,
  z0 = 0,
): { faces: Face[]; edges: Edge[] } {
  const a = at(gx, gy, h)
  const b = at(gx + w, gy, h)
  const c = at(gx + w, gy + d, h)
  const e = at(gx, gy + d, h)
  const b0 = at(gx + w, gy, z0)
  const c0 = at(gx + w, gy + d, z0)
  const e0 = at(gx, gy + d, z0)
  return {
    faces: [
      { points: [e, c, c0, e0], className: `join-art-${tone}-left` },
      { points: [c, b, b0, c0], className: `join-art-${tone}-right` },
      { points: [a, b, c, e], className: `join-art-${tone}-top` },
    ],
    edges: [
      { from: a, to: b, className: "join-art-rim" },
      { from: a, to: e, className: "join-art-rim" },
    ],
  }
}

interface Block {
  readonly gx: number
  readonly gy: number
  readonly w: number
  readonly d: number
  readonly h: number
  readonly tone: "block" | "org"
}

const unsorted: readonly Block[] = [
  { gx: -2.0, gy: -2.0, w: 1.0, d: 1.0, h: 40, tone: "block" },
  { gx: 0.4, gy: -2.1, w: 1.0, d: 0.9, h: 26, tone: "block" },
  { gx: 1.2, gy: -0.7, w: 0.9, d: 1.1, h: 32, tone: "block" },
  { gx: -2.1, gy: 0.5, w: 0.9, d: 1.0, h: 18, tone: "block" },
  { gx: -0.8, gy: -0.6, w: 1.5, d: 1.4, h: 24, tone: "org" },
]

const depth = (block: Block) => block.gx + block.gy + (block.w + block.d) / 2

const blocks = [...unsorted].sort((p, q) => depth(p) - depth(q))

const youX = -0.5
const youY = 3.1
const platform = 6

function drawing() {
  const faces: Face[] = []
  const edges: Edge[] = []
  const add = (part: { faces: Face[]; edges: Edge[] }) => {
    faces.push(...part.faces)
    edges.push(...part.edges)
  }
  add(box(-2.4, -2.4, 4.8, 4.8, platform, "ground"))
  for (let k = 1; k < 6; k += 1) {
    const t = -2.4 + k * 0.8
    edges.push({
      from: at(t, -2.4, platform),
      to: at(t, 2.4, platform),
      className: "join-art-grid",
    })
    edges.push({
      from: at(-2.4, t, platform),
      to: at(2.4, t, platform),
      className: "join-art-grid",
    })
  }
  const before = { faces: faces.length, edges: edges.length }
  add(box(youX, youY, 0.9, 0.9, 26, "you", 16))
  const you = { faces: faces.splice(before.faces), edges: edges.splice(before.edges) }

  const towers: Face[] = []
  const towerEdges: Edge[] = []
  let beacon: Point = [0, 0]
  for (const block of blocks) {
    const part = box(
      block.gx,
      block.gy,
      block.w,
      block.d,
      platform + block.h,
      block.tone,
      platform,
    )
    towers.push(...part.faces)
    towerEdges.push(...part.edges)
    if (block.tone === "block") {
      for (let row = 0; row < 4; row += 1) {
        const z = platform + block.h - 8 - row * 8
        if (z < 12) break
        for (let i = 0; i < Math.floor(block.w * 2); i += 1) {
          const x0 = block.gx + 0.18 + i * 0.45
          const y = block.gy + block.d
          towers.push({
            points: [
              at(x0, y, z),
              at(x0 + 0.2, y, z),
              at(x0 + 0.2, y, z - 3.5),
              at(x0, y, z - 3.5),
            ],
            className: "join-art-window",
            opacity: (i * 3 + row) % 4 === 0 ? 0.32 : 0.07,
          })
        }
      }
    } else {
      const top = platform + block.h
      const crown = box(-0.5, -0.3, 0.9, 0.8, top + 12, "org", top)
      towers.push(...crown.faces)
      towerEdges.push(...crown.edges)
      towers.push({
        points: [
          at(-0.25, 0.8, platform + 13),
          at(0.15, 0.8, platform + 13),
          at(0.15, 0.8, platform),
          at(-0.25, 0.8, platform),
        ],
        className: "join-art-door",
      })
      const [bx, by] = at(-0.05, 0.1, top + 12)
      beacon = [bx, by - 6]
    }
  }
  const path = [at(-0.05, youY, 16), at(-0.05, 2.4, platform), at(-0.05, 0.85, platform)]
  return {
    faces,
    edges,
    you,
    towers,
    towerEdges,
    beacon,
    path,
    shadow: at(youX + 0.45, youY + 0.45),
    glow: at(0.2, 0.2),
  }
}

const art = drawing()

function points(list: readonly Point[]): string {
  return list.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ")
}

function Faces({ faces }: { faces: readonly Face[] }) {
  return faces.map((face, index) => (
    <polygon
      key={index}
      points={points(face.points)}
      className={face.className}
      opacity={face.opacity}
    />
  ))
}

function Edges({ edges }: { edges: readonly Edge[] }) {
  return edges.map((edge, index) => (
    <line
      key={index}
      x1={edge.from[0]}
      y1={edge.from[1]}
      x2={edge.to[0]}
      y2={edge.to[1]}
      className={edge.className}
    />
  ))
}

export function JoinArt() {
  const glow = `join-art-glow-${useId().replace(/[^a-zA-Z0-9_-]/g, "")}`
  return (
    <svg
      className="join-art"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="xMidYMid meet"
      aria-hidden="true"
    >
      <defs>
        <radialGradient id={glow}>
          <stop offset="0" className="join-art-glow-core" />
          <stop offset="1" className="join-art-glow-edge" />
        </radialGradient>
      </defs>
      <ellipse
        className="join-art-halo"
        cx={art.glow[0]}
        cy={art.glow[1]}
        rx={150}
        ry={62}
        fill={`url(#${glow})`}
      />
      <Faces faces={art.faces} />
      <Edges edges={art.edges} />
      <ellipse
        className="join-art-shadow"
        cx={art.shadow[0]}
        cy={art.shadow[1]}
        rx={16}
        ry={6}
      />
      <Faces faces={art.you.faces} />
      <Edges edges={art.you.edges} />
      <polyline className="join-art-path" points={points(art.path)} />
      <Faces faces={art.towers} />
      <Edges edges={art.towerEdges} />
      <circle
        className="join-art-beacon-glow"
        cx={art.beacon[0]}
        cy={art.beacon[1]}
        r={9}
      />
      <circle className="join-art-beacon" cx={art.beacon[0]} cy={art.beacon[1]} r={2.6} />
    </svg>
  )
}
