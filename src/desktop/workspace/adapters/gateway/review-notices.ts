import { desktopEventBus } from "../../../adapters/desktop-event-bus"

export interface WaitingReview {
  readonly conversationId: string
  readonly executionId: string
  readonly permissionId: string
  readonly tool: string
  readonly conversationTitle?: string
  readonly question?: string
}

const ASK_NOTICE = "owner-ask"

export function waitingAsk(
  conversationId: string,
  ask: { readonly askId: string; readonly question: string },
  title: string | null | undefined,
): WaitingReview {
  const named = title?.trim()
  return {
    conversationId: conversationId,
    executionId: ask.askId,
    permissionId: ASK_NOTICE,
    tool: "ask_owner",
    question: ask.question,
    ...(named ? { conversationTitle: named } : {}),
  }
}

export function rangTimer(
  conversationId: string,
  ring: { readonly viewId: string; readonly label: string; readonly dueAtMs: number },
  title: string | null | undefined,
): WaitingReview {
  const named = title?.trim()
  return {
    conversationId,
    executionId: ring.viewId,
    permissionId: `timer-${ring.dueAtMs}`,
    tool: "set_timer",
    question: `Time’s up: ${ring.label}`,
    ...(named ? { conversationTitle: named } : {}),
  }
}

export interface NoticeSources {
  readonly reviews: (reviews: readonly WaitingReview[]) => void
  readonly asks: (asks: readonly WaitingReview[]) => void
  readonly rings: (rings: readonly WaitingReview[]) => void
}

export function mergedNotices(
  apply: (notices: readonly WaitingReview[]) => void,
): NoticeSources {
  const held = new Map<keyof NoticeSources, readonly WaitingReview[]>()
  const from = (source: keyof NoticeSources) => (next: readonly WaitingReview[]) => {
    held.set(source, next)
    apply([
      ...(held.get("reviews") ?? []),
      ...(held.get("asks") ?? []),
      ...(held.get("rings") ?? []),
    ])
  }
  return { reviews: from("reviews"), asks: from("asks"), rings: from("rings") }
}

export interface ReviewNotifier {
  show(review: WaitingReview): void
  clear(review: WaitingReview): void
}

export type NoticeAccess = "unsupported" | "not-asked" | "allowed" | "denied"

export interface NoticeAccessSource {
  read(): Promise<NoticeAccess>
  ask(): Promise<NoticeAccess>
  readonly blocked: string
}

export function openReview(conversationId: string): void {
  if (conversationId.length > 0) desktopEventBus.emit("open-review", conversationId)
}

function text(record: object, name: string): string | null {
  if (!Object.hasOwn(record, name)) return null
  const value = (record as Record<string, unknown>)[name]
  return typeof value === "string" && value.length > 0 ? value : null
}

export function waitingReviews(payload: unknown): readonly WaitingReview[] | null {
  if (
    typeof payload !== "object" ||
    payload === null ||
    !Object.hasOwn(payload, "reviews")
  )
    return null
  const reviews = (payload as { reviews: unknown }).reviews
  if (!Array.isArray(reviews)) return null
  const parsed: WaitingReview[] = []
  for (const review of reviews) {
    if (typeof review !== "object" || review === null) return null
    const conversationId = text(review, "sessionId")
    const executionId = text(review, "turnId")
    const permissionId = text(review, "permissionId")
    const tool = text(review, "tool")
    if (!conversationId || !executionId || !permissionId || !tool) return null
    const title = text(review, "title")?.trim()
    parsed.push({
      conversationId: conversationId,
      executionId: executionId,
      permissionId,
      tool,
      ...(title ? { conversationTitle: title } : {}),
    })
  }
  return parsed
}

let waitingNow: readonly WaitingReview[] = []

export function reviewWaitsIn(conversationId: string): boolean {
  return waitingNow.some((review) => review.conversationId === conversationId)
}

export const noticeKey = (review: WaitingReview) =>
  `${review.conversationId}\u0000${review.executionId}\u0000${review.permissionId}`

