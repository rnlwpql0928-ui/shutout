import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'

const read=name=>JSON.parse(readFileSync(new URL('../public/'+name,import.meta.url),'utf8'))
const bundle=read('bundle.json'), gaps=read('gaps.json')
const near=(a,b)=>assert.ok(Math.abs(a-b)<1e-9,a+' is not '+b)

test('women and men together are the people and the share of the atlas',()=>{
  for (const use of bundle.uses) {
    const {bands}=gaps.uses[use.id].sex, whole=use.counts.everywhere
    assert.equal(bands.reduce((n,b)=>n+b.n,0),whole.n,use.id)
    near(bands.reduce((n,b)=>n+b.people*b.shut_everywhere_who,0)/whole.people,whole.shut_everywhere_who)
  }
})
test('a gap is the difference of the two shares, inside its own range',()=>{
  for (const [use,axes] of Object.entries(gaps.uses)) for (const {bands,gaps:list} of Object.values(axes)) for (const gap of list) {
    const share=name=>bands.find(b=>b.band===name).shut_everywhere_who
    near(gap.by,share(gap.band)-share(gap.against))
    assert.ok(gap.low<=gap.by&&gap.by<=gap.high,use)
    assert.equal(gap.clear,gap.low>0||gap.high<0,use)
  }
})
test('the headline counts what the list shows',()=>{
  for (const [axis,tallies] of Object.entries(gaps.summary)) for (const tally of tallies) {
    const list=Object.values(gaps.uses).map(u=>u[axis].gaps.find(g=>g.band===tally.band)).filter(Boolean)
    assert.equal(list.length,tally.of)
    assert.equal(list.filter(g=>g.by>0).length,tally.higher)
    assert.equal(list.filter(g=>g.low>0).length,tally.clearly_higher)
    assert.equal(list.filter(g=>g.high<0).length,tally.clearly_lower)
  }
})
test('the rule that parts two groups is a rule of that use, about who people are',()=>{
  for (const [id,axes] of Object.entries(gaps.uses)) for (const {gaps:list} of Object.values(axes)) for (const {door} of list) if (door) {
    assert.ok(bundle.uses.find(u=>u.id===id).trials.includes(door.nct))
    assert.equal(bundle.trials[door.nct].rules.find(r=>r.id===door.rule_id).kind,'who')
  }
})
// The page says "No rule asks about race".
test('no rule names a race',()=>{
  for (const [nct,trial] of Object.entries(bundle.trials)) for (const rule of trial.rules) {
    const words=[rule.label,rule.expr,...rule.quotes.map(q=>q.text)].join(' ').replace(/Chinese medicine/g,'')
    assert.doesNotMatch(words,/\brac(e|ial)\b|ethnic|asian|japanese|chinese|african|hispanic|latino|caucasian|\bblack\b/i,nct+' '+rule.id)
  }
})
