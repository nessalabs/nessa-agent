import type { LeftPage } from "./model/left-page"

export class LeftPages {
  private readonly pages = new Map<object, LeftPage>()

  constructor(private readonly most = 10) {}

  keep(owner: object, page: LeftPage | null) {
    this.pages.delete(owner)
    if (!page) return
    this.pages.set(owner, page)
    for (const oldest of this.pages.keys()) {
      if (this.pages.size <= this.most) return
      this.pages.delete(oldest)
    }
  }

  of(owner: object, url: string): LeftPage | null {
    const page = this.pages.get(owner)
    return page?.url === url ? page : null
  }

  forget(owner: object) {
    this.pages.delete(owner)
  }

  clear() {
    this.pages.clear()
  }
}
