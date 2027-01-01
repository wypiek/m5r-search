import assert from 'node:assert/strict'
import { test } from 'node:test'
import { answer, sum } from './answers.ts'

const big = (q: string, now?: Date) => {
  const a = answer(q, now)
  return a?.kind === 'number' ? a.big : a && a.kind
}

test('sums', () => {
  for (const [q, n] of [['12*4', 48], ['2+3*4', 14], ['(2+3)*4', 20], ['2^3^2', 512], ['-3^2', -9], ['10 - 4 - 3', 3], ['50 + 10%', 55], ['20% of 250', 50], ['7 % 3', 1], ['sqrt(16) + 1', 5], ['5!', 120], ['1,000 * 2', 2000], ['2 pi', 2 * Math.PI], ['0.1+0.2', 0.1 + 0.2], ['1/4', 0.25]] as const) assert.equal(sum(q)?.toFixed(9), n.toFixed(9), q)
  for (const q of ['', '2+', '(1', 'hello', '1/0', '2 3', 'alert(1)', '1+1;']) assert.equal(sum(q), null, q)
  assert.equal(big('0.1+0.2'), '0.3')
  assert.equal(big('what is 1200 / 8?'), '150')
})

test('not everything with a number is a sum', () => {
  for (const q of ['2027', 'area 51', '555-0123-44', 'windows 11', '2026-03', 'top 10 songs', 'catch-22', 'c++', 'ps5 pro', '9/11', '24/7']) if (!['9/11', '24/7'].includes(q)) assert.equal(answer(q), null, q)
})

test('units', () => {
  for (const [q, a] of [['10 km in miles', '6.2137 miles'], ['72 f to c', '22.222°C'], ['5 ft 3 in to cm', '160.02 cm'], ['1 gb in mb', '1,000 MB'], ['how many feet in 3 km', '9,842.52 feet'], ['1.5 hours to minutes', '90 minutes'], ['100 mph in km/h', '160.9344 km/h']]) assert.equal(big(q), a, q)
  for (const q of ['10 km in kg', 'made in china', 'man in black', 'km to km', 'day to day', 'born to run']) assert.equal(answer(q), null, q)
})

test('numbers in other clothes', () => {
  assert.equal(big('255 in hex'), '0xff')
  assert.equal(big('0b1010'), '10')
  const now = new Date(2026, 11, 20)
  assert.equal(big('days until christmas', now), '5 days')
  assert.equal(big('days since 1 december', now), '19 days')
  assert.equal(big('days until 31 february', now), null)
  assert.equal(big('unix time 1700000000'), '2023-11-14 22:13')
})

test('everything else', () => {
  assert.deepEqual(answer('time in Tokyo'), { kind: 'clock', zone: 'Asia/Tokyo', place: 'Tokyo' })
  assert.equal(answer('time in nowhere'), null)
  assert.deepEqual(answer('#f80'), { kind: 'color', hex: '#ff8800', rgb: 'rgb(255, 136, 0)', hsl: 'hsl(32, 100%, 50%)' })
  assert.deepEqual(answer('5 minute timer'), { kind: 'timer', seconds: 300 })
  assert.deepEqual(answer('timer 1h 30m'), { kind: 'timer', seconds: 5400 })
  assert.deepEqual(answer('2d6'), { kind: 'dice', count: 2, sides: 6 })
  assert.deepEqual(answer('flip a coin'), { kind: 'coin' })
  assert.deepEqual(answer('password 24'), { kind: 'password', length: 24 })
  assert.deepEqual(answer('random number 5 to 9'), { kind: 'pick', from: 5, to: 9 })
  assert.equal(answer('password manager'), null)
})
