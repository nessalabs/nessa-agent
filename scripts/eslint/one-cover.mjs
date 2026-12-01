/**
 * What a cover hides is hidden in one place.
 *
 * A cover (Settings, the Agents overview, the New channel flow) stands over a
 * region that stays mounted and painted under it. `coverRegion` in
 * `src/desktop/ui/cover.ts` makes that region inert and marks it
 * `data-covered`, which has a FLIP slide it with its cover, so the cover's
 * own motion never shows it. A region made inert by hand is read as a column
 * that folded away: it is left where it lands and shows beside the sliding
 * cover (CODING_STANDARDS.md, "Covers").
 *
 * `eslint.config.js` turns this on for `src/desktop` and off for
 * `src/desktop/ui/cover.ts` and tests. An `inert` prop in JSX — a folded
 * column, a closed card — is not covered here.
 */
const marks = new Set(["inert", "data-covered"])

export const oneCover = {
  meta: {
    type: "problem",
    docs: {
      description:
        "Cover a region through coverRegion (ui/cover.ts), not by setting inert",
    },
    schema: [],
    messages: {
      direct:
        "`{{text}}` hides a region by hand. Use `coverRegion` from `src/desktop/ui/cover.ts`: it makes the region inert and marks it covered, so it moves with the cover over it instead of showing beside it.",
    },
  },
  create(context) {
    const sourceCode = context.sourceCode
    const report = (node) =>
      context.report({
        node,
        messageId: "direct",
        data: { text: sourceCode.getText(node) },
      })
    const method = (node) =>
      node.callee.type === "MemberExpression" &&
      !node.callee.computed &&
      node.callee.property.type === "Identifier"
        ? node.callee.property.name
        : null
    return {
      CallExpression(node) {
        const name = method(node)
        if (
          name !== "setAttribute" &&
          name !== "toggleAttribute" &&
          name !== "removeAttribute"
        )
          return
        const [first] = node.arguments
        if (first?.type === "Literal" && marks.has(first.value)) report(node)
      },
      AssignmentExpression(node) {
        const target = node.left
        if (
          target.type === "MemberExpression" &&
          !target.computed &&
          target.property.type === "Identifier" &&
          target.property.name === "inert"
        )
          report(node)
      },
    }
  },
}
