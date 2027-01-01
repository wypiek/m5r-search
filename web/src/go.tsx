import { type AnchorHTMLAttributes, type MouseEvent, useSyncExternalStore } from 'react'

/** Where we are and how to get somewhere else. */
const watchers = new Set<() => void>()
const tell = () => watchers.forEach((f) => f())
addEventListener('popstate', tell)

export function go(to: string, how: 'push' | 'replace' = 'push') {
  if (to === location.pathname + location.search) return
  history[how === 'push' ? 'pushState' : 'replaceState']({ from: how === 'push' ? location.pathname : history.state?.from }, '', to)
  if (how === 'push') scrollTo(0, 0)
  tell()
}
/** Back to where somebody came from, or to `otherwise` when they came from outside. */
export const back = (otherwise: string) => (history.state?.from ? history.back() : go(otherwise))

export const usePlace = () => {
  const here = useSyncExternalStore((f) => (watchers.add(f), () => void watchers.delete(f)), () => location.pathname + location.search)
  const url = new URL(here, 'http://x')
  return { path: url.pathname, params: url.searchParams }
}

/** A press that means “here”, and not “in a new tab” or “copy this”. */
export const plainPress = (e: MouseEvent) => e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey

export function To({ to, onClick, ...rest }: { to: string } & AnchorHTMLAttributes<HTMLAnchorElement>) {
  return (
    <a
      href={to}
      onClick={(e) => {
        onClick?.(e)
        if (e.defaultPrevented || !plainPress(e)) return
        e.preventDefault()
        go(to)
      }}
      {...rest}
    />
  )
}
