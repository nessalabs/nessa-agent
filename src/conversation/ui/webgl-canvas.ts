import type { Aim, Canvas } from "./run-picture"

const VERTEX = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}"
const MOST_DENSE = 2

export type Size = { readonly width: number; readonly height: number }

export function openCanvas(
  host: HTMLElement,
  fragment: string,
  size: () => Size,
  lost: () => void,
): Canvas | undefined {
  const canvas = host.ownerDocument.createElement("canvas")
  const gl = canvas.getContext("webgl", {
    alpha: false,
    antialias: false,
    powerPreference: "low-power",
  })
  if (!gl) return undefined
  const free = () => {
    canvas.removeEventListener("webglcontextlost", lost)
    gl.getExtension("WEBGL_lose_context")?.loseContext()
    canvas.remove()
  }
  const program = gl.createProgram()
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(kind)
    if (!shader) break
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    console.warn("A card’s picture could not be made", gl.getProgramInfoLog(program))
    free()
    return undefined
  }
  gl.useProgram(program)
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
  const corner = gl.getAttribLocation(program, "p")
  gl.enableVertexAttribArray(corner)
  gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0)
  const place = (name: string) => gl.getUniformLocation(program, name)
  const [t, a, b, z, r] = [place("t"), place("a"), place("b"), place("z"), place("r")]
  canvas.addEventListener("webglcontextlost", lost)
  host.append(canvas)
  return {
    free,
    draw: (seconds: number, at: Aim) => {
      const { width, height } = size()
      if (width === 0 || height === 0) return
      const dense = Math.min(MOST_DENSE, Math.max(1, window.devicePixelRatio))
      const [wide, high] = [Math.round(width * dense), Math.round(height * dense)]
      if (canvas.width !== wide || canvas.height !== high) {
        canvas.width = wide
        canvas.height = high
        gl.viewport(0, 0, wide, high)
      }
      gl.uniform1f(t, seconds)
      gl.uniform1f(a, at[0])
      gl.uniform1f(b, at[1])
      gl.uniform1f(z, dense)
      gl.uniform2f(r, width, height)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
    },
  }
}
