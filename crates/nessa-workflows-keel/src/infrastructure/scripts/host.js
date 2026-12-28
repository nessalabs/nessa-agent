;((given) => {
  const Real = Date
  const now = given.now
  function Pinned(...at) {
    if (!new.target) return new Real(now).toString()
    return Reflect.construct(Real, at.length === 0 ? [now] : at, new.target)
  }
  Pinned.prototype = Real.prototype
  Pinned.parse = Real.parse
  Pinned.UTC = Real.UTC
  Pinned.now = () => now
  Object.defineProperty(Real.prototype, "constructor", { value: Pinned })
  globalThis.Date = Pinned
  for (const name of ["random"]) delete Math[name]
  for (const name of ["performance", "WeakRef", "FinalizationRegistry"])
    delete globalThis[name]
})
