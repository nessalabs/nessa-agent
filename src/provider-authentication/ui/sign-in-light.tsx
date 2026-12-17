import { useEffect, useRef } from "react"

type Rgb = readonly [number, number, number]

const VERTEX = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}"

/** A slow fbm light field in two shades of one colour, brightest at the left
 * edge and gone by the right, drawn premultiplied over the card's own fill. */
const FRAGMENT = `precision mediump float;
uniform vec2 r;uniform float t;uniform vec3 c;uniform vec3 c2;
float h(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float v=0.,a=.5;for(int k=0;k<5;k++){v+=a*n(p);p=p*2.03+vec2(1.7,9.2);a*=.5;}return v;}
void main(){
 vec2 uv=gl_FragCoord.xy/r;vec2 q=vec2(uv.x*r.x/r.y,uv.y);
 vec2 w=vec2(fbm(q*1.6+vec2(t*.035,-t*.02)),fbm(q*1.6+vec2(-t*.025,t*.03)+5.2));
 float f=fbm(q*2.2+w*1.8+vec2(t*.02,0.));
 float d=length((uv-vec2(.07,.5))*vec2(r.x/r.y,1.));
 float glow=exp(-d*d*2.4);
 float fade=pow(clamp(1.-uv.x*1.15,0.,1.),1.6);
 float a=(smoothstep(.35,.85,f)*.55+glow*.45)*fade*.42;
 float m=.5+.5*sin(t*.32+f*2.4+uv.x*1.6);
 vec3 tint=mix(c,c2,smoothstep(0.,1.,m));
 gl_FragColor=vec4(tint*a,a);
}`

/**
 * The sign-in card's backdrop. It only draws while on screen, holds a still
 * frame while the window's motion is reduced, and leaves the card's plain fill where
 * WebGL is missing.
 */
export function SignInLight({ tint, tint2 }: { tint: Rgb; tint2: Rgb }) {
  const ref = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    const host = ref.current
    if (!host || typeof WebGLRenderingContext === "undefined") return
    const canvas = host.ownerDocument.createElement("canvas")
    const gl = canvas.getContext("webgl", { antialias: false, premultipliedAlpha: true })
    if (!gl) return
    host.append(canvas)
    const discard = () => {
      gl.getExtension("WEBGL_lose_context")?.loseContext()
      canvas.remove()
    }
    const shader = (type: number, source: string) => {
      const made = gl.createShader(type)
      if (!made) return null
      gl.shaderSource(made, source)
      gl.compileShader(made)
      return made
    }
    const vertex = shader(gl.VERTEX_SHADER, VERTEX)
    const fragment = shader(gl.FRAGMENT_SHADER, FRAGMENT)
    const program = gl.createProgram()
    if (!vertex || !fragment || !program) return discard
    gl.attachShader(program, vertex)
    gl.attachShader(program, fragment)
    gl.linkProgram(program)
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return discard
    gl.useProgram(program)
    const buffer = gl.createBuffer()
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
      gl.STATIC_DRAW,
    )
    const position = gl.getAttribLocation(program, "p")
    gl.enableVertexAttribArray(position)
    gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0)
    const size = gl.getUniformLocation(program, "r")
    const time = gl.getUniformLocation(program, "t")
    gl.uniform3f(gl.getUniformLocation(program, "c"), ...tint)
    gl.uniform3f(gl.getUniformLocation(program, "c2"), ...tint2)

    const system = window.matchMedia("(prefers-reduced-motion: reduce)")
    const root = document.documentElement
    // The window's motion in effect, which it publishes on the root as
    // `data-motion`; a host that publishes none follows the system setting.
    const still = () =>
      root.dataset.motion === undefined
        ? system.matches
        : root.dataset.motion === "reduced"
    let frame = 0
    let visible = true
    let started: number | undefined
    const draw = (now: number) => {
      frame = 0
      started ??= now
      const scale = Math.min(window.devicePixelRatio || 1, 2)
      const width = Math.max(1, Math.round(canvas.clientWidth * scale))
      const height = Math.max(1, Math.round(canvas.clientHeight * scale))
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width
        canvas.height = height
        gl.viewport(0, 0, width, height)
      }
      gl.uniform2f(size, width, height)
      gl.uniform1f(time, 8 + (now - started) / 1000)
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
      if (visible && !still()) frame = requestAnimationFrame(draw)
    }
    const wake = () => {
      if (visible && !frame) frame = requestAnimationFrame(draw)
    }
    const observer = new IntersectionObserver(([entry]) => {
      visible = entry?.isIntersecting ?? false
      wake()
    })
    observer.observe(canvas)
    const motion = new MutationObserver(wake)
    motion.observe(root, { attributes: true, attributeFilter: ["data-motion"] })
    system.addEventListener("change", wake)
    frame = requestAnimationFrame(draw)
    return () => {
      cancelAnimationFrame(frame)
      observer.disconnect()
      motion.disconnect()
      system.removeEventListener("change", wake)
      discard()
    }
  }, [tint, tint2])
  return <span ref={ref} aria-hidden="true" className="agent-mark-card-light" />
}
