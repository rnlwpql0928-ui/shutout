// What each AI wrote for every rule, next to what became of it.
// node tools/readings.mjs : reads data/readings, data/settle and web/public/bundle.json, writes web/public/readings.json
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const json = (path) => JSON.parse(readFileSync(root + path, 'utf8'))
const names = { 'gemini-4-neon': 'Gemini 4 Neon', 'deepseek-1214': 'DeepSeek V4.1 Flash', 'gpt-oss-120b': 'gpt-oss 120B' }
// An answer may come wrapped in a code fence, or be broken; a broken one settles nothing.
const reply = (path) => { const text = readFileSync(root + path, 'utf8'); try { return JSON.parse(text.slice(text.indexOf('{'), text.lastIndexOf('}') + 1)) } catch { return {} } }
const tight = (text) => text.replace(/\s+/g, '')
// Each rule as ["admit" or "refuse", formula].
const wrote = (rules) => rules.map((rule) => [rule?.side, rule?.expr])

const bundle = json('web/public/bundle.json')
const out = {}, lost = [], count = { both: 0, third: 0, page: 0, open: 0 }
for (const [nct, trial] of Object.entries(bundle.trials)) {
  if (!trial.rules?.length) continue
  const plan = json(`data/settle/${nct}/plan.json`)
  const reader = [plan.a, plan.b].map((id) => names[id] ?? id)
  const second = json(`data/readings/${nct}.${plan.b}.json`).rules
  const first = json(`data/readings/${nct}.${plan.a}.json`).rules
  // Every item the two readers wrote, with the rules it ended as.
  const items = plan.agreed.map((item) => ({ a: wrote([first[item.a_index]]), b: wrote([second[item.b_index]]), ends: [item.rule] }))
  for (const item of plan.disputed) {
    const file = `data/settle/${nct}/${item.nn}.answer.json`
    const answer = existsSync(root + file) ? reply(file) : {}
    // The third reader saw the two as "Reading 1" and "Reading 2", in an order that changed. Give them their names back.
    const prompt = readFileSync(`${root}data/settle/${nct}/${item.nn}.prompt.txt`, 'utf8')
    const shown = prompt.slice(prompt.lastIndexOf('\nREADING 1'), prompt.lastIndexOf('\nREADING 2'))
    const has = (rules) => rules.length > 0 && rules.every((rule) => shown.includes(JSON.stringify(rule.expr)))
    const order = has(item.a) && !has(item.b) ? [0, 1] : has(item.b) && !has(item.a) ? [1, 0] : item.a.length === 0 && shown.trim().length < 60 ? [0, 1] : item.b.length === 0 && shown.trim().length < 60 ? [1, 0] : null
    const say = (answer.why ?? answer.open ?? '')
      .replace(/\bReadings? ([12]) (and|or|&) (?:Reading )?([12])\b/gi, (all, m, word, n) => order ? `${reader[order[m - 1]]} ${word} ${reader[order[n - 1]]}` : all)
      .replace(/\bReading ([12])\b/gi, (all, n) => order ? reader[order[n - 1]] : all)
    items.push({ a: wrote(item.a), b: wrote(item.b), why: /\bReadings? [12]\b/i.test(say) ? '' : say, ends: answer.rules ?? [], either: [...item.a, ...item.b], split: true, stuck: Boolean(answer.open) })
  }
  const rows = {}
  for (const rule of trial.rules) {
    const was = rule.corrected?.from ?? rule.expr
    const fits = (end) => typeof end?.expr === 'string' && tight(end.expr) === tight(was) && end.side === rule.side
    const among = items.filter((item) => rule.settled_by === 'both' ? !item.split : rule.settled_by === 'page' || item.split)
    // First what the third reader said. If that failed our checks, the rule stands as one of the two wrote it.
    // Two rules of a trial can have the same formula, so the one with this rule's own number and name comes before any other.
    const own = (end) => fits(end) && end.item === rule.item && end.label === rule.label
    const item = among.find((item) => item.ends.some(own)) ?? among.find((item) => item.either?.some(own)) ?? among.find((item) => item.ends.some(fits)) ?? among.find((item) => item.either?.some(fits))
    if (!item || [...item.a, ...item.b].some((pair) => pair.includes(undefined))) { lost.push(rule.id); continue }
    count[rule.settled_by]++
    rows[rule.id] = { a: item.a, b: item.b, ...(item.split ? { split: true } : {}), ...(item.why ? { why: item.why } : {}), ...(item.stuck ? { stuck: true } : {}) }
  }
  out[nct] = { readers: reader, rules: rows }
}
writeFileSync(root + 'web/public/readings.json', JSON.stringify(out))
console.log('rules with both readings', count, 'without', lost.length, lost.slice(0, 12).join(' '))
