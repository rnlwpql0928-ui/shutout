import {readable,type Backend,type Bundle} from './engine.ts'
import {cohort,percent} from './atlas.ts'
import {escape} from './paper.ts'
import {number,safety} from './story.ts'

type Counts={both:number,third:number,open:number}
// Counted from the bundle itself, so the page stands on its own when the sealed
// proof files are not published beside it.
export function tally(bundle:Bundle) {
  const listed=[...new Set(bundle.uses.flatMap(u=>u.trials))]
  const read=listed.filter(nct=>readable(bundle.trials[nct]))
  const settled:Counts={both:0,third:0,open:0}
  for (const nct of read)
    for (const rule of bundle.trials[nct].rules??[])
      if (rule.settled_by in settled) settled[rule.settled_by]++
  const rules=settled.both+settled.third+settled.open
  return {uses:bundle.uses.length,listed:listed.length,read:read.length,rules,settled}
}

const method=`<ol class="method">
  <li><h3>Two readers, one protocol</h3><p>Two independent AI readers each read the trial
  protocol and wrote down every rule as a test a person could pass or fail. They worked
  separately, so neither could copy the other.</p></li>
  <li><h3>A difference engine on real people</h3><p>Both readings were run on
  ${number(cohort.people)} NHANES adults from 2017 to March 2020, weighted to stand for
  ${number(cohort.adults)} US adults. Where the two readings disagreed about a real person,
  that disagreement was written down.</p></li>
  <li><h3>A third reader settles the argument</h3><p>A third reader looked at each
  disagreement, went back to the protocol page, and chose the reading the text supports.</p></li>
  <li><h3>Unsettled rules stay fog</h3><p>If the protocol really does not say, the rule is
  marked unsettled. It stays fog for everyone: it never shuts a door and never opens one.</p></li>
  <li><h3>Code only, three-valued logic</h3><p>A rule is stored as one short expression and
  nothing else. A small engine written in Rust and compiled to WebAssembly evaluates it with
  three answers: yes, no, and unknown. No AI runs while the page is open.</p></li>
  </ol>`

const cannot=`<section class="proof-limits">
  <h2>What Shut Out cannot know</h2>
  <ul class="proof-list">
    <li>It cannot know whether a trial would really have taken you. It only compares the written
    rules with the answers people gave to a survey.</li>
    <li>It cannot read a rule the protocol never states. Those rules stay fog and let everyone
    through for now.</li>
    <li>It cannot invent a fact a survey never asked for, such as a blood test from last week.</li>
    <li>It cannot decide a judgement call, such as whether an investigator would call a condition
    “clinically significant”. Those stay fog too.</li>
    <li>It cannot say whether a medicine is right for you. That is a question for your doctor.</li>
  </ul>
  </section>`

type ProofFile=Record<string,unknown>
const tests:[string,string,string][]=[
  ['test1','Test 1 · Sealed published NHANES table',
   'A table of published NHANES numbers was sealed before the trial work began. The engine was asked to match it.'],
  ['test2','Test 2 · Blind hand audit',
   'A person read a sample of doors by hand without seeing the machine’s answer, and the two were compared.'],
  ['test3','Test 3 · Quote check',
   'Every rule must quote the page it came from. That quote is printed on the door itself.'],
  ['test4','Test 4 · Two-reader agreement',
   'How often the first two readers agreed, and how often a third reader had to be called in.']
]

