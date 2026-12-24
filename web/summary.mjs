// The site in words, for a reader whose browser runs no program: a search engine, a text browser, an assistant.
// It is made from the same files the site reads, so it cannot say anything else.
import { readFileSync } from 'node:fs'

const read = (name) => JSON.parse(readFileSync(new URL('./public/' + name, import.meta.url), 'utf8'))
const escape = (text) => String(text).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])
// As in the atlas: shares are cut, never rounded up.
export const floor = (share) => (share < .1 ? (Math.floor(share * 1000 + 1e-9) / 10).toFixed(1) : Math.floor(share * 100 + 1e-9)) + '%'
const millions = (people) => (people / 1e6).toFixed(people < 1e8 ? 1 : 0) + ' million'

export function summary(bundle = read('bundle.json'), gaps = read('gaps.json')) {
  const uses = bundle.uses.map((use) => ({ ...use, all: use.counts.everywhere })).sort((a, b) => b.all.shut_everywhere_who - a.all.shut_everywhere_who)
  const first = uses[0], race = gaps.summary.race.find((tally) => tally.band === 'Black')
  const trials = [...new Set(bundle.uses.flatMap((use) => use.trials))], rules = trials.reduce((n, nct) => n + bundle.trials[nct].rules.length, 0)
  const links = (use) => use.trials.map((nct) => `<a href="https://clinicaltrials.gov/study/${nct}">${escape(bundle.trials[nct].name)}</a>`).join(', ')
  return `<h1>Shut Out. Approved for you, tested without you</h1>
<p>A drug label says who a medicine is for. The trials behind it had their own list of who could join. Shut Out puts the two side by side for ${uses.length} uses of approved drugs. It walks people from the US health survey (NHANES, 2017 to March 2020) up to the ${rules.toLocaleString('en-US')} rules of ${trials.length} main trials, and counts who is sent home.</p>
<p>About ${millions(first.all.people)} American adults fit the label of ${escape(first.brand)} for ${escape(first.use)}. At least ${floor(first.all.shut_everywhere_who)} of them could not have joined its main trial.</p>
<p>In ${race.higher} of ${race.of} uses, Black adults were shut out more often than white adults. In ${race.clearly_higher} of them the gap is bigger than the survey’s own error. No rule asks about race.</p>
<table>
<caption>Adults each label covers, and the share shut out of every main trial by a rule about who they are. Each share is a floor: a rule the survey cannot check shuts nobody out.</caption>
<thead><tr><th scope="col">Medicine and use</th><th scope="col">American adults</th><th scope="col">Shut out, at least</th><th scope="col">Main trials</th></tr></thead>
<tbody>
${uses.map((use) => `<tr><th scope="row">${escape(use.brand)}, ${escape(use.use)}</th><td>${millions(use.all.people)}</td><td>${floor(use.all.shut_everywhere_who)}</td><td>${links(use)}</td></tr>`).join('\n')}
</tbody>
</table>
<p>Being shut out of a trial does not mean the drug is wrong for you. Do not stop a medicine. Ask your doctor or pharmacist.</p>
<p>The walk, the page for your doctor and the proof need JavaScript. Everything runs in your browser, and nothing you type leaves it.</p>`
}
