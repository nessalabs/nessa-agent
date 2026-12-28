export function option(args, name, fallback) {
  const index = args.indexOf(`--${name}`)
  if (index >= 0) {
    const value = args[index + 1]
    if (!value || value.startsWith("--")) throw new Error(`--${name} requires a value`)
    return value
  }
  const equals = args.find((argument) => argument.startsWith(`--${name}=`))
  return equals ? equals.slice(name.length + 3) : fallback
}
