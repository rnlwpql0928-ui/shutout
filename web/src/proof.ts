import {readable,type Backend,type Bundle} from './engine.ts'
import {cohort} from './atlas.ts'
import {escape} from './paper.ts'
import {number,safety} from './story.ts'

type Condition={text:string,held:boolean,got:string}
type Test={id:string,title:string,short?:string,mark?:string,verdict:'passed'|'not passed'|'reported',bar:string,said:string,
  conditions?:Condition[],figures?:{n:string,label:string}[],notes?:string[]}
type Paper={trial:string,paper:string,url?:string,published:number,ours:number}
type ProofFile={tests:Test[],papers:Paper[],hashes?:{name:string,sha256:string}[]}

// Counted from the bundle itself, so these figures always belong to the data on screen.
export function tally(bundle:Bundle) {
  const listed=[...new Set(bundle.uses.flatMap(u=>u.trials))]
  const read=listed.filter(nct=>readable(bundle.trials[nct]))
  const settled={both:0,third:0,page:0,open:0}
  for (const nct of read) for (const rule of bundle.trials[nct].rules??[]) settled[rule.settled_by]++
  return {uses:bundle.uses.length,listed:listed.length,read:read.length,
    rules:settled.both+settled.third+settled.page+settled.open,settled}
}

const steps=(n:ReturnType<typeof tally>)=>[
  ['Two AIs read each protocol','Gemini 4 Neon and DeepSeek V4.1 Flash worked separately, with the drug’s name hidden. For every entry rule each wrote a small formula and copied the sentence it came from.'],
  ['A program checks the quotes','The sentence has to be on the page the AI named, with the same letters and digits. Every number in the formula has to be in the sentence.'],
  ['We run both versions',`We ran both on ${number(cohort.people)} adults in the survey. For ${number(n.settled.both)} rules nobody got a different answer, so we kept those.`],
  ['A third AI looks at the rest',`Where the answers differed, a third AI saw both versions and the page. That settled ${number(n.settled.third)} more. ${number(n.settled.open)} are still open, and those stop nobody in our count.`],
  ['We go back to the page',`For ${number(n.settled.page)} rules Claude Opus went back to the page of the protocol. Each of them shows why, and what it said before if the formula changed.`],
  ['A program does the counting','A small Rust program answers yes, no or unknown for each person and each rule. No AI runs on this site, and what you type stays in your browser.']
]
const limits=[
  'It compares written rules with survey answers. A real trial site might have decided differently.',
  'The survey is one visit, between 2017 and March 2020. A trial often measures twice, and may let you stop a medicine first and come back.',
  'It lists the prescriptions a person took in the past month. We count those as taken now, also where a trial asks about the last 14 days.',
  'The survey asks people what a doctor told them, and some will give the wrong name. That is likely with kinds of arthritis, for example.',
  'It has no question about type 1 diabetes. We count someone who was told before 30 and takes insulin now.',
  'Two AIs can misread a sentence in the same way. Our checks catch many of those mistakes, but not all.',
  'It cannot tell you whether a medicine is right for you.'
]

const plain=(v:number)=>v.toFixed(v<10?1:0)+'%'
// Ours is the most who could join, so it is never rounded down.
const ceiling=(v:number)=>(v<10?(Math.ceil(v*10-1e-9)/10).toFixed(1):Math.ceil(v-1e-9))+'%'
// Published share against ours, one line per paper. A longer line is a looser floor.
function chart(papers:Paper[]) {
  const rows=[...papers].sort((a,b)=>Math.abs(a.ours-a.published)-Math.abs(b.ours-b.published))
  const h=34, left=190, right=1000, x=(v:number)=>left+(right-left)*v/100
  const height=rows.length*h+44
  return `<figure class="papers">
    <figcaption><span><i class="pub"></i>Share of adults who could join, counted by the paper’s authors</span>
      <span><i class="ours"></i>The most who could join, by our rules</span></figcaption>
    <svg viewBox="0 0 1060 ${height}" role="img" aria-label="Published share and our share for ${rows.length} papers">
      ${[0,25,50,75,100].map(v=>`<line x1="${x(v)}" x2="${x(v)}" y1="6" y2="${height-34}" class="grid"/>
        <text x="${x(v)}" y="${height-12}" text-anchor="middle" class="tick">${v}%</text>`).join('')}
      ${rows.map((r,i)=>{
        const y=22+i*h, far=Math.max(x(r.published),x(r.ours)), over=far>840
        return `<g><title>${escape(r.trial+', '+r.paper)}</title>
          <text x="0" y="${y+5}" class="trial">${escape(r.trial)}</text>
          <line x1="${x(r.published)}" x2="${x(r.ours)}" y1="${y}" y2="${y}" class="reach"/>
          <circle cx="${x(r.published)}" cy="${y}" r="6" class="pub"/><circle cx="${x(r.ours)}" cy="${y}" r="6" class="ours"/>
          <text x="${over?x(r.ours)-14:far+14}" y="${over?y-7:y+5}" text-anchor="${over?'end':'start'}" class="value">${plain(r.published)} and ${ceiling(r.ours)}</text></g>`
      }).join('')}
    </svg></figure>`
}

