import {
  isPartSeen,
  partIsOf,
  faceOf,
  innerRound,
  round,
  spineOut,
  thick,
  type FacePart,
  type FoldSpace,
  type Leaf,
} from "../../model/fold-space"
import { bentAt, type Side } from "../../model/fold"
import { inOrder, sized, spotOf, type Matrix } from "../../model/matrix"
import { band, face, spine, type Solid } from "../../model/phone-solid"
import { openPlainPhone } from "./plain-phone"

export interface ScenePose {
  readonly space: FoldSpace
  readonly leaf: Leaf
  readonly degrees: number
  readonly width: number
  readonly height: number
  readonly glow: Readonly<Record<Side, number>>
}

export interface PhoneScene {
  readonly pose: (pose: ScenePose) => void
  readonly picture: (side: Side, picture: HTMLCanvasElement) => void
  readonly close: () => void
}

const mostDense = 3
const deep = 0.2

const solidVertex = `#version 300 es
in vec3 at;
in vec3 out_;
uniform mat4 place;
uniform mat3 turned;
out vec3 facing;
out vec2 local;
void main() {
  facing = turned * out_;
  local = at.xy;
  gl_Position = place * vec4(at, 1.0);
}`

const metalFragment = `#version 300 es
precision highp float;
in vec3 facing;
in vec2 local;
out vec4 color;
void main() {
  vec3 n = normalize(facing);
  float sky = smoothstep(-0.9, 1.0, -n.y);
  float key = pow(max(dot(n, normalize(vec3(-0.35, -0.55, 0.75))), 0.0), 5.0);
  float side = pow(max(dot(n, normalize(vec3(-0.9, -0.1, 0.35))), 0.0), 8.0);
  float edge = smoothstep(0.0, 0.55, n.z);
  float light = 0.17 + 0.2 * sky + 0.24 * key + 0.17 * side + 0.08 * edge;
  color = vec4(vec3(0.945, 0.965, 1.0) * light, 1.0);
}`

const glassFragment = `#version 300 es
precision highp float;
in vec3 facing;
in vec2 local;
uniform sampler2D picture;
uniform vec2 from;
uniform vec2 across;
uniform vec4 screen;
uniform float cut;
uniform vec2 corners;
uniform float glow;
uniform float tilt;
uniform float fold;
out vec4 color;
float box(vec2 p, vec2 half_, float r) {
  vec2 q = abs(p) - half_ + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
void main() {
  vec2 middle = vec2(cut + screen.z, screen.y + screen.w) * 0.5;
  vec2 half_ = vec2(screen.z - cut, screen.w - screen.y) * 0.5;
  vec2 p = local - middle;
  float d = box(p, half_, p.x > 0.0 ? corners.y : corners.x);
  float inside = clamp(0.5 - d / max(fwidth(d), 1e-5), 0.0, 1.0);
  vec2 uv = from + across * (local - screen.xy) / (screen.zw - screen.xy);
  vec3 lit = texture(picture, uv, -0.35).rgb;
  float sheen = 0.035 * smoothstep(0.55, -0.1, local.x * 0.55 + (local.y + 0.7) * 0.45);
  vec3 glass = vec3(0.012, 0.012, 0.015) + sheen;
  vec3 shown = mix(glass, lit, glow);
  float shade = 1.0 - tilt - fold * exp(-local.x / 0.1);
  color = vec4(mix(vec3(0.012, 0.012, 0.015) + sheen * 0.5, shown, inside) * shade, 1.0);
}`

const shadowVertex = `#version 300 es
in vec3 at;
uniform vec2 stage;
out vec2 spot;
void main() {
  spot = at.xy * stage * 0.5;
  gl_Position = vec4(at.x, -at.y, 0.0, 1.0);
}`

