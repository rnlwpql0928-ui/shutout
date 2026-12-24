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
test('a share is cut, never rounded up',()=>{
  assert.equal(floor(.5479),'54%')
  assert.equal(floor(.0589),'5.8%')
})
