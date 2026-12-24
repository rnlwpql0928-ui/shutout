// The site in words, for a reader whose browser runs no program: a search engine, a text browser, an assistant.
// It is made from the same files the site reads, so it cannot say anything else.
import { readFileSync } from 'node:fs'

const read = (name) => JSON.parse(readFileSync(new URL('./public/' + name, import.meta.url), 'utf8'))
const escape = (text) => String(text).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])
// As in the atlas: shares are cut, never rounded up.
export const floor = (share) => (share < .1 ? (Math.floor(share * 1000 + 1e-9) / 10).toFixed(1) : Math.floor(share * 100 + 1e-9)) + '%'
const millions = (people) => (people / 1e6).toFixed(people < 1e8 ? 1 : 0) + ' million'

export function summary(bundle = read('bundle.json'), gaps = read('gaps.json'), proof = read('proof.json')) {
  const uses = bundle.uses.map((use) => ({ ...use, all: use.counts.everywhere })).sort((a, b) => b.all.shut_everywhere_who - a.all.shut_everywhere_who)
  const first = uses[0], race = gaps.summary.race.find((tally) => tally.band === 'Black')
  const trials = [...new Set(bundle.uses.flatMap((use) => use.trials))], rules = trials.reduce((n, nct) => n + bundle.trials[nct].rules.length, 0)
  const nct = first.trials[0], trial = bundle.trials[nct], walk = first.counts.trials[nct]
  const doors = walk.doors.map((door, i) => ({ ...door, rule: trial.rules[i], number: i + 1 })).filter((door) => door.n_first)
  const links = (use) => use.trials.map((nct) => `<a href="https://clinicaltrials.gov/study/${nct}">${escape(bundle.trials[nct].name)}</a>`).join(', ')
  return `<h1>Shut Out. Approved for you, tested without you</h1>
<p>A drug label says who a medicine is for. The trials behind it had their own rules about who could join. Shut Out compares the two for ${uses.length} uses of approved drugs. It checks people from the US health survey (NHANES, 2017 to March 2020) against the ${rules.toLocaleString('en-US')} rules of ${trials.length} main trials and counts who would have been turned away.</p>
<p>About ${millions(first.all.people)} American adults fit the label of ${escape(first.brand)} for ${escape(first.use)}. At least ${floor(first.all.shut_everywhere_who)} of them couldn’t have joined its main trial.</p>
<p>In ${race.higher} of ${race.of} uses, Black adults were shut out more often than white adults. In ${race.clearly_higher} of them the gap is bigger than the survey’s margin of error. None of the rules ask about race.</p>
<table>
<caption>Adults each label covers, and the share who couldn’t have joined any of the main trials because of who they are. Every share is a minimum: if the survey can’t check a rule, that rule stops nobody in our count.</caption>
<thead><tr><th scope="col">Medicine and use</th><th scope="col">American adults</th><th scope="col">Shut out, at least</th><th scope="col">Main trials</th></tr></thead>
<tbody>
${uses.map((use) => `<tr><th scope="row">${escape(use.brand)}, ${escape(use.use)}</th><td>${millions(use.all.people)}</td><td>${floor(use.all.shut_everywhere_who)}</td><td>${links(use)}</td></tr>`).join('\n')}
</tbody>
</table>
<h2>The walk, in words</h2>
<p>${walk.n} people in the survey fit the label of ${escape(first.brand)} for ${escape(first.use)}. We checked them against the ${trial.rules.length} rules of ${escape(trial.name)}, in the order of its protocol. These are the rules that stopped someone, and how many people each one stopped first.</p>
<ul>
${doors.map(({ rule, number, n_first }) => `<li><b>Rule ${number}. ${escape(rule.label)}.</b> ${n_first} ${n_first === 1 ? 'person' : 'people'}. <q>${escape(rule.quotes[0].shown ?? rule.quotes[0].text)}</q>, protocol page ${rule.quotes[0].page}</li>`).join('\n')}
</ul>
<h2>What we checked, and what failed</h2>
<p>AI models read the protocols, and AI models make mistakes. Before the readings on this site were made, we wrote down four tests for them.</p>
<ul>
${proof.tests.map((test) => `<li><b>${escape(test.title)}${/[.?]$/.test(test.title) ? '' : '.'}</b> ${test.verdict[0].toUpperCase() + test.verdict.slice(1)}. ${escape(test.mark)}. ${escape(test.said)}</li>`).join('\n')}
</ul>
<p>Being shut out of a trial does not mean the drug is wrong for you. Please don’t stop taking anything because of this site. Ask your doctor or pharmacist.</p>
<h2>What it can’t tell you</h2>
<ul>
<li>Whether a medicine is right for you.</li>
<li>What a trial site would really have decided. We compare written rules with survey answers.</li>
<li>Anything a survey of one day can’t see. A trial often measures twice, and may let you stop a medicine first and come back.</li>
</ul>
<h2>What the site does when JavaScript is on</h2>
<ul>
<li><b>Walk.</b> Go through one trial rule by rule, in the trial’s own words, and see who is turned away at each.</li>
<li><b>Rules.</b> Read all the rules of a trial, each with its page number and a link to the protocol.</li>
<li><b>All drugs.</b> See all ${uses.length} uses, split by age, sex, race and ethnicity, kidney function or number of conditions.</li>
<li><b>What if.</b> Take a rule away or move its limit, and see how many Americans get back in.</li>
<li><b>Would I get in?</b> Choose a medicine, answer a few questions and find the first rule that would have stopped you.</li>
<li><b>For your doctor.</b> Print one page to take to your doctor or pharmacist.</li>
<li><b>Our checks.</b> See how we tested the AI readings, and which tests we failed.</li>
</ul>
<p>Everything runs in your browser, and nothing you type leaves it. The code and the data are open: <a href="https://github.com/rnlwpql0928-ui/shutout">github.com/rnlwpql0928-ui/shutout</a>.</p>`
}
