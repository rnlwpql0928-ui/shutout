import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'

const read=name=>JSON.parse(readFileSync(new URL('../public/'+name,import.meta.url),'utf8'))
const bundle=read('bundle.json'), readings=read('readings.json')
const rules=Object.entries(bundle.trials).flatMap(([nct,trial])=>trial.rules.map(rule=>({nct,rule,reading:readings[nct].rules[rule.id]})))

test('every rule shows what both AIs wrote',()=>{
  assert.deepEqual(rules.filter(r=>!r.reading).map(r=>r.rule.id),[])
})
test('a rule both agreed on was never sent to a third model, and a rule a third model chose was',()=>{
  for (const {rule,reading} of rules) {
    if (rule.settled_by==='both') assert.ok(!reading.split&&reading.a.length&&reading.b.length,rule.id)
    if (rule.settled_by==='third') assert.ok(reading.split,rule.id)
  }
})
test('the third model never speaks of "Reading 1", which a visitor cannot place',()=>{
  for (const {rule,reading} of rules) assert.doesNotMatch(reading?.why??'',/Readings? [12]\b|Flash (and|or) [12]\b|Neon (and|or) [12]\b/i,rule.id)
})
test('the split over one word is told as it happened',()=>{
  const {a,b}=readings.NCT02666664.rules['NCT02666664-17']
  assert.match(a[0][1],/ or /)
  assert.match(b[0][1],/ and /)
})
test('two rules with one formula each show their own readings',()=>{
  const {'NCT02545049-23':one,'NCT02545049-24':other}=readings.NCT02545049.rules
  assert.ok(one.a.length&&!one.b.length)
  assert.ok(!other.a.length&&other.b.length)
})
test('a formula reads as words',async()=>{
  const {plain}=await import('../src/readings.ts')
  assert.equal(plain('systolic_bp>=160 and diastolic_bp>=100'),'systolic bp ≥ 160 and diastolic bp ≥ 100')
  assert.equal(plain('takes("alirocumab", "evolocumab") or ask("Have you used a PCSK9 inhibitor?")'),'takes alirocumab or evolocumab or “Have you used a PCSK9 inhibitor?”')
  assert.equal(plain('not (on_steroid_pills and judge("stable (3 months)"))'),'not (on steroid pills and the investigator decides “stable (3 months)”)')
  for (const {reading} of rules) for (const [,expr] of [...reading.a,...reading.b]) assert.doesNotMatch(plain(expr).replace(/“[^”]*”/g,''),/[_"]|>=|\bask\(|\btakes\(/,expr)
})
