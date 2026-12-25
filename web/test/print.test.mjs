// The page for the doctor is printed on white paper. With background graphics on, a browser fills the page margins
// with the canvas of the colour scheme, which no background of the page covers: in a dark scheme they come out black.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (name) => readFileSync(new URL('../src/' + name, import.meta.url), 'utf8')
// In the order the browser gets them: style.css pulls in pages.css first, so its own plain rules win over those of pages.css.
const css = read('style.css').replace("@import './pages.css';", () => read('pages.css')).replace(/\/\*[\s\S]*?\*\//g, '')

const rootScheme = (medium) => {
  const open = []
  let won = { value: 'normal', important: false }
  for (const [token, block, declaration] of css.matchAll(/([^{};]+)\{|\}|([^{};]+)/g)) {
    if (block) { open.push(block.trim()); continue }
    if (token === '}') { open.pop(); continue }
    const [, value, important] = declaration.match(/^\s*color-scheme\s*:\s*([\w ]+?)\s*(!\s*important)?\s*$/) ?? []
    if (!value || !open.at(-1).split(',').some((s) => s.trim() === ':root')) continue
    if (!open.slice(0, -1).every((at) => at === '@media ' + medium)) continue
    if (important || !won.important) won = { value, important: Boolean(important) }
  }
  assert.equal(open.length, 0, 'the braces of the style sheets do not match')
  return won.value
}

test('the site is dark on the screen and light on paper', () => {
  assert.ok(css.includes('@media print'), 'pages.css was not read into style.css')
  assert.equal(rootScheme('screen'), 'dark')
  assert.equal(rootScheme('print'), 'light')
})
