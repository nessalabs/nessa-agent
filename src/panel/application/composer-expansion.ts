export function takesExpansion(next: boolean, submitted: boolean): boolean {
  return next || !submitted
}