const shadowFragment = `#version 300 es
precision highp float;
in vec2 spot;
uniform vec2 first[4];
uniform vec2 second[4];
uniform float dots;
uniform vec2 grown;
out vec4 color;
float quad(vec2 p, vec2 v[4]) {
  float d = dot(p - v[0], p - v[0]);
  float s = 1.0;
  for (int i = 0, j = 3; i < 4; j = i, i++) {
    vec2 e = v[j] - v[i];
    vec2 w = p - v[i];
    vec2 b = w - e * clamp(dot(w, e) / max(dot(e, e), 1e-4), 0.0, 1.0);
    d = min(d, dot(b, b));
    bvec3 c = bvec3(p.y >= v[i].y, p.y < v[j].y, e.x * w.y > e.y * w.x);
    if (all(c) || all(not(c))) s *= -1.0;
  }
  return s * sqrt(d);
}
float soft(float down, float blur) {
  vec2 p = spot - vec2(0.0, down * dots);
  float d = min(quad(p, first) / dots - grown.x, quad(p, second) / dots - grown.y);
  return 1.0 - smoothstep(-blur, blur, d);
}
void main() {
  color = vec4(0.0, 0.0, 0.0, 0.17 * soft(0.055, 0.14) + 0.12 * soft(0.014, 0.04));
}`

const mirror = sized(-1, 1)
const wholeView: Solid = {
  points: Float32Array.from([
    ...[-1, -1, 0, 0, 0, 1],
    ...[3, -1, 0, 0, 0, 1],
    ...[-1, 3, 0, 0, 0, 1],
  ]),
  count: 3,
}

const turnedNormals = (degrees: number, across: 1 | -1, front: 1 | -1) => {
  const angle = (degrees * Math.PI) / 180
  const [c, s] = [Math.cos(angle), Math.sin(angle)]
  return (roll: number) => {
    const turn = (roll * Math.PI) / 180
    const [rc, rs] = [Math.cos(turn), Math.sin(turn)]
    return [
      rc * c * across,
      rs * c * across,
      -s * across,
      -rs,
      rc,
      0,
      rc * s * front,
      rs * s * front,
      c * front,
    ]
  }
}

