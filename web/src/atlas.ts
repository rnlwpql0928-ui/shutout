import {readable,type Band,type Bundle,type Everywhere,type Share,type Split,type TrialEngine,type Use} from './engine.ts'
import {crowdWall,type CrowdWall} from './crowd.ts'
import {bandsOf,finding,gapOf,group,loadGaps,pair,parting,type Axis,type Gaps} from './gaps.ts'
import {escape} from './paper.ts'
import {number,safety} from './story.ts'

type Cut=Split|Axis
const axis=(cut:Cut|null):cut is Axis=>cut==='race'||cut==='sex'
const splits:{key:Cut|null,label:string}[]=[
  {key:null,label:'Everyone'},
  {key:'age',label:'By age'},
  {key:'kidney',label:'By kidney function'},
  {key:'conditions',label:'By number of conditions'},
  {key:'race',label:'By race and ethnicity'},
  {key:'sex',label:'By sex'}
]
// The survey behind every figure, so each view can name the same cohort.
export const cohort={people:8965,adults:247835717}

// Every share on the site is one the survey could show, so it is cut, never rounded up.
export const percent=(share:Share)=>share==null?'—':share>0&&share<.01?floor(share):Math.floor(share*100+1e-9)+'%'
// A headline says "at least", so its figure is never rounded up.
export const floor=(share:Share)=>{
  if (share==null) return '—'
  const value=share*100
  return (value<10?(Math.floor(value*10+1e-9)/10).toFixed(1):Math.floor(value+1e-9))+'%'
}
export const millions=(people:number)=>
  people>=1e6?(people/1e6).toFixed(people<1e8?1:0)+' million':number(Math.round(people/1000)*1000)

// Uses with an answer come first, the biggest share of shut-out people at the top.
export function rank(bundle:Bundle) {
  const share=(use:Use)=>use.counts?.everywhere?.shut_everywhere_who??-1
  return [...bundle.uses].sort((a,b)=>share(b)-share(a)||a.brand.localeCompare(b.brand))
}
// The one rule about who you are that turns away the most people in a trial.
function busiest(bundle:Bundle,use:Use,nct:string) {
  const rules=bundle.trials[nct]?.rules??[], doors=use.counts?.trials?.[nct]?.doors??[]
  let best=-1
  doors.forEach((door,i)=>{
    if (rules[i]?.kind!=='who'||!door.shut_alone) return
    if (best<0||door.shut_alone>(doors[best].shut_alone??0)) best=i
  })
  return best<0?null:{index:best,rule:rules[best],share:doors[best].shut_alone}
}