function plain(value:unknown) {
  if (typeof value==='boolean') return value?'yes':'no'
  if (typeof value==='object'&&value!==null) return JSON.stringify(value)
  return String(value)
}
function tableOf(rows:Record<string,unknown>[]) {
  if (!rows.length) return ''
  const cols=Object.keys(rows[0])
  return `<div class="proof-table-wrap"><table class="proof-table"><thead><tr>${
    cols.map(c=>`<th>${escape(c.replaceAll('_',' '))}</th>`).join('')
  }</tr></thead><tbody>${rows.map(row=>`<tr>${
    cols.map(c=>`<td>${escape(plain(row[c]??'—'))}</td>`).join('')
  }</tr>`).join('')}</tbody></table></div>`
}
function show(value:unknown):string {
  if (value==null) return ''
  if (typeof value!=='object') return `<p>${escape(plain(value))}</p>`
  if (Array.isArray(value)) {
    if (value.length>0 && typeof value[0]==='object' && value[0]!==null && !Array.isArray(value[0]))
      return tableOf(value as Record<string,unknown>[])
    return `<ul class="proof-list">${value.filter(row=>row!=null).map(row=>`<li>${escape(plain(row))}</li>`).join('')}</ul>`
  }
  const obj=value as ProofFile
  const entries=Object.entries(obj).filter(([,v])=>v!=null)
  const verdict=entries.find(([k,v])=>k==='verdict'&&typeof v==='string')
  const prose=entries.filter(([k,v])=>k!=='verdict'&&typeof v==='string'&&v.length>56)
  const scalar=entries.filter(([k,v])=>k!=='verdict'&&typeof v!=='object'&&!(typeof v==='string'&&v.length>56))
  const nested=entries.filter(([,v])=>typeof v==='object')
  return (verdict?`<p class="proof-verdict">${escape(String(verdict[1]))}</p>`:'')
    +(scalar.length?`<dl class="facts">${scalar.map(([key,item])=>
      `<div><dt>${escape(key.replaceAll('_',' '))}</dt><dd>${escape(plain(item))}</dd></div>`).join('')}</dl>`:'')
    +(prose.length?prose.map(([key,item])=>`<p class="proof-detail"><b>${escape(key.replaceAll('_',' '))}:</b> ${escape(String(item))}</p>`).join(''):'')
    +nested.map(([key,item])=>`<h3 class="proof-sub">${escape(key.replaceAll('_',' '))}</h3>${show(item)}`).join('')
}
// Whatever the sealed file contains, it is shown under the test it belongs to.
function sealed(data:ProofFile) {
  const sections=tests.map(([key,title,text])=>{
    const body=show(data[key])
    return body?`<section class="proof-test"><h2>${escape(title)}</h2>
      <p class="note">${text}</p>${body}</section>`:''
  }).join('')
  const rest=Object.keys(data).filter(key=>!tests.some(([k])=>k===key))
  return sections+(rest.length?`<section class="proof-test"><h2>Also in the proof file</h2>
    ${show(Object.fromEntries(rest.map(key=>[key,data[key]])))}</section>`:'')
}

export function mountProof(host:HTMLElement, bundle:Bundle, backend:Backend) {
  const counts=tally(bundle)
  const engineName=backend==='wasm'?'Rust WebAssembly':'TypeScript fallback'
  const share=(n:number)=>percent(counts.rules?n/counts.rules:null)
  let extra=''
  function draw() {
    host.innerHTML=`
      <header class="view-head">
        <p class="kicker">Proof</p>
        <h1>How we know what the doors say</h1>
        <p class="standfirst">Nothing here rests on a machine’s opinion. Every rule was read twice,
        tested against real people, and settled by the words of the protocol.</p>
      </header>
      ${method}
      <section class="proof-live">
        <h2>Counted from this copy of the data</h2>
        <dl class="facts">
          <div><dt>Drug uses</dt><dd>${number(counts.uses)}</dd></div>
          <div><dt>Pivotal trials listed</dt><dd>${number(counts.listed)}</dd></div>
          <div><dt>Trials read</dt><dd>${number(counts.read)}</dd></div>
          <div><dt>Rules</dt><dd>${number(counts.rules)}</dd></div>
        </dl>
        <dl class="facts">
          <div><dt>Both readers agreed</dt><dd>${number(counts.settled.both)} · ${share(counts.settled.both)}</dd></div>
          <div><dt>Third reader settled</dt><dd>${number(counts.settled.third)} · ${share(counts.settled.third)}</dd></div>
          <div><dt>Still open fog</dt><dd>${number(counts.settled.open)} · ${share(counts.settled.open)}</dd></div>
          <div><dt>Running engine</dt><dd>${escape(engineName)}</dd></div>
        </dl>
        <p class="note">A trial that has not been read yet is listed, but it shuts nobody out.
        Its doors simply do not count.</p>
      </section>
      ${extra}
      ${cannot}
      <p class="safety">${safety}</p>`
  }
  draw()
  // The sealed proof file is optional. Without it the live numbers above still stand.
  fetch('./proof.json',{credentials:'omit'})
    .then(response=>response.ok?response.json() as Promise<ProofFile>:null)
    .then(data=>{
      if (!data||typeof data!=='object'||Array.isArray(data)) return
      const body=sealed(data)
      if (!body) return
      extra=`<div class="proof-sealed"><p class="note">Read from the sealed proof file that
        ships beside this page.</p>${body}</div>`
      draw()
    })
    .catch(()=>{/* No sealed file, or it could not be read. The live numbers stay. */})
  return host
}