export function openPhoneScene(host: HTMLElement): PhoneScene | undefined {
  const canvas = host.ownerDocument.createElement("canvas")
  const gl = canvas.getContext("webgl2", {
    alpha: true,
    antialias: true,
    premultipliedAlpha: true,
  })
  host.append(canvas)
  if (!gl) return openPlainPhone(canvas)
  let frame: number | undefined
  let posed: ScenePose | undefined
  const pictures = new Map<Side, HTMLCanvasElement>()
  const stale = new Set<Side>()
  let drawn: ReturnType<typeof build> | undefined

  function build(high: number) {
    if (!gl) return undefined
    const program = (vertex: string, fragment: string) => {
      const made = gl.createProgram()
      for (const [kind, source] of [
        [gl.VERTEX_SHADER, vertex],
        [gl.FRAGMENT_SHADER, fragment],
      ] as const) {
        const shader = gl.createShader(kind)
        if (!shader) continue
        gl.shaderSource(shader, source)
        gl.compileShader(shader)
        gl.attachShader(made, shader)
      }
      gl.bindAttribLocation(made, 0, "at")
      gl.bindAttribLocation(made, 1, "out_")
      gl.linkProgram(made)
      if (!gl.getProgramParameter(made, gl.LINK_STATUS) && !gl.isContextLost())
        console.warn("The phone could not be drawn", gl.getProgramInfoLog(made))
      const places = new Map<string, WebGLUniformLocation | null>()
      return {
        use: () => gl.useProgram(made),
        of: (name: string) => {
          if (!places.has(name)) places.set(name, gl.getUniformLocation(made, name))
          return places.get(name) ?? null
        },
      }
    }
    const solid = (first: Solid, usage: GLenum = gl.STATIC_DRAW) => {
      const shape = gl.createVertexArray()
      const buffer = gl.createBuffer()
      let { count } = first
      const put = (next: Solid) => {
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
        gl.bufferData(gl.ARRAY_BUFFER, next.points, usage)
        count = next.count
      }
      gl.bindVertexArray(shape)
      put(first)
      for (const [at, offset] of [
        [0, 0],
        [1, 12],
      ] as const) {
        gl.enableVertexAttribArray(at)
        gl.vertexAttribPointer(at, 3, gl.FLOAT, false, 24, offset)
      }
      return {
        put,
        draw: () => {
          gl.bindVertexArray(shape)
          gl.drawArrays(gl.TRIANGLES, 0, count)
        },
      }
    }
    const sharper = gl.getExtension("EXT_texture_filter_anisotropic")
    const texture = () => {
      const made = gl.createTexture()
      gl.bindTexture(gl.TEXTURE_2D, made)
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        1,
        1,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        new Uint8Array([0, 0, 0, 255]),
      )
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      if (sharper) gl.texParameteri(gl.TEXTURE_2D, sharper.TEXTURE_MAX_ANISOTROPY_EXT, 8)
      gl.generateMipmap(gl.TEXTURE_2D)
      return made
    }
    return {
      high,
      raise: Number.NaN,
      metal: program(solidVertex, metalFragment),
      glass: program(solidVertex, glassFragment),
      shadow: program(shadowVertex, shadowFragment),
      band: solid(band(high)),
      inner: solid(face(high, "inner")),
      outer: solid(face(high, "outer")),
      spine: solid(spine(high, 0), gl.DYNAMIC_DRAW),
      view: solid(wholeView),
      textures: { outside: texture(), inside: texture() },
    }
  }

  const draw = () => {
    frame = undefined
    if (!posed || gl.isContextLost()) return
    const { space, leaf, width, height, glow, degrees } = posed
    const { raise } = bentAt(degrees)
    const { high, rim } = leaf
    if (drawn?.high !== high) {
      drawn = build(high)
      for (const side of pictures.keys()) stale.add(side)
    }
    if (!drawn) return
    const { metal, glass, shadow, textures } = drawn
    const dense = Math.min(mostDense, devicePixelRatio)
    const [wide, tall] = [Math.round(width * dense), Math.round(height * dense)]
    if (canvas.width !== wide || canvas.height !== tall) {
      canvas.width = wide
      canvas.height = tall
    }
    gl.viewport(0, 0, wide, tall)
    for (const side of stale) {
      const picture = pictures.get(side)
      if (!picture) continue
      gl.bindTexture(gl.TEXTURE_2D, textures[side])
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture)
      gl.generateMipmap(gl.TEXTURE_2D)
    }
    stale.clear()
    if (drawn.raise !== raise) {
      drawn.spine.put(spine(high, raise))
      drawn.raise = raise
    }
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
    const clip = sized(2 / width, -2 / height, -deep / space.dots)
    const leftSolid = inOrder(space.left, mirror)

    gl.disable(gl.DEPTH_TEST)
    shadow.use()
    gl.uniform2f(shadow.of("stage"), width, height)
    gl.uniform1f(shadow.of("dots"), space.dots)
    const grownOf = (leafPlace: Matrix) => {
      const near = spotOf(leafPlace, 0, 0, -thick / 2)
      const far = spotOf(leafPlace, 1, 0, -thick / 2)
      const wide = Math.hypot(far.x - near.x, far.y - near.y) / space.dots
      return round * Math.min(1, wide)
    }
    const fromHinge = Math.min(1, Math.max(0, 2 - degrees / 45))
    const corners = (leafPlace: Matrix, grown: number) => {
      const end = high / 2 - grown
      const start = Math.max(0, grown - spineOut) * fromHinge
      return [
        [start, -end],
        [1 - grown, -end],
        [1 - grown, end],
        [start, end],
      ].flatMap(([x = 0, y = 0]) => {
        const spot = spotOf(leafPlace, x, y, -thick / 2)
        return [spot.x, spot.y]
      })
    }
    const [right, left] = [grownOf(space.right), grownOf(leftSolid)]
    gl.uniform2f(shadow.of("grown"), right, left)
    gl.uniform2fv(shadow.of("first"), corners(space.right, right))
    gl.uniform2fv(shadow.of("second"), corners(leftSolid, left))
    drawn.view.draw()

    gl.enable(gl.DEPTH_TEST)
    metal.use()
    for (const { solid, place, normals } of [
      {
        solid: drawn.band,
        place: space.right,
        normals: turnedNormals(space.turnedRight, 1, 1),
      },
      {
        solid: drawn.band,
        place: leftSolid,
        normals: turnedNormals(space.turnedLeft, -1, 1),
      },
      {
        solid: drawn.spine,
        place: space.right,
        normals: turnedNormals(space.turnedRight, 1, 1),
      },
    ]) {
      gl.uniformMatrix4fv(metal.of("place"), false, inOrder(clip, place))
      gl.uniformMatrix3fv(metal.of("turned"), false, normals(space.roll))
      solid.draw()
    }

    glass.use()
    gl.uniform1i(glass.of("picture"), 0)
    const reach = high / 2 - rim
    const foldShade = 0.16 * Math.min(1, raise / 90)
    const tiltOf = (degrees: number) =>
      0.3 * (1 - Math.abs(Math.cos((degrees * Math.PI) / 180)))
    const inner = [0, -reach, 1 - rim, reach]
    const faces: readonly {
      part: FacePart
      place: Matrix
      turned: number
      screen: readonly number[]
      from: readonly [number, number]
      across: readonly [number, number]
      fold: number
      cut: number
    }[] = [
      {
        part: "right",
        place: space.right,
        turned: space.turnedRight,
        screen: inner,
        from: [0.5, 0],
        across: [0.5, 1],
        fold: foldShade,
        cut: -1,
      },
      {
        part: "left",
        place: leftSolid,
        turned: space.turnedLeft,
        screen: inner,
        from: [0.5, 0],
        across: [-0.5, 1],
        fold: foldShade,
        cut: -1,
      },
      {
        part: "outside",
        place: faceOf(space, "outside"),
        turned: space.turnedLeft,
        screen: [rim, -reach, 1 - rim, reach],
        from: [0, 0],
        across: [1, 1],
        fold: 0,
        cut: rim,
      },
    ]
    for (const each of faces) {
      const side = partIsOf(each.part)
      if (!isPartSeen(degrees, each.part)) continue
      gl.bindTexture(gl.TEXTURE_2D, textures[side])
      gl.uniformMatrix4fv(glass.of("place"), false, inOrder(clip, each.place))
      gl.uniformMatrix3fv(
        glass.of("turned"),
        false,
        turnedNormals(each.turned, 1, 1)(space.roll),
      )
      gl.uniform4fv(glass.of("screen"), each.screen)
      gl.uniform2fv(glass.of("from"), each.from)
      gl.uniform2fv(glass.of("across"), each.across)
      gl.uniform1f(glass.of("cut"), each.cut)
      gl.uniform2f(glass.of("corners"), innerRound, round - rim)
      gl.uniform1f(glass.of("glow"), pictures.has(side) ? glow[side] : 0)
      gl.uniform1f(glass.of("tilt"), tiltOf(each.turned))
      gl.uniform1f(glass.of("fold"), each.fold)
      drawn[each.part === "outside" ? "outer" : "inner"].draw()
    }
  }
  const soon = () => {
    frame ??= requestAnimationFrame(draw)
  }
  let density: MediaQueryList | undefined
  const onDensity = () => {
    density?.removeEventListener("change", onDensity)
    density = matchMedia(`(resolution: ${devicePixelRatio}dppx)`)
    density.addEventListener("change", onDensity)
    soon()
  }
  onDensity()
  const lost = (event: Event) => {
    event.preventDefault()
    drawn = undefined
  }
  canvas.addEventListener("webglcontextlost", lost)
  canvas.addEventListener("webglcontextrestored", soon)
  return {
    pose: (next) => {
      const isFirst = !posed
      posed = next
      if (isFirst) draw()
      else soon()
    },
    picture: (side, picture) => {
      pictures.set(side, picture)
      stale.add(side)
      soon()
    },
    close: () => {
      if (frame !== undefined) cancelAnimationFrame(frame)
      density?.removeEventListener("change", onDensity)
      canvas.removeEventListener("webglcontextlost", lost)
      canvas.removeEventListener("webglcontextrestored", soon)
      gl.getExtension("WEBGL_lose_context")?.loseContext()
      canvas.remove()
    },
  }
}