export function mountAtlas(host:HTMLElement, bundle:Bundle, engine:TrialEngine,
                           go:{walk:(use:string,nct:string)=>void, reopen:(use:string)=>void, split:(cut:string|null)=>void}, first?:string|null) {
  const rows=rank(bundle)
  const listed=[...new Set(bundle.uses.flatMap(u=>u.trials))].filter(nct=>readable(bundle.trials[nct]))
  const rules=listed.reduce((n,nct)=>n+(bundle.trials[nct].rules?.length??0),0)
  let split:Cut|null=null, gaps:Gaps|null=null
  // All closed at first, so that the whole ranking is what a visitor sees.
  const open=new Set<string>()
  // Each answer is kept, so pressing the same split twice is instant.
  const cache=new Map<string,Everywhere>()
  const walls:CrowdWall[]=[]
  function live(use:Use):Everywhere {
    if (!split&&use.counts?.everywhere) return use.counts.everywhere
    const key=use.id+'|'+(split??'overall')
    const kept=cache.get(key)
    if (kept) return kept
    try {
      const answer=axis(split)?{...use.counts?.everywhere??engine.everywhere(use.id,null),bands:bandsOf(gaps!,split,use.id)}:engine.everywhere(use.id,split)
      cache.set(key,answer)
      return answer
    } catch(error) {
      console.warn('Could not compute atlas split for '+use.id,error)
      return use.counts?.everywhere??{n:0,people:0,shut_everywhere_who:null,shut_everywhere_any:null}
    }
  }
  const line=(share:Share,strict:Share|undefined,small:boolean,name:string)=>
    `<canvas class="line${small?' small':''}" role="img" data-share="${share??''}" data-strict="${strict??''}"
      aria-label="${escape(name)}: ${share==null?'too few people to show a share':'at least '+floor(share)+' turned away'}"></canvas>`
  const bands=(list:Band[])=>`<dl class="bands">${list.filter(b=>b.n>0).map(b=>`<div>
    <dt>${escape(b.band)}<span>${number(b.n)} surveyed</span></dt>
    <dd>${line(b.shut_everywhere_who,b.shut_everywhere_strict,true,b.band)}
      <b>${floor(b.shut_everywhere_who)}</b></dd></div>`).join('')}</dl>`
  const trials=(use:Use)=>`<ul class="tested">${use.trials.map(nct=>{
    const trial=bundle.trials[nct]
    if (!trial) return ''
    const door=busiest(bundle,use,nct), share=use.counts?.trials?.[nct]?.shut_who??null
    return `<li><button type="button" data-walk="${escape(encodeURIComponent(use.id)+'|'+encodeURIComponent(nct))}">
      <b>${escape(trial.name)}</b>
      <span>${!readable(trial)?'not read yet':share==null?'too few people to show a share':'turned away at least '+floor(share)}</span>
      ${door?`<em>The rule that stopped the most: ${escape(door.rule.label)} (${percent(door.share)})</em>`:share===0?'<em>None of its rules stopped anyone</em>':''}
      <i>Walk through it →</i></button></li>`
  }).join('')}</ul>`

  function row(use:Use) {
    const asked=live(use), share=asked.shut_everywhere_who, many=use.trials.length>1
    const shown=open.has(use.id)
    return `<li class="medicine${shown?' open':''}" data-use="${escape(use.id)}">
      <button type="button" class="medicine-head" data-open="${escape(use.id)}" aria-expanded="${shown}">
        <span class="name"><b>${escape(use.brand)}</b><span>${escape(use.use)}</span></span>
        ${split?'<span></span>':line(share,asked.shut_everywhere_strict,false,use.brand+', '+use.use)}
        <span class="share"><small>at least</small>${floor(share)}</span>
      </button>
      ${split?bands(asked.bands??[]):''}
      ${axis(split)?parting(gaps!,split,use.id,bundle,floor):''}
      <div class="medicine-more"${shown?'':' hidden'}>
        <p>About <b>${millions(asked.people)}</b> American adults fit this label. In the survey it is ${number(asked.n)} people.
        ${share==null?'':`At least <b>${floor(share)}</b> of them couldn’t have joined ${many?'any of its '+use.trials.length+' main trials':'its main trial'}, because of who they are.`}
        ${asked.shut_everywhere_strict==null||share==null||share-asked.shut_everywhere_strict<.0005?'':
          `If we drop the rules we are least sure of (medicines, one day’s blood pressure, our stand-in for type 1 diabetes), it is still at least <b>${floor(asked.shut_everywhere_strict)}</b>.`}</p>
        ${trials(use)}
        <div class="fine">${use.group?`<p><b>Who we counted:</b> ${escape(use.group)}</p>`:''}
        ${use.left_out?.length?`<p><b>Trials we left out:</b> ${use.left_out.map(t=>`<a target="_blank" rel="noopener noreferrer" href="https://clinicaltrials.gov/study/${escape(t.nct)}">${escape(t.nct)}</a> ${escape(t.why)}`).join('; ')}.</p>`:''}</div>
        <button type="button" class="reopen" data-reopen="${escape(use.id)}">What if its rules were different? →</button>
      </div>
    </li>`
  }
  function hang() {
    walls.splice(0).forEach(wall=>wall.dispose())
    host.querySelectorAll<HTMLCanvasElement>('canvas.line').forEach(canvas=>{
      const small=canvas.classList.contains('small')
      const wall=crowdWall(canvas,small?{count:100,rows:2,tall:19,gap:10}:{count:100,rows:3,tall:39,gap:26})
      const value=(text?:string)=>text?Number(text):null
      wall.set({share:value(canvas.dataset.share),strict:value(canvas.dataset.strict)},false)
      walls.push(wall)
    })
  }
  // Compared by race or by sex, the widest gap comes first.
  function order() {
    if (!axis(split)) return rows
    const by=new Map(rows.map(use=>[use,gapOf(gaps!,split as Axis,use.id)?.by??-Infinity]))
    return [...rows].sort((a,b)=>by.get(b)!-by.get(a)!)
  }
  // The use with the widest gap, as two rows of 100 people: the comparison before any table.
  function versus(axis:Axis) {
    const use=order()[0], {band,against}=pair(gaps!,axis), bands=bandsOf(gaps!,axis,use.id)
    const two=[band,against].map(name=>bands.find(b=>b.band===name)).filter(b=>b?.shut_everywhere_who!=null) as Band[]
    if (two.length<2) return ''
    const title=(name:string)=>name[0].toUpperCase()+name.slice(1)
    return `<figure class="versus"><figcaption>The widest gap: ${escape(use.brand)}, for ${escape(use.use)}. Each row is 100 people the label covers.</figcaption>
      ${two.map(b=>`<div><span>${escape(title(group(b.band)))}</span>${line(b.shut_everywhere_who,b.shut_everywhere_strict,false,title(group(b.band)))}<b><small>at least</small>${floor(b.shut_everywhere_who)}</b></div>`).join('')}</figure>`
  }
  // The newest wish wins: a comparison that arrives late does not take the page back. True if the page changed.
  let wish=0
  async function cut(next:Cut|null) {
    const mine=++wish
    if (axis(next)&&!gaps) try {
      const read=await loadGaps()
      gaps=read
      if (mine!==wish) return false
    } catch(error) {
      console.warn('The comparison of groups could not be read.',error)
      if (mine!==wish) return false
      host.querySelector<HTMLElement>('#split-note')!.textContent='This comparison could not be read. Please try again.'
      go.split(split)
      return false
    }
    split=next
    open.clear()
    go.split(split)
    draw()
    return true
  }
  function draw() {
    host.innerHTML=`
      <header class="view-head">
        <h1>Who gets left out, drug by drug</h1>
        <p class="standfirst">Each row is 100 people the label covers. The ones in red couldn’t have joined <em>any</em> of that drug’s main trials.</p>
        <ul class="key">
          <li><i class="shut"></i>Turned away for age, weight, kidneys, blood tests or an illness</li>
          <li><i class="loose"></i>Turned away only if we also count medicines and one day’s blood pressure</li>
          <li><i class="free"></i>Not stopped by any rule we could check</li>
        </ul>
        <div class="split" role="group" aria-label="Split people into groups">${splits.map(s=>
          `<button type="button" data-split="${s.key??'overall'}"
            aria-pressed="${s.key===split}">${escape(s.label)}</button>`).join('')}</div>
        <p id="split-note" class="note" role="status"></p>
        ${axis(split)?finding(gaps!,split,versus(split)):''}
      </header>
      <ol class="medicines">${order().map(row).join('')}</ol>
      <p class="note">${number(bundle.uses.length)} uses of approved drugs, ${number(listed.length)} main trials,
      ${number(rules)} rules. ${number(cohort.people)} adults examined by the US government’s health survey (NHANES, 2017 to March 2020)
      stand in for ${number(cohort.adults)} Americans. Every share is a minimum. If the survey can’t check a rule, that rule stops nobody in our count.</p>
      <p class="safety">${safety}</p>`
    hang()
  }
  host.onclick=event=>{
    const target=event.target as HTMLElement
    const choice=target.closest<HTMLElement>('[data-split]')
    if (choice) {
      const next=splits.find(s=>(s.key??'overall')===choice.dataset.split)?.key??null
      void cut(next).then(done=>done&&host.querySelector<HTMLElement>(`[data-split="${split??'overall'}"]`)?.focus())
      return
    }
    const walk=target.closest<HTMLElement>('[data-walk]')
    if (walk) {
      const [u,n]=walk.dataset.walk!.split('|')
      go.walk(decodeURIComponent(u??''),decodeURIComponent(n??''))
      return
    }
    const reopen=target.closest<HTMLElement>('[data-reopen]')
    if (reopen) {go.reopen(reopen.dataset.reopen!); return}
    const head=target.closest<HTMLElement>('[data-open]')
    if (!head) return
    const id=head.dataset.open!, item=head.closest<HTMLElement>('.medicine')!, shown=!open.has(id)
    if (shown) open.add(id)
    else open.delete(id)
    item.classList.toggle('open',shown)
    head.setAttribute('aria-expanded',String(shown))
    item.querySelector<HTMLElement>('.medicine-more')!.hidden=!shown
  }
  draw()
  const asked=splits.find(s=>s.key!==null&&s.key===first)
  if (asked) void cut(asked.key)
  return {cut:(key:string|null)=>{
    const wanted=splits.find(s=>s.key===key)
    if (!wanted) return
    if (wanted.key!==split) void cut(wanted.key)
    else wish++ // already on the page: a comparison still on its way must not replace it
  }}
}
