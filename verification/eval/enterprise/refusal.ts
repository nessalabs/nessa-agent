export async function refused<Code>(
  work: Promise<unknown>,
  reader: (error: unknown) => Code | undefined,
): Promise<Code | "saved"> {
  try {
    await work
    return "saved"
  } catch (error) {
    const code = reader(error)
    if (code === undefined) throw error
    return code
  }
}
