export function shellWord(word: string): string {
  return /^[A-Za-z0-9._@%+:,/-][A-Za-z0-9._@%+=:,/-]*$/.test(word)
    ? word
    : `'${word.replaceAll("'", `'\\''`)}'`
}
