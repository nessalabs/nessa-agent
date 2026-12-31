import type { Spot } from "../../model/phone-inputs"
import type { Thing } from "../../model/things"

const rows = ["Tides", "Reminders", "Units", "Appearance", "Notifications", "About"]
const shapes = {
  phone: { width: 603, height: 1_311 },
  button: { width: 603, height: 1_072 },
  tablet: { width: 834, height: 1_210 },
  outside: { width: 699, height: 1_017 },
  inside: { width: 1_003, height: 1_426 },
}
const firstRow = 330
const rowHeight = 92

export interface SampleScreen {
  readonly shape: keyof typeof shapes
  readonly turn: number
  readonly typed: string
  readonly touched?: Spot
  readonly locked: boolean
  readonly isDark?: boolean
}

const light = {
  ground: "#f2f2f4",
  ink: "#1b1b1d",
  soft: "#77777d",
  field: "#e3e3e7",
  card: "#fff",
  chosen: "#dcdce1",
}
const dark: typeof light = {
  ground: "#000",
  ink: "#f4f4f6",
  soft: "#98989f",
  field: "#1c1c1f",
  card: "#1c1c1f",
  chosen: "#3a3a3e",
}

const rowAt = (touched: Spot | undefined, height: number) =>
  touched && Math.floor(((touched.y / 10_000) * height - firstRow) / rowHeight)

function shapeSeen({ shape, turn }: Pick<SampleScreen, "shape" | "turn">) {
  const { width, height } = shapes[shape]
  return turn % 180 === 0 ? { width, height } : { width: height, height: width }
}

export function sampleThings(screen: SampleScreen): readonly Thing[] {
  if (screen.locked) return []
  const { width, height } = shapeSeen(screen)
  const thing = (
    role: string,
    label: string,
    left: number,
    top: number,
    wide: number,
    high: number,
  ): Thing => ({
    role,
    label,
    x: Math.round((left / width) * 10_000),
    y: Math.round((top / height) * 10_000),
    width: Math.round((wide / width) * 10_000),
    height: Math.round((high / height) * 10_000),
  })
  return [
    thing("application", "Low Tide", 0, 0, width, height),
    thing("heading", "Low Tide", 34, 128, 230, 64),
    { ...thing("search field", "Search", 30, 212, width - 60, 68), value: screen.typed },
    ...rows.map((name, index) =>
      thing(
        "button",
        name,
        38,
        firstRow - 4 + index * rowHeight,
        width - 76,
        rowHeight - 6,
      ),
    ),
  ].filter(({ y, height: high }) => y + high <= 10_000)
}

export async function samplePicture({
  shape,
  turn,
  typed,
  touched,
  locked,
  isDark = false,
}: SampleScreen): Promise<Uint8Array<ArrayBuffer> | undefined> {
  const raw = shapes[shape]
  const { width, height } = shapeSeen({ shape, turn })
  const canvas = document.createElement("canvas")
  canvas.width = raw.width
  canvas.height = raw.height
  const pen = canvas.getContext("2d")
  if (!pen) return undefined
  pen.translate(raw.width / 2, raw.height / 2)
  pen.rotate((-turn * Math.PI) / 180)
  pen.translate(-width / 2, -height / 2)
  const fill = (color: string, ...box: readonly [number, number, number, number]) => {
    pen.fillStyle = color
    pen.beginPath()
    pen.roundRect(...box, 26)
    pen.fill()
  }
  const write = (words: string, size: number, x: number, y: number, color: string) => {
    pen.fillStyle = color
    pen.font = `${size > 30 ? 600 : 400} ${size}px system-ui, sans-serif`
    pen.fillText(words, x, y)
  }
  const color = isDark ? dark : light
  pen.fillStyle = locked ? "#000" : color.ground
  pen.fillRect(0, 0, width, height)
  if (!locked) {
    write("12:51", 26, 64, 58, color.ink)
    if (shape === "phone" && turn === 0) fill("#000", width / 2 - 88, 22, 176, 50)
    write("Low Tide", 54, 34, 178, color.ink)
    fill(color.field, 30, 212, width - 60, 68)
    write(typed || "Search", 27, 58, 256, typed ? color.ink : color.soft)
    fill(color.card, 30, firstRow - 14, width - 60, rows.length * rowHeight + 20)
    const chosen = rowAt(touched, height)
    for (const [index, name] of rows.entries()) {
      const top = firstRow + index * rowHeight
      if (index === chosen) fill(color.chosen, 38, top - 4, width - 76, rowHeight - 6)
      write(name, 28, 62, top + 50, color.ink)
      write("›", 30, width - 78, top + 50, color.soft)
    }
  }
  const made = await new Promise<Blob | null>((done) =>
    canvas.toBlob(done, "image/jpeg", 0.9),
  )
  return made ? new Uint8Array(await made.arrayBuffer()) : undefined
}
