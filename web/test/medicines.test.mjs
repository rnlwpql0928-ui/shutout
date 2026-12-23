import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {classes,readMedicines} from '../src/medicines.ts'

const known=new Set(['aspirin','clopidogrel'])
test('the drug classes are the ones the survey was read with',()=>{
  const rust=readFileSync(new URL('../../crates/shutout/src/survey/drugs.rs',import.meta.url),'utf8')
  const kinds={DIABETES:1,PRESSURE:2,INJECTED_DIABETES:4,0:0}
  const rows=[...rust.slice(rust.indexOf('const CLASSES'),rust.indexOf('];')).matchAll(/\("([^"]*)", (\w+), "([^"]+)"\)/g)]
    .map(m=>[m[1],kinds[m[2]],m[3].toLowerCase()])
  assert.equal(rows.length,classes.length)
  assert.deepEqual(rows,classes)
})
test('a typed list answers the questions about medicines',()=>{
  const {facts,strangers}=readMedicines(['Metformin 500 mg','Lipitor','lisinopril'],known)
  assert.deepEqual(strangers,[])
  assert.equal(facts.on_any_diabetes_drug,1)
  assert.equal(facts.on_metformin,1)
  assert.equal(facts.on_statin,1)
  assert.equal(facts.on_ace_or_arb,1)
  assert.equal(facts.on_insulin,0)
  assert.equal(facts.diabetes_pill_kinds,1)
  assert.equal(facts.blood_pressure_drug_kinds,1)
  assert.equal(facts.prescription_count,3)
})
test('a name nobody knows never becomes a no',()=>{
  const {facts,strangers}=readMedicines(['metformin','blorptinib'],known)
  assert.deepEqual(strangers,['blorptinib'])
  assert.equal(facts.on_metformin,1)
  assert.ok(!('on_statin' in facts))
  assert.ok(!('diabetes_pill_kinds' in facts))
})
test('spironolactone is a water pill too, and a pair on one box counts twice',()=>{
  const one=readMedicines(['Aldactone'],known).facts, two=readMedicines(['Hyzaar'],known).facts
  assert.equal(one.on_diuretic,1)
  assert.equal(two.blood_pressure_drug_kinds,2)
})
