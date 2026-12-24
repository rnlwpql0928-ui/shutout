import test from 'node:test'
import assert from 'node:assert/strict'
import {walkers} from '../src/story.ts'

// 100 people of equal weight: 30 stopped by a rule about who they are, 30 by one about their illness, 40 by none.
const rules=[{kind:'who'},{kind:'stage'}]
const people={weight:Array(100).fill(1),facts:{}}
const crowd=share=>({n:100,people:100,shut_who:share,shut_any:.6,doors:[],members:[...Array(100).keys()],
  first_shut:[...Array(100).keys()].map(i=>i<30?0:i<60?1:-1)})

test('the opening picture has as many red figures as the count says',()=>{
  const all=walkers(crowd(.5),people,rules), red=all.filter(w=>w.out)
  assert.equal(red.length,all.length/2)
  assert.ok(red.every(w=>w.stop>=0),'nobody who got past every rule is red')
})
test('the crowd parts at the share, red on the left',()=>{
  for (const w of walkers(crowd(.5),people,rules)) assert.ok(w.out?w.side<=0:w.side>=0)
})
test('with too few people for a share nobody is red',()=>{
  assert.equal(walkers(crowd(null),people,rules).filter(w=>w.out).length,0)
})
