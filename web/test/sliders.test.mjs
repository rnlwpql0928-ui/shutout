// Every limit a visitor can move must be able to stand exactly where the protocol put it.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { createEngine } from '../src/engine.ts'
import { rangeFor } from '../src/whatif.ts'

const read = (name) => readFileSync(new URL('../public/' + name, import.meta.url), 'utf8')
const onTheScale = ({ min, max, step }, value) =>
  value >= min && value <= max && Math.abs((value - min) / step - Math.round((value - min) / step)) < 1e-6

test('odd limits are on the scale', () => {
  for (const [fact, value] of [['a1c', 5.7], ['a1c', 6.4], ['bmi', 18.5], ['bmi', 27.5], ['triglycerides', 135], ['platelets', 75], ['unknown_fact', 12.5], ['egfr', 7]])
    assert.ok(onTheScale(rangeFor(fact, value), value), fact + ' ' + value)
})
test('a round limit keeps the wide steps', () => assert.equal(rangeFor('age', 45).step, 1))
test('every limit of every trial is on the scale', async () => {
  const { engine } = await createEngine(read('bundle.json'), read('people.json'))
  let n = 0
  for (const [nct, trial] of Object.entries(JSON.parse(read('bundle.json')).trials)) {
    if (trial.status === 'unread') continue
    for (const limit of engine.limits(nct)) { n++; assert.ok(onTheScale(rangeFor(limit.fact, limit.value), limit.value), nct + ' ' + JSON.stringify(limit)) }
  }
  assert.ok(n > 100, 'only ' + n + ' limits')
})
