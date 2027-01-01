import { useEffect, useState, useSyncExternalStore } from 'react'

export function useMedia(query: string) {
  return useSyncExternalStore(
    (tell) => {
      const list = matchMedia(query)
      list.addEventListener('change', tell)
      return () => list.removeEventListener('change', tell)
    },
    () => matchMedia(query).matches,
    () => false,
  )
}
/** Renders again every so often, for clocks. */
export function useTicker(every: number, on = true) {
  const [, turn] = useState(0)
  useEffect(() => {
    if (!on) return
    const timer = setInterval(() => turn((n) => n + 1), every)
    return () => clearInterval(timer)
  }, [every, on])
}
/** Somebody asked for less movement: the system, or `data-motion="calm"` on <html>. */
export const isCalm = () => document.documentElement.dataset.motion === 'calm' || matchMedia('(prefers-reduced-motion: reduce)').matches
const watchCalm = (tell: () => void) => {
  const list = matchMedia('(prefers-reduced-motion: reduce)')
  const attribute = new MutationObserver(tell)
  attribute.observe(document.documentElement, { attributes: true, attributeFilter: ['data-motion'] })
  list.addEventListener('change', tell)
  return () => (attribute.disconnect(), list.removeEventListener('change', tell))
}
/** The same, kept up to date. Springs only listen to Motion: `<MotionConfig reducedMotion={useCalm() ? 'always' : 'never'}>`. */
export const useCalm = () => useSyncExternalStore(watchCalm, isCalm, () => false)
