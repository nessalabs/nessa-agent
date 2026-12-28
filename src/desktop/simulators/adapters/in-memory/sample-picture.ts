import type { Spot } from "../../model/phone-inputs"

const rows = ["Tides", "Reminders", "Units", "Appearance", "Notifications", "About"]
const shapes = {
  phone: { width: 603, height: 1_311 },
  button: { width: 603, height: 1_072 },
  tablet: { width: 834, height: 1_210 },
}
const firstRow = 330
const rowHeight = 92

export interface SampleScreen {
  readonly shape: keyof typeof shapes
  readonly typed: string
  readonly touched?: Spot
  readonly locked: boolean
}

const rowAt = (touched: Spot | undefined, height: number) =>
  touched && Math.floor(((touched.y / 10_000) * height - firstRow) / rowHeight)

export async function samplePicture({
  shape,
  typed,
  touched,
  locked,
}: SampleScreen): Promise<Uint8Array<ArrayBuffer> | undefined> {
  const { width, height } = shapes[shape]
  const canvas = document.createElement("canvas")
  canvas.width = width
  canvas.height = height
  const pen = canvas.getContext("2d")
  if (!pen) return undefined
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
  pen.fillStyle = locked ? "#000" : "#f2f2f4"
  pen.fillRect(0, 0, width, height)
  if (!locked) {
    write("12:51", 26, 64, 58, "#1b1b1d")
    if (shape === "phone") fill("#000", width / 2 - 88, 22, 176, 50)
    write("Low Tide", 54, 34, 178, "#1b1b1d")
    fill("#e3e3e7", 30, 212, width - 60, 68)
    write(typed || "Search", 27, 58, 256, typed ? "#1b1b1d" : "#77777d")
    fill("#fff", 30, firstRow - 14, width - 60, rows.length * rowHeight + 20)
    const chosen = rowAt(touched, height)
    for (const [index, name] of rows.entries()) {
      const top = firstRow + index * rowHeight
      if (index === chosen) fill("#dcdce1", 38, top - 4, width - 76, rowHeight - 6)
      write(name, 28, 62, top + 50, "#1b1b1d")
      write("›", 30, width - 78, top + 50, "#a0a0a6")
    }
  }
  const made = await new Promise<Blob | null>((done) =>
    canvas.toBlob(done, "image/jpeg", 0.9),
  )
  return made ? new Uint8Array(await made.arrayBuffer()) : undefined
}
