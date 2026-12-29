if (typeof window !== "undefined" && typeof globalThis.ResizeObserver === "undefined")
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
