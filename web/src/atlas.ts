import {readable,type Bundle,type Everywhere,type Split,type TrialEngine,type Use} from './engine.ts'
import {escape} from './paper.ts'
import {number,safety} from './story.ts'

export const splits:{key:Split|null,label:string}[]=[
  {key:null,label:'Overall'},
  {key:'age',label:'By age'},
  {key:'kidney',label:'By kidney (eGFR)'},
  {key:'conditions',label:'By conditions'}
]
// The survey behind every figure, so each view can name the same cohort.
export const cohort={people:8965,adults:247835717}

export const percent=(share:number|null)=>share==null?'—':Math.round(share*100)+'%'
// Small slices of the country read better with one decimal place.
export const slice=(share:number|null)=>{
  if (share==null) return '—'
  const value=share*100
  return (value<1&&value>0?value.toFixed(1):Math.round(value))+'%'
}
export function bar(share:number|null) {
  const width=share==null?0:Math.max(0,Math.min(1,share))*100
  return `<span class="bar" role="img" aria-label="${share==null?'no share is shown':percent(share)+' shut out'}">
    <i style="width:${width.toFixed(1)}%"></i></span>`
}
export const americans=(people:number)=>number(people)+' Americans ('+slice(people/cohort.adults)+' of adults)'

// Uses with an answer come first, the biggest share of shut-out people at the top.
export function rank(bundle:Bundle) {
  return bundle.uses
    .map(use=>({use,share:use.counts?.everywhere?.shut_everywhere_who??null}))
    .sort((a,b)=>{
      if (a.share==null&&b.share==null) return a.use.brand.localeCompare(b.use.brand)
      if (a.share==null) return 1
      if (b.share==null) return -1
      return b.share-a.share||a.use.brand.localeCompare(b.use.brand)
    })
    .map(row=>row.use)
}
const bands=(e:Everywhere)=>{
  const shown=(e.bands??[]).filter(b=>b.n>0)
  if (!shown.length) return ''
  return `<dl class="bands">${shown.map(b=>`<div class="band">
    <dt>${escape(b.band)}</dt>
    <dd>${bar(b.shut_everywhere_who)}<b>${slice(b.shut_everywhere_who)}</b>
    <span>${number(b.n)} participants · ${escape(americans(b.people))}</span></dd></div>`).join('')}</dl>`
}
const chips=(bundle:Bundle,use:Use)=>{
  const counts=use.counts?.trials??{}
  return `<div class="chips">${use.trials.map(nct=>{
    const trial=bundle.trials[nct]
    if (!trial) return ''
    const share=counts[nct]?.shut_who??null
    const label=escape(trial.name)+(readable(trial)?' · '+percent(share):' · not read yet')
    return `<button type="button" class="chip" data-walk="${escape(encodeURIComponent(use.id)+'|'+encodeURIComponent(nct))}">${label}</button>`
  }).join('')}</div>`
}
const count=(g:{n:number,people:number})=>
  `${number(g.n)} survey participants · ${escape(americans(g.people))}`

export function mountAtlas(host:HTMLElement, bundle:Bundle, engine:TrialEngine,
                           go:{walk:(use:string,nct:string)=>void, reopen:(use:string)=>void}) {
  const rows=rank(bundle)
  const listed=[...new Set(bundle.uses.flatMap(u=>u.trials))].filter(nct=>readable(bundle.trials[nct]))
  const rules=listed.reduce((n,nct)=>n+(bundle.trials[nct].rules?.length??0),0)
  let split:Split|null=null
  // Each answer is kept, so pressing the same split twice is instant.
  const cache=new Map<string,Everywhere>()
  function live(use:Use) {
    if (!split) {
      // The overall figure is already in the bundle; a split is asked of the engine.
      const stored=use.counts?.everywhere
      if (stored) return stored
    }
    const key=use.id+'|'+(split??'overall')
    const kept=cache.get(key)
    if (kept) return kept
    try {
      const answer=engine.everywhere(use.id,split)
      cache.set(key,answer)
      return answer
    } catch(error) {
      console.warn('Could not compute atlas split for '+use.id,error)
      return use.counts?.everywhere??{n:0,people:0,shut_everywhere_who:null,shut_everywhere_any:null}
    }
  }
  function draw() {
    host.innerHTML=`
      <header class="view-head">
        <p class="kicker">Atlas</p>
        <h1>Every drug use, every door</h1>
        <p class="standfirst">Each row is one medicine and one use. A person is
        <em>shut out of every pivotal trial</em> when at least one rule about who they are
        would keep them out of all of that use’s trials.</p>
        <dl class="facts">
          <div><dt>Drug uses</dt><dd>${number(bundle.uses.length)}</dd></div>
          <div><dt>Pivotal trials read</dt><dd>${number(listed.length)}</dd></div>
          <div><dt>Settled rules</dt><dd>${number(rules)}</dd></div>
          <div><dt>NHANES cohort</dt><dd>${number(cohort.people)} adults</dd></div>
        </dl>
        <p class="note">${number(cohort.people)} people from NHANES 2017–March 2020 stand in for
        ${number(cohort.adults)} US adults. Each person carries the survey weight that says how many
        Americans they speak for.</p>
        <div class="split" role="group" aria-label="Split people into groups">${splits.map(s=>
          `<button type="button" data-split="${s.key??'overall'}"
            aria-pressed="${s.key===split}">${escape(s.label)}</button>`).join('')}</div>
      </header>
      <ol class="atlas-list">
      ${rows.map((use,place)=>{
        const asked=live(use), none=asked.shut_everywhere_who==null
        return `<li class="atlas-row">
          <div class="atlas-title">
            <h2>${escape(use.brand)}<span> ${escape(use.generic)}</span></h2>
            <p class="atlas-use">${escape(use.use)}</p>
            <p class="atlas-place">${place+1}</p>
          </div>
          <div class="atlas-figure">
            <p class="measure">${none?'No trial has been read for this use yet.':
              'At least <strong>'+percent(asked.shut_everywhere_who)+'</strong> shut out of every pivotal trial'}</p>
            ${bar(asked.shut_everywhere_who)}
            <p class="note">Label group: ${number(asked.n)} survey participants ·
              ${escape(americans(asked.people))}</p>
            ${asked.shut_everywhere_any==null?'':'<p class="note">Counting stage rules as well: '+
              percent(asked.shut_everywhere_any)+'.</p>'}
            ${split?bands(asked):''}
          </div>
          <div class="atlas-doors">
            <p class="note">Pivotal trials</p>
            ${chips(bundle,use)}
            <button type="button" class="reopen" data-reopen="${escape(use.id)}">Reopen a door →</button>
          </div>
        </li>`
      }).join('')}
      </ol>
      <p class="safety">${safety}</p>`
  }
  host.onclick=event=>{
    const target=event.target as HTMLElement
    const choice=target.closest<HTMLElement>('[data-split]')
    if (choice) {
      split=splits.find(s=>(s.key??'overall')===choice.dataset.split)?.key??null
      draw()
      return
    }
    const chip=target.closest<HTMLElement>('[data-walk]')
    if (chip) {
      const [u,n]=chip.dataset.walk!.split('|')
      go.walk(decodeURIComponent(u??''),decodeURIComponent(n??''))
      return
    }
    const reopen=target.closest<HTMLElement>('[data-reopen]')
    if (reopen) go.reopen(reopen.dataset.reopen!)
  }
  draw()
}

export {count as groupLine}
