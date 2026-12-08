export async function refusal(work: Promise<unknown>): Promise<string> {
  try {
    await work
    return "saved"
  } catch (error) {
    return codeOf(error)
  }
}

export function codeOf(error: unknown): string {
  for (let each: unknown = error; each; each = (each as { cause?: unknown }).cause) {
    const code = (each as { code?: unknown }).code
    if (typeof code === "string") return code
  }
  return String(error)
}
