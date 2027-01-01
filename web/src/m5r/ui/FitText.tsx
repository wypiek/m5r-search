import { useLayoutEffect, useRef } from 'react'
import { cn } from '../cn'

/** The largest size at which the words fit. A word is only broken when it would not fit even at the smallest. */
export function fitWords(box: HTMLElement, words: HTMLElement, min: number, max: number) {
  if (!box.clientHeight || !box.clientWidth) return
  const fits = (size: number) => {
    words.style.fontSize = `${size}px`
    return words.offsetHeight <= box.clientHeight && words.scrollWidth <= box.clientWidth
  }
  words.style.overflowWrap = 'normal'
  words.style.fontSize = `${min}px`
  if (words.scrollWidth > box.clientWidth) words.style.overflowWrap = 'anywhere'
  let lo = min
  let hi = max
  while (hi - lo > 1) {
    const mid = (lo + hi) / 2
    if (fits(mid)) lo = mid
    else hi = mid
  }
  words.style.fontSize = `${Math.floor(lo)}px`
}

/** Sets words as large as their box allows. */
export function FitText({ children, max = 200, min = 15, className }: { children: string; max?: number; min?: number; className?: string }) {
  const box = useRef<HTMLDivElement>(null)
  const text = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => {
    const b = box.current!
    const t = text.current!
    const fit = () => fitWords(b, t, min, max)
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(b)
    void document.fonts.ready.then(fit)
    return () => watch.disconnect()
  }, [children, max, min])
  return (
    <div ref={box} className={cn('flex min-h-0 w-full flex-1 items-center', className)}>
      <p ref={text} className="w-full whitespace-pre-wrap text-pretty">{children}</p>
    </div>
  )
}
