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

    const platformNow = (node) =>
      !node.computed &&
      node.property.type === "Identifier" &&
      node.property.name === "now" &&
      (named(node.object, "Date") || named(node.object, "performance"))

    return {
      MemberExpression(node) {
        if (platformNow(node)) report(node)
      },
      CallExpression(node) {
        if (named(node.callee, "Date")) report(node)
      },
      NewExpression(node) {
        if (named(node.callee, "Date") && node.arguments.length === 0) report(node)
      },
    }
  },
}
