export const viewOpens = ["here", "beside"] as const

export type ViewOpens = (typeof viewOpens)[number]

export function isViewOpens(value: unknown): value is ViewOpens {
  return viewOpens.some((each) => each === value)
}
