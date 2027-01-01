import assert from 'node:assert/strict'
import { test } from 'node:test'
import { bang } from './elsewhere.ts'

test('straight to somebody else', () => {
  assert.equal(bang('!w rye bread')?.url, 'https://en.wikipedia.org/w/index.php?search=rye%20bread')
  assert.equal(bang('rye !gh')?.name, 'GitHub')
  assert.equal(bang('!w')?.url, 'https://en.wikipedia.org')
  for (const q of ['wow!', 'hello !nothing', 'a!w', '5!']) assert.equal(bang(q), null)
})
