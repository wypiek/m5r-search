/** What can be answered here and now, in the browser, without looking anywhere. Nobody else hears about it. */
export type Answer =
  | { kind: 'number'; big: string; small: string; copy: string }
  | { kind: 'color'; hex: string; rgb: string; hsl: string }
  | { kind: 'clock'; zone: string; place: string }
  | { kind: 'timer'; seconds: number }
  | { kind: 'dice'; count: number; sides: number }
  | { kind: 'coin' }
  | { kind: 'password'; length: number }
  | { kind: 'pick'; from: number; to: number }

// ── Sums ──────────────────────────────────────────────────────────────────────────────────────────

const FUNCTIONS: Record<string, (x: number) => number> = { sqrt: Math.sqrt, cbrt: Math.cbrt, sin: Math.sin, cos: Math.cos, tan: Math.tan, ln: Math.log, log: Math.log10, abs: Math.abs, round: Math.round, floor: Math.floor, ceil: Math.ceil }
const NAMES: Record<string, number> = { pi: Math.PI, π: Math.PI, e: Math.E, tau: Math.PI * 2 }

/** A sum, or null when it is not one. Reads it itself: nothing typed is ever run. */
export function sum(text: string): number | null {
  const s = text.toLowerCase().replace(/[×·]/g, '*').replace(/÷/g, '/').replace(/[−–]/g, '-').replace(/\*\*/g, '^').replace(/(\d)[, _](?=\d{3}(\D|$))/g, '$1').replace(/\bof\b/g, '*').replace(/\s+/g, ' ').trim()
  let i = 0
  const skip = () => { while (s[i] === ' ') i++ }
  const eat = (c: string) => (skip(), s[i] === c ? (i++, true) : false)
  // `percent` says that the last thing read was one, so that 50 + 10% is 55.
  let percent = false
  const no = (): never => { throw 0 }
  function one(): number {
    skip()
    if (eat('-')) return -power()
    if (eat('+')) return power()
    let value: number
    if (eat('(')) {
      value = add()
      if (!eat(')')) no()
    } else {
      const rest = s.slice(i)
      const n = /^(0x[\da-f]+|0b[01]+|\d+(\.\d*)?(e[+-]?\d+)?|\.\d+)/.exec(rest)
      const w = /^[a-zπ]+/.exec(rest)
      if (n) {
        i += n[0].length
        value = Number(n[0])
      } else if (w && w[0] in FUNCTIONS) {
        i += w[0].length
        value = FUNCTIONS[w[0]](one())
      } else if (w && w[0] in NAMES) {
        i += w[0].length
        value = NAMES[w[0]]
      } else return no()
    }
    if (eat('!')) {
      if (value < 0 || value > 170 || value % 1) no()
      let f = 1
      for (let k = 2; k <= value; k++) f *= k
      value = f
    }
    percent = false
    if (eat('%')) {
      skip()
      // 7 % 3 is what is left over, 7% is a part of a hundred.
      if (/[\d(.a-zπ]/.test(s[i] ?? '')) i--
      else (percent = true), (value /= 100)
      if (!percent) while (s[i] !== '%') i--
    }
    return value
  }
  function power(): number {
    const base = one()
    return eat('^') ? base ** power() : base
  }
  function times(): number {
    let v = power()
    for (;;) {
      if (eat('*')) v *= power()
      else if (eat('/')) v /= power()
      else if (eat('%')) v %= power()
      else if ((skip(), s[i] === '(' || /[a-zπ]/.test(s[i] ?? ''))) v *= power()
      else return v
    }
  }
  function add(): number {
    let v = times()
    for (;;) {
      const sign = eat('+') ? 1 : eat('-') ? -1 : 0
      if (!sign) return v
      const before = percent
      percent = false
      const next = times()
      v += sign * (percent && !before ? v * next : next)
      percent = false
    }
  }
  try {
    const value = add()
    skip()
    return i === s.length && Number.isFinite(value) ? value : null
  } catch {
    return null
  }
}

/** 0.1 + 0.2 is 0.3 to everybody but a computer. */
export const show = (n: number) => {
  const size = Math.abs(n)
  if (size !== 0 && (size >= 1e15 || size < 1e-6)) return n.toExponential(6).replace(/\.?0+e/, 'e').replace('e+', ' × 10^').replace('e-', ' × 10^-')
  return Number(n.toPrecision(12)).toLocaleString('en', { maximumFractionDigits: size >= 1000 ? 2 : size >= 1 ? 6 : 9 })
}

// ── Units ─────────────────────────────────────────────────────────────────────────────────────────

type Unit = { of: string; is: number; name: string }
const units = new Map<string, Unit>()
const measure = (of: string, all: string) => {
  for (const line of all.split(';')) {
    const [names, is] = line.split('=')
    const words = names.trim().split(' ')
    for (const w of words) units.set(w.replace('_', ' '), { of, is: Number(is), name: words[0].replace('_', ' ') })
  }
}
measure('length', 'km kilometer kilometers kilometre kilometres=1000;m meter meters metre metres=1;cm centimeter centimeters centimetre centimetres=.01;mm millimeter millimeters millimetre millimetres=.001;µm um micron microns=1e-6;nm nanometer nanometers=1e-9;miles mile mi=1609.344;yards yard yd=.9144;feet foot ft=.3048;inches inch in "=.0254;nautical_miles nautical_mile nmi=1852;light_years light_year ly=9.4607304725808e15')
measure('weight', 'kg kilo kilos kilogram kilograms=1;g gram grams=.001;mg milligram milligrams=1e-6;tonnes tonne t=1000;pounds pound lb lbs=.45359237;ounces ounce oz=.028349523125;stone st=6.35029318')
measure('volume', 'l liter liters litre litres=1;ml milliliter milliliters millilitre millilitres=.001;cl=.01;dl=.1;gallons gallon gal=3.785411784;quarts quart qt=.946352946;pints pint pt=.473176473;cups cup=.2365882365;tbsp tablespoon tablespoons=.01478676478125;tsp teaspoon teaspoons=.00492892159375;fl_oz=.0295735295625')
measure('speed', 'km/h kmh kph=.277777777777778;m/s=1;mph=.44704;knots knot kn=.514444444444444;ft/s=.3048')
measure('area', 'm² m2 sqm=1;km² km2=1e6;ha hectare hectares=1e4;acres acre=4046.8564224;ft² ft2 sqft=.09290304')
measure('time', 'seconds second sec secs s=1;minutes minute min mins=60;hours hour h hrs hr=3600;days day=86400;weeks week=604800;months month=2629746;years year=31556952;ms millisecond milliseconds=.001')
measure('data', 'bytes byte b=1;kb=1e3;mb=1e6;gb=1e9;tb=1e12;pb=1e15;kib=1024;mib=1048576;gib=1073741824;tib=1099511627776;bits bit=.125;kbit=125;mbit=125000;gbit=125000000')
measure('temperature', '°C c celsius °c=1;°F f fahrenheit °f=2;K kelvin k=3')
const LOUD = new Set(['kb', 'mb', 'gb', 'tb', 'pb', 'kib', 'mib', 'gib', 'tib'])
const naming = (u: Unit) => (LOUD.has(u.name) ? u.name.toUpperCase().replace('IB', 'iB') : u.name)

const toKelvin = (n: number, u: string) => (u === '°C' ? n + 273.15 : u === '°F' ? ((n - 32) * 5) / 9 + 273.15 : n)
const fromKelvin = (n: number, u: string) => (u === '°C' ? n - 273.15 : u === '°F' ? ((n - 273.15) * 9) / 5 + 32 : n)

function convert(q: string): Answer | null {
  const m = /^(?:convert |how (?:many|much) )?(.+) (?:in|to|as|=) (?:an? )?(.+?)\??$/.exec(q)
  if (!m) return null
  // “how many feet in 3 km” is the other way round.
  const turned = /^how many (.+?) (?:are |is )?(?:in|are in) (?:an? )?(.+?)\??$/.exec(q)
  const [amount, target] = turned ? [turned[2], turned[1]] : [m[1], m[2]]
  const parts = [...amount.matchAll(/(-?[\d.,]+(?:e-?\d+)?)? ?([a-zµ°²"/]+[2²]?(?: (?:miles?|years?|oz))?)/g)]
  const to = units.get(target.trim())
  if (!to || !parts.length || parts.map((p) => p[0]).join('').replace(/\s/g, '') !== amount.replace(/\s/g, '')) return null
  let total = 0
  let first: Unit | undefined
  for (const [, n, name] of parts) {
    const from = units.get(name.trim())
    const value = n ? Number(n.replace(/,/g, '')) : 1
    if (!from || from.of !== to.of || Number.isNaN(value)) return null
    first ??= from
    total += to.of === 'temperature' ? toKelvin(value, from.name) : value * from.is
  }
  const out = to.of === 'temperature' ? fromKelvin(total, to.name) : total / to.is
  if (first === to) return null
  const big = Number(out.toPrecision(Math.abs(out) >= 100 ? 7 : 5))
  const gap = to.name.startsWith('°') ? '' : ' '
  return { kind: 'number', big: `${show(big)}${gap}${naming(to)}`, small: amount.trim(), copy: String(big) }
}

// ── Other numbers ─────────────────────────────────────────────────────────────────────────────────

function bases(q: string): Answer | null {
  const m = /^(0x[\da-f]+|0b[01]+|0o[0-7]+|\d+)(?: (?:in|to|as) (hex|hexadecimal|binary|octal|decimal))?$/.exec(q)
  if (!m || (!m[2] && !/^0[xbo]/.test(m[1]))) return null
  const n = Number(m[1])
  if (!Number.isSafeInteger(n)) return null
  const to = m[2]?.[0] ?? 'd'
  const big = to === 'h' ? `0x${n.toString(16)}` : to === 'b' ? `0b${n.toString(2)}` : to === 'o' ? `0o${n.toString(8)}` : show(n)
  return { kind: 'number', big, small: m[1], copy: to === 'd' ? String(n) : big }
}

const DAYS: Record<string, [number, number]> = { christmas: [12, 25], 'new year': [1, 1], "new year's": [1, 1], halloween: [10, 31], "valentine's day": [2, 14], 'valentines day': [2, 14] }
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec']

/** A day somebody typed. Without a year it is the next one, or the last one for `since`. */
export function day(text: string, now: Date, since: boolean): Date | null {
  const t = text.toLowerCase().replace(/[,.]/g, ' ').replace(/(\d)(st|nd|rd|th)\b/g, '$1').replace(/\s+/g, ' ').trim()
  let y: number | undefined, m: number | undefined, d: number | undefined
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(t)
  const named = /^(\d{1,2}) ([a-z]{3,})(?: (\d{4}))?$/.exec(t) ?? /^([a-z]{3,}) (\d{1,2})(?: (\d{4}))?$/.exec(t)
  if (iso) [y, m, d] = iso.slice(1).map(Number)
  else if (named) {
    const [a, b] = /^\d/.test(named[1]) ? [named[1], named[2]] : [named[2], named[1]]
    m = MONTHS.indexOf(b.slice(0, 3)) + 1
    d = Number(a)
    if (named[3]) y = Number(named[3])
  } else if (DAYS[t]) [m, d] = DAYS[t]
  if (!m || !d || d > 31) return null
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())
  const year = y ?? now.getFullYear()
  let out = new Date(Date.UTC(year, m - 1, d))
  if (out.getUTCDate() !== d) return null
  if (y === undefined && !since && out.getTime() < today) out = new Date(Date.UTC(year + 1, m - 1, d))
  if (y === undefined && since && out.getTime() > today) out = new Date(Date.UTC(year - 1, m - 1, d))
  return out
}

function days(q: string, now: Date): Answer | null {
  const m = /^(?:how many )?days (until|till|to|since|from) (.+?)\??$/.exec(q) ?? /^(?:how long )(until|till|since) (.+?)\??$/.exec(q)
  if (!m) return null
  const since = m[1] === 'since' || m[1] === 'from'
  const that = day(m[2], now, since)
  if (!that) return null
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())
  const n = Math.round((that.getTime() - today) / 86_400_000) * (since ? -1 : 1)
  const on = that.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' })
  return { kind: 'number', big: n === 0 ? 'Today' : `${show(n)} ${Math.abs(n) === 1 ? 'day' : 'days'}`, small: `${since ? 'since' : 'until'} ${on}`, copy: String(n) }
}

function moment(q: string): Answer | null {
  const m = /^(?:unix|epoch|timestamp)(?: time)? (\d{9,13})$/.exec(q)
  if (!m) return null
  const at = new Date(Number(m[1]) * (m[1].length > 11 ? 1 : 1000))
  const big = at.toISOString().slice(0, 16).replace('T', ' ')
  return { kind: 'number', big, small: `${m[1]}, in UTC`, copy: at.toISOString() }
}

// ── Places ────────────────────────────────────────────────────────────────────────────────────────

const PLACES: Record<string, string> = {
  'san francisco': 'America/Los_Angeles', seattle: 'America/Los_Angeles', california: 'America/Los_Angeles', 'las vegas': 'America/Los_Angeles', boston: 'America/New_York', washington: 'America/New_York', miami: 'America/New_York', atlanta: 'America/New_York',
  houston: 'America/Chicago', dallas: 'America/Chicago', austin: 'America/Chicago', montreal: 'America/Toronto', rio: 'America/Sao_Paulo', 'rio de janeiro': 'America/Sao_Paulo', munich: 'Europe/Berlin', hamburg: 'Europe/Berlin', cologne: 'Europe/Berlin', frankfurt: 'Europe/Berlin', germany: 'Europe/Berlin',
  milan: 'Europe/Rome', italy: 'Europe/Rome', barcelona: 'Europe/Madrid', spain: 'Europe/Madrid', france: 'Europe/Paris', lyon: 'Europe/Paris', uk: 'Europe/London', england: 'Europe/London', scotland: 'Europe/London', edinburgh: 'Europe/London', manchester: 'Europe/London', ireland: 'Europe/Dublin', netherlands: 'Europe/Amsterdam', rotterdam: 'Europe/Amsterdam', poland: 'Europe/Warsaw', krakow: 'Europe/Warsaw', sweden: 'Europe/Stockholm', norway: 'Europe/Oslo', finland: 'Europe/Helsinki', denmark: 'Europe/Copenhagen', switzerland: 'Europe/Zurich', geneva: 'Europe/Zurich', austria: 'Europe/Vienna', portugal: 'Europe/Lisbon', greece: 'Europe/Athens', turkey: 'Europe/Istanbul', ukraine: 'Europe/Kyiv', kyiv: 'Europe/Kyiv',
  india: 'Asia/Kolkata', delhi: 'Asia/Kolkata', 'new delhi': 'Asia/Kolkata', mumbai: 'Asia/Kolkata', bangalore: 'Asia/Kolkata', china: 'Asia/Shanghai', beijing: 'Asia/Shanghai', shenzhen: 'Asia/Shanghai', japan: 'Asia/Tokyo', osaka: 'Asia/Tokyo', korea: 'Asia/Seoul', 'south korea': 'Asia/Seoul', vietnam: 'Asia/Ho_Chi_Minh', hanoi: 'Asia/Ho_Chi_Minh', thailand: 'Asia/Bangkok', bali: 'Asia/Makassar', 'abu dhabi': 'Asia/Dubai', israel: 'Asia/Jerusalem', 'tel aviv': 'Asia/Jerusalem', egypt: 'Africa/Cairo', nigeria: 'Africa/Lagos', kenya: 'Africa/Nairobi', 'cape town': 'Africa/Johannesburg', 'south africa': 'Africa/Johannesburg', canberra: 'Australia/Sydney', 'new zealand': 'Pacific/Auckland', wellington: 'Pacific/Auckland', hawaii: 'Pacific/Honolulu', utc: 'UTC', gmt: 'UTC',
}
let zones: Map<string, string> | undefined
function zoneOf(place: string) {
  if (!zones) {
    zones = new Map()
    for (const z of Intl.supportedValuesOf('timeZone')) zones.set(z.split('/').pop()!.replaceAll('_', ' ').toLowerCase(), z)
  }
  return PLACES[place] ?? zones.get(place)
}
const proper = (t: string) => (t.length <= 3 ? t.toUpperCase() : t.replace(/(^|[ -])\p{L}/gu, (c) => c.toUpperCase()))

function clock(q: string): Answer | null {
  const m = /^(?:what(?:'s| is)? (?:the )?)?(?:current )?time (?:is it )?(?:now )?in (.+?)\??$/.exec(q) ?? /^(.+?) time(?: now)?$/.exec(q)
  const zone = m && zoneOf(m[1].trim())
  return zone ? { kind: 'clock', zone, place: proper(m[1].trim()) } : null
}

// ── Colours ───────────────────────────────────────────────────────────────────────────────────────

export function hsl(r: number, g: number, b: number): [number, number, number] {
  const [R, G, B] = [r / 255, g / 255, b / 255]
  const hi = Math.max(R, G, B)
  const wide = hi - Math.min(R, G, B)
  const l = hi - wide / 2
  const h = !wide ? 0 : hi === R ? ((G - B) / wide) % 6 : hi === G ? (B - R) / wide + 2 : (R - G) / wide + 4
  return [Math.round((h * 60 + 360) % 360), Math.round(wide ? (wide / (1 - Math.abs(2 * l - 1))) * 100 : 0), Math.round(l * 100)]
}
function colour(q: string): Answer | null {
  let rgb: number[] | undefined
  const hex = /^#([\da-f]{3}|[\da-f]{6})$/.exec(q)
  const fn = /^rgb\(? ?(\d{1,3})[, ]+(\d{1,3})[, ]+(\d{1,3}) ?\)?$/.exec(q)
  if (hex) {
    const h = hex[1].length === 3 ? [...hex[1]].map((c) => c + c).join('') : hex[1]
    rgb = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16))
  } else if (fn) rgb = fn.slice(1).map(Number)
  if (!rgb || rgb.some((n) => n > 255)) return null
  const [h, s, l] = hsl(rgb[0], rgb[1], rgb[2])
  return { kind: 'color', hex: `#${rgb.map((n) => n.toString(16).padStart(2, '0')).join('')}`, rgb: `rgb(${rgb.join(', ')})`, hsl: `hsl(${h}, ${s}%, ${l}%)` }
}

// ── Things to do ──────────────────────────────────────────────────────────────────────────────────

const LONG: Record<string, number> = { s: 1, sec: 1, second: 1, m: 60, min: 60, minute: 60, h: 3600, hr: 3600, hour: 3600 }
function timer(q: string): Answer | null {
  const rest = /^(?:set )?(?:an? )?timer(?: (?:for|of))? (.+)$/.exec(q)?.[1] ?? /^(?:set )?(?:an? )?(.+?) timer$/.exec(q)?.[1]
  if (!rest && q !== 'timer') return null
  if (!rest) return { kind: 'timer', seconds: 300 }
  const parts = [...rest.replace(/-/g, ' ').matchAll(/(\d+(?:\.\d+)?) ?(seconds?|secs?|minutes?|mins?|hours?|hrs?|s|m|h)\b/g)]
  const seconds = Math.round(parts.reduce((all, [, n, u]) => all + Number(n) * (LONG[u.replace(/(.)s$/, '$1')] ?? 0), 0))
  return seconds > 0 && seconds <= 86_400 ? { kind: 'timer', seconds } : null
}
function play(q: string): Answer | null {
  if (/^(flip|toss|throw)( a)? coin$|^coin (flip|toss)$|^heads or tails\??$/.test(q)) return { kind: 'coin' }
  const roll = /^(?:roll )?(\d{0,2})d(\d{1,4})$/.exec(q)
  if (roll) {
    const [count, sides] = [Number(roll[1] || 1), Number(roll[2])]
    return count >= 1 && count <= 12 && sides >= 2 ? { kind: 'dice', count, sides } : null
  }
  const dice = /^(?:roll|throw) (?:a |an |some |the )?(\d{1,2}|two|three)? ?(?:dice|die)$/.exec(q) ?? /^dice(?: roll)?$/.exec(q)
  if (dice) return { kind: 'dice', count: Math.min(12, Math.max(1, { two: 2, three: 3 }[dice[1]] ?? Number(dice[1] ?? 1))), sides: 6 }
  const pick = /^(?:random number|pick a number)(?: (?:between|from))? (-?\d{1,9}) ?(?:and|to|-) ?(-?\d{1,9})$/.exec(q) ?? (/^(random number|pick a number)$/.test(q) ? ['', '1', '100'] : null)
  if (pick && Number(pick[1]) < Number(pick[2])) return { kind: 'pick', from: Number(pick[1]), to: Number(pick[2]) }
  const word = /^(?:generate (?:a )?|new |random |strong )?password(?: (\d{1,3}))?(?: characters| letters)?$/.exec(q)
  if (word) return { kind: 'password', length: Math.min(128, Math.max(8, Number(word[1] ?? 20))) }
  return null
}

export function answer(query: string, now = new Date()): Answer | null {
  const q = query.trim().toLowerCase().replace(/\s+/g, ' ').replace(/=$/, '').trim()
  if (!q || q.length > 120) return null
  const found = colour(q) ?? bases(q) ?? days(q, now) ?? moment(q) ?? clock(q) ?? timer(q) ?? play(q) ?? convert(q)
  if (found) return found
  const plain = q.replace(/^(what is|what's|calculate|how much is) /, '').replace(/\?$/, '')
  // A lone number, a date or a phone number is not a sum.
  if (!/\d/.test(plain) || !/[-+*/^%×÷!(]|\bof\b|sqrt|sin|cos|tan|ln|log|π|\bpi\b/.test(plain) || /^\+?\d+([-/ ]\d+)+$/.test(plain) && !/^\d+ ?[-/] ?\d+$/.test(plain) || /^\d{4}[-/]\d{1,2}$/.test(plain)) return null
  const value = sum(plain)
  return value === null ? null : { kind: 'number', big: show(value), small: plain.replace(/\*/g, '×').replace(/ ?\/ ?/g, ' ÷ '), copy: String(Number(value.toPrecision(12))) }
}
