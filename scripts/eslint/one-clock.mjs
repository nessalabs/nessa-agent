/**
 * Time is read through the clock, never straight off the platform.
 *
 * `Date.now()`, `new Date()` with no argument, `Date()` and `performance.now()`
 * read the machine's clock where they stand, and `Date.now` handed on uncalled
 * gives the real clock to whatever takes it. A deadline measured that way can only be
 * tested by waiting for it on the wall, and a seeded or paused page cannot
 * freeze it. CODING_STANDARDS.md gate 9 puts the clock behind a seam like any
 * other outside read: composition reads it and hands a `() => number` down
 * (`ClockProvider`, `monotonicWallClock`), and the code below takes that.
 *
 * `eslint.config.js` turns this on for `src` and `packages` and off for the
 * clock adapters, composition and tests, which are where the platform's clock
 * is allowed. Timers (`setTimeout`, `requestAnimationFrame`) are not reads and
 * are not covered here.
 */
export const oneClock = {
  meta: {
    type: "problem",
    docs: {
      description:
        "Read the time through an injected clock, not Date.now, new Date() or performance.now",
    },
    schema: [],
    messages: {
      direct:
        "`{{call}}` reads the machine's clock directly, so no test can move it. Take a clock (`() => number`) as a parameter or from `useClock()`; only the clock adapters and composition read the platform's clock.",
    },
  },
  create(context) {
    const sourceCode = context.sourceCode
    /** `name` or `anything.name`, for `performance` reached through a window. */
    const named = (node, name) =>
      (node.type === "Identifier" && node.name === name) ||
      (node.type === "MemberExpression" &&
        !node.computed &&
        node.property.type === "Identifier" &&
        node.property.name === name)
    const report = (node) =>
      context.report({
        node,
        messageId: "direct",
        data: { call: sourceCode.getText(node) },
      })

    /** `Date.now` or `performance.now`, called or handed on uncalled. */
    const platformNow = (node) =>
      !node.computed &&
      node.property.type === "Identifier" &&
      node.property.name === "now" &&
      (named(node.object, "Date") || named(node.object, "performance"))

    return {
      // `Date.now()`, and `Date.now` passed as a clock (`useState(Date.now)`,
      // `{ now: Date.now }`): either way the code below gets the real clock.
      MemberExpression(node) {
        if (platformNow(node)) report(node)
      },
      // `Date()` without `new` reads the time too, as a string.
      CallExpression(node) {
        if (named(node.callee, "Date")) report(node)
      },
      NewExpression(node) {
        if (named(node.callee, "Date") && node.arguments.length === 0) report(node)
      },
    }
  },
}
