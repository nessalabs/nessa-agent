import { useCallback, useLayoutEffect, useRef, useState, type RefObject } from "react"
import { composerFieldSelector } from "../model/composer-field"
import {
  composerShapeFor,
  mayTakeOneLine,
  type ComposerLayout,
  type ComposerShape,
} from "../model/composer-layout"
import { pageModeFor } from "../model/page-mode"

function drawnAs<Result>(
  form: HTMLElement,
  shape: ComposerShape,
  read: () => Result,
): Result {
  const drawn = form.dataset.shape
  if (drawn === shape) return read()
  const seat = form.parentElement
  const height = seat?.style.height ?? ""
  if (seat) seat.style.height = `${seat.getBoundingClientRect().height}px`
  form.dataset.shape = shape
  try {
    return read()
  } finally {
    form.dataset.shape = drawn
    if (seat) seat.style.height = height
  }
}

const narrowestLineField = 120

function overflowsOneLine(field: HTMLElement, draft: string): boolean {
  const width = field.clientWidth
  if (width > 0 && width < narrowestLineField) return true
  return draft !== "" && field.scrollHeight > field.clientHeight + 1
}

function draftLines(field: HTMLElement): number {
  const style = getComputedStyle(field)
  const lineHeight = Number.parseFloat(style.lineHeight)
  const padding =
    Number.parseFloat(style.paddingTop) + Number.parseFloat(style.paddingBottom)
  return lineHeight > 0 ? Math.round((field.scrollHeight - padding) / lineHeight) : 1
}

export function useComposerFit(
  formRef: RefObject<HTMLFormElement | null>,
  {
    asked,
    page,
    attached,
    speaking,
    draft,
    onPageChange,
  }: {
    asked: ComposerLayout
    page: boolean
    attached: boolean
    speaking: boolean
    draft: string
    onPageChange: ((page: boolean) => void) | undefined
  },
): ComposerShape {
  const [overflowsLine, setOverflowsLine] = useState(false)
  const measured = mayTakeOneLine(asked, { page, attached, speaking, draft })
  const latest = useRef(draft)
  latest.current = draft
  const measure = useCallback(() => {
    const form = formRef.current
    const field = form?.querySelector<HTMLElement>(composerFieldSelector)
    setOverflowsLine(
      measured && form && field
        ? drawnAs(form, "line", () => overflowsOneLine(field, latest.current))
        : false,
    )
  }, [formRef, measured])
  useLayoutEffect(measure, [measure, draft])
  useLayoutEffect(() => {
    const form = formRef.current
    if (!measured || !form || typeof ResizeObserver === "undefined") return
    const resized = new ResizeObserver(measure)
    resized.observe(form)
    const body = form.querySelector(".desktop-composer-body")
    const gap = form.querySelector(".desktop-composer-gap")
    if (body) resized.observe(body)
    if (gap) resized.observe(gap)
    const replaced = new MutationObserver(measure)
    if (body) replaced.observe(body, { childList: true })
    return () => {
      resized.disconnect()
      replaced.disconnect()
    }
  }, [formRef, measured, measure])
  useLayoutEffect(() => {
    const form = formRef.current
    const field = form?.querySelector<HTMLElement>(composerFieldSelector)
    if (!form || !field || !onPageChange) return
    const next = pageModeFor(page, draft, () =>
      drawnAs(form, "rows", () => draftLines(field)),
    )
    if (next !== page) onPageChange(next)
  }, [formRef, draft, page, onPageChange])
  return composerShapeFor(asked, { page, attached, speaking, draft, overflowsLine })
}
