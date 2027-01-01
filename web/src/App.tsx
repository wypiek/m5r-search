import { MotionConfig } from 'motion/react'
import { useEffect } from 'react'
import { usePlace } from './go'
import { News, useCalm } from './m5r'
import { Bot } from './pages/Bot'
import { Crawl } from './pages/Crawl'
import { Lost } from './pages/Lost'
import { Read } from './pages/Read'
import { Search } from './pages/Search'
import { Settings } from './pages/Settings'
import { Site } from './pages/Site'
import { Stuck } from './pages/Stuck'

function Here({ path }: { path: string }) {
  const [, place, rest] = path.split('/')
  const what = decodeURIComponent(rest ?? '')
  if (path === '/' || place === 'search') return <Search />
  if (place === 'read' && what) return <Read key={what} id={what} />
  if (place === 'site' && what) return <Site key={what} host={what.toLowerCase()} />
  if (place === 'stuck') return <Stuck />
  if (place === 'crawl') return <Crawl />
  if (place === 'settings') return <Settings />
  if (place === 'bot') return <Bot />
  return <Lost />
}

export function App() {
  const { path } = usePlace()
  // The bar of the browser belongs to the page too.
  useEffect(() => {
    const paint = () => {
      const room = document.querySelector<HTMLElement>('[data-room]')
      const colour = room && getComputedStyle(room).getPropertyValue('--room').trim()
      const name = /var\((--[\w-]+)\)/.exec(colour ?? '')?.[1]
      const plain = name ? getComputedStyle(document.documentElement).getPropertyValue(name).trim() : colour || getComputedStyle(document.documentElement).getPropertyValue('--paper').trim()
      if (plain) document.querySelector('meta[name="theme-color"]')?.setAttribute('content', plain)
    }
    paint()
    const watch = new MutationObserver(paint)
    watch.observe(document.getElementById('root')!, { subtree: true, attributes: true, attributeFilter: ['data-room'], childList: false })
    return () => watch.disconnect()
  }, [path])
  return <MotionConfig reducedMotion={useCalm() ? 'always' : 'never'}><Here path={path} /><News /></MotionConfig>
}
