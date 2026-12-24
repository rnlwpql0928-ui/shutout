import test from 'node:test'
import assert from 'node:assert/strict'
import {walkers} from '../src/story.ts'

// 1,000 people of equal weight. Of every ten, three are stopped by a rule about who they are, three by one about their illness, four by none.
const rules=[{kind:'who'},{kind:'stage'}]
const people={weight:Array(1000).fill(1),facts:{}}
const crowd=share=>({n:1000,people:1000,shut_who:share,shut_any:.6,doors:[],members:[...Array(1000).keys()],
  first_shut:[...Array(1000).keys()].map(i=>i%10<3?0:i%10<6?1:-1)})

test('the opening picture has as many red figures as the count says',()=>{
  const all=walkers(crowd(.5),people,rules), red=all.filter(w=>w.out)
  assert.equal(red.length,all.length/2)
  assert.ok(red.every(w=>w.stop>=0),'nobody who got past every rule is red')
})
test('near and far, the road shows the same share of red',()=>{
  // Figures with a depth up to .27 are too far off to be drawn when the page opens.
  const all=walkers(crowd(.5),people,rules)
  for (const [from,to] of [[.27,.5],[.5,.75],[.75,1]]) {
    const some=all.filter(w=>w.depth>from&&w.depth<=to), share=some.filter(w=>w.out).length/some.length
    assert.ok(Math.abs(share-.5)<.05,`${from} to ${to}: ${share}`)
  }
})
test('the crowd parts at the share, red on the left',()=>{
  for (const w of walkers(crowd(.5),people,rules)) assert.ok(w.out?w.side<=0:w.side>=0)
})
test('with too few people for a share nobody is red',()=>{
  assert.equal(walkers(crowd(null),people,rules).filter(w=>w.out).length,0)
})
