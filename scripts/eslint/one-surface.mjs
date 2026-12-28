const marks = new Set(["inert", "data-under-cover"])

export const oneSurface = {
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
      transition:
        "`{{text}}` starts a view transition of its own. Switch views with `switchSurface` from `src/desktop/ui/surface-switch.ts`: one crossfade on the window's motion, at once with reduced motion or no view transitions.",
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
        if (name === "startViewTransition") {
          context.report({
            node,
            messageId: "transition",
            data: { text: sourceCode.getText(node.callee) },
          })
          return
        }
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
