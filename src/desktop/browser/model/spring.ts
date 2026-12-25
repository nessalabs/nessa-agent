export interface Spring {
  readonly at: number
  readonly speed: number
}

export const still = (at: number): Spring => ({ at, speed: 0 })

export function stepSpring(
  spring: Spring,
  to: number,
  seconds: number,
  response: number,
  damping = 1,
): Spring {
  const rate = (2 * Math.PI) / response
  const slice = seconds / 4
  let { at, speed } = spring
  for (let part = 0; part < 4; part += 1) {
    speed += (-rate * rate * (at - to) - 2 * damping * rate * speed) * slice
    at += speed * slice
  }
  return Math.abs(at - to) < 0.0005 && Math.abs(speed) < 0.005 ? still(to) : { at, speed }
}