const stamp=(test:Test)=>test.verdict==='passed'?'Passed':test.verdict==='not passed'?'Did not pass':'Reported only'
const kindOf=(test:Test)=>test.verdict.replace(' ','-')
// All the tests in one look, before the long account of each.
function board(tests:Test[]) {
  return `<ol class="verdicts" aria-label="The tests in short">${tests.map(t=>`<li class="${kindOf(t)}"><a href="#test-${escape(t.id)}">
    <b>${stamp(t)}</b><span>${escape(t.short??t.title)}</span>${t.mark?`<em>${escape(t.mark)}</em>`:''}</a></li>`).join('')}</ol>`
}
function block(test:Test,papers:Paper[]) {
  return `<section class="test ${kindOf(test)}" id="test-${escape(test.id)}" tabindex="-1">
    <header><p class="stamp">${stamp(test)}</p>
      <h2>${escape(test.title)}</h2></header>
    <div>
      <p class="said">${escape(test.said)}</p>
      <p class="bar-set"><b>The bar, set first:</b> ${escape(test.bar)}</p>
      ${test.conditions?`<ul class="conditions">${test.conditions.map(c=>
        `<li class="${c.held?'held':'broke'}"><i aria-hidden="true"></i><span><b>${c.held?'Held':'Not held'}.</b> ${escape(c.text)}</span><em>${escape(c.got)}</em></li>`).join('')}</ul>`:''}
      ${test.figures?`<dl class="figures">${test.figures.map(f=>`<div><dt>${escape(f.label)}</dt><dd>${escape(f.n)}</dd></div>`).join('')}</dl>`:''}
      ${test.id==='1'&&papers.length?chart(papers):''}
      ${(test.notes??[]).map(n=>`<p class="note">${escape(n)}</p>`).join('')}
    </div>
  </section>`
}

export function mountProof(host:HTMLElement, bundle:Bundle, backend:Backend) {
  const n=tally(bundle)
  let file:ProofFile|null=null
  function draw() {
    const failed=file?.tests.filter(t=>t.verdict==='not passed').length??0
    const ordered=[...file?.tests??[]].sort((a,b)=>+(b.verdict==='not passed')-+(a.verdict==='not passed'))
    const word=(n:number)=>['none','one','two','three','four'][n]??String(n)
    host.innerHTML=`
      <header class="view-head">
        <h1>What we checked, and what failed</h1>
        <p class="standfirst">AIs read the trial protocols for us, and AIs make mistakes. Before the readings on this site were made, we wrote down ${file?word(file.tests.length):'our'} tests to catch them.
        ${file?failed?`We failed ${word(failed)}, and ${failed===1?'that one comes':'those come'} first.`:'We failed none.':''}</p>
      </header>
      ${ordered.length?board(ordered):''}
      ${ordered.map(test=>block(test,file!.papers)).join('')}
      <section class="how"><h2>From a PDF to a count</h2>
        <ol>${steps(n).map(([title,text])=>`<li><h3>${title}</h3><p>${text}</p></li>`).join('')}</ol></section>
      <section class="limits"><h2>What this can’t tell you</h2>
        <ul>${limits.map(text=>`<li>${text}</li>`).join('')}</ul></section>
      <p class="note">${number(n.uses)} uses, ${number(n.read)} of ${number(n.listed)} main trials read, ${number(n.rules)} rules.
        Counting engine on this page: ${backend==='wasm'?'Rust, compiled to WebAssembly':'a TypeScript copy, because the Rust one did not load'}.</p>
      ${file?.hashes?.length?`<dl class="hashes">${file.hashes.map(h=>`<div><dt>${escape(h.name)}</dt><dd>${escape(h.sha256)}</dd></div>`).join('')}</dl>`:''}
      <p class="safety">${safety}</p>`
  }
  draw()
  fetch('./proof.json',{credentials:'omit'})
    .then(response=>response.ok?response.json() as Promise<ProofFile>:null)
    .then(data=>{if (data&&Array.isArray(data.tests)) {file={...data,papers:data.papers??[]}; draw()}})
    .catch(error=>console.warn('The test results could not be read.',error))
}