export function applyReviewSnapshot(
  previous: readonly WaitingReview[],
  next: readonly WaitingReview[],
  notifier: ReviewNotifier,
): void {
  const staying = new Set(next.map(noticeKey))
  for (const review of previous) {
    if (!staying.has(noticeKey(review))) notifier.clear(review)
  }
  const shown = new Set(previous.map(noticeKey))
  for (const review of next) {
    if (!shown.has(noticeKey(review))) notifier.show(review)
  }
}

export function waitingReviewNotices(notifier: ReviewNotifier): {
  apply: (reviews: readonly WaitingReview[]) => void
  showWaiting: () => void
} {
  let previous: readonly WaitingReview[] = []
  let latest: readonly WaitingReview[] = []
  return {
    apply(reviews) {
      waitingNow = reviews
      applyReviewSnapshot(previous, reviews, notifier)
      previous = reviews
      latest = reviews
    },
    showWaiting() {
      applyReviewSnapshot([], latest, notifier)
      previous = latest
    },
  }
}

let readConversationTitle: (conversationId: string) => string | null = () => null
let showWaitingReviewsNow: (() => void) | undefined

function noticeText(review: WaitingReview): { title: string; body: string } {
  const name =
    review.conversationTitle ?? readConversationTitle(review.conversationId)?.trim()
  return {
    title: review.question ?? `${review.tool} needs a decision`,
    body: name ? name : review.conversationId,
  }
}

const permissionAccess = (permission: NotificationPermission): NoticeAccess =>
  permission === "granted" ? "allowed" : permission === "denied" ? "denied" : "not-asked"

export const browserNoticeAccess: NoticeAccessSource = {
  read: () =>
    Promise.resolve(
      typeof Notification === "undefined"
        ? "unsupported"
        : permissionAccess(Notification.permission),
    ),
  ask: () =>
    typeof Notification === "undefined"
      ? Promise.resolve("unsupported")
      : Notification.requestPermission().then(permissionAccess),
  blocked: "Blocked. Allow them in this browser’s settings.",
}

let noticeAccessNow: NoticeAccessSource = browserNoticeAccess

export function bindNoticeAccess(source: NoticeAccessSource): void {
  noticeAccessNow = source
}

export function noticeAccess(): NoticeAccessSource {
  return noticeAccessNow
}

export function bindConversationTitles(
  read: (conversationId: string) => string | null,
): void {
  readConversationTitle = read
}

export function bindWaitingReviewNotices(showWaiting: () => void): void {
  showWaitingReviewsNow = showWaiting
}

export function showWaitingReviews(): void {
  showWaitingReviewsNow?.()
}

export function browserReviewNotifier(
  open: (conversationId: string) => void,
): ReviewNotifier {
  const shown = new Map<string, Notification>()
  const post = (review: WaitingReview) => {
    const id = noticeKey(review)
    if (shown.has(id) || typeof Notification === "undefined") return
    if (Notification.permission !== "granted") return
    const { title, body } = noticeText(review)
    const notice = new Notification(title, { body, tag: id })
    notice.onclick = () => {
      open(review.conversationId)
      window.focus()
    }
    shown.set(id, notice)
  }
  return {
    show(review) {
      post(review)
    },
    clear(review) {
      const id = noticeKey(review)
      shown.get(id)?.close()
      shown.delete(id)
    },
  }
}

export interface WaitingNotice extends WaitingReview {
  readonly title: string
  readonly body: string
}

export interface HostNotices {
  sync(notices: readonly WaitingNotice[]): Promise<void>
}

export function hostReviewNotices(host: HostNotices): {
  apply: (reviews: readonly WaitingReview[]) => void
  showWaiting: () => void
} {
  let latest: readonly WaitingReview[] = []
  let sending = false
  let queued = false
  const send = () => {
    if (sending) {
      queued = true
      return
    }
    sending = true
    queued = false
    const notices = latest.map((review) => ({ ...review, ...noticeText(review) }))
    void host
      .sync(notices)
      .catch((cause: unknown) => {
        console.warn("[nessa] review notices were not updated", cause)
      })
      .finally(() => {
        sending = false
        if (queued) send()
      })
  }
  return {
    apply(reviews) {
      waitingNow = reviews
      latest = reviews
      send()
    },
    showWaiting() {
      send()
    },
  }
}
