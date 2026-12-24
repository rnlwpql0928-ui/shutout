import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {floor,summary} from '../summary.mjs'

const readme=readFileSync(new URL('../../README.md',import.meta.url),'utf8')

test('without a program the page still gives every use, with the numbers of the README',()=>{
  const rows=[...summary().matchAll(/<th scope="row">([^<]*)<\/th><td>([^<]*)<\/td><td>([^<]*)<\/td>/g)].map(m=>m.slice(1).join(' | '))
  const table=[...readme.matchAll(/^\| \*\*(.+?)\*\*, (.+?) \| [\d,]+ \| (.+?) \| \d+ \| \*\*at least (.+?)\*\* \|/gm)].map(m=>[m[1]+', '+m[2],m[3],m[4]].join(' | '))
  assert.equal(rows.length,21)
  assert.deepEqual([...rows].sort(),[...table].sort())
})
test('without a program the page still walks one trial and owns up to the tests it failed',()=>{
  const read=name=>JSON.parse(readFileSync(new URL('../public/'+name,import.meta.url),'utf8'))
  const text=summary().replace(/<[^>]+>/g,''), use=read('bundle.json').uses.find(u=>u.id==='wegovy-heart')
  const first=use.counts.trials[use.trials[0]].doors.map(d=>d.n_first).filter(Boolean)
  assert.deepEqual([...text.matchAll(/^Door \d+\. .+?\. (\d+) (?:person|people)\. /gm)].map(m=>Number(m[1])),first)
  for (const t of read('proof.json').tests) {
    const line=text.split('\n').find(l=>l.startsWith(t.title))
    assert.ok(line,t.title)
    assert.ok(line.includes((t.verdict==='not passed'?' Not passed. ':t.verdict==='passed'?' Passed. ':' Reported. ')+t.mark),line)
  }
})
test('a share is cut, never rounded up',()=>{
  assert.equal(floor(.5479),'54%')
  assert.equal(floor(.0589),'5.8%')
})
