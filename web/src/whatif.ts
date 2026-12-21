import type {Bundle, Crowd, Rule, Share, Trial, TrialEngine, Use} from './engine.ts'
import type {Limit} from './expression.ts'
import {bar, cohort, percent} from './atlas.ts'
import {escape, lineOf, pageOf} from './paper.ts'
import {number,safety} from './story.ts'
import {kind,source} from './words.ts'

// A sensible range for each measurement, so a slider never runs off the page.
const ranges:Record<string,[number,number,number]> = {
  age:[18,90,1], egfr:[10,90,5], bmi:[18,55,1], a1c:[5,14,.5],
  systolic_bp:[90,220,5], diastolic_bp:[50,130,5], potassium:[3,6.5,.1], ldl:[40,220,5],
  triglycerides:[50,600,10], hemoglobin:[7,18,.5], platelets:[50,400,10], depression_score:[0,27,1]
}
export function rangeFor(fact:string,value:number) {
  const known=ranges[fact]??[0,Math.max(Number.isFinite(value)?value*2:100,100),1]
  const [lo,hi,step]=known
  if (!Number.isFinite(value)) return {min:lo,max:hi,step}
  return {min:Math.min(lo,value),max:Math.max(hi,value),step}
}
const pretty=(fact:string)=>fact.replaceAll('_x_upper_limit',' × upper limit').replaceAll('_',' ')
const points=(n:number)=>n.toLocaleString('en-US',{maximumFractionDigits:1})
// What a share of a weighted group comes to in people.
const peopleIn=(share:Share,crowd:Crowd)=>share==null?0:share*crowd.people
const headsIn=(share:Share,crowd:Crowd)=>share==null?0:share*crowd.n
const signed=(n:number)=>{
  const rounded=Math.round(n)
  return rounded>0?'+'+number(rounded):rounded<0?'−'+number(-rounded):number(0)
}
const pp=(a:Share,b:Share)=>{
  if (a==null||b==null) return ''
  const d=+(D(b)-D(a)).toFixed(1)
  return d===0?'no change':(d>0?'+':'−')+points(Math.abs(d))+' points'
}
const D=(share:Share)=>share==null?0:share*100

type Change={rule_id:string,slot:number,value:number}
type Placed={rule:Rule, door:number, limits:Limit[], crowd:Crowd['doors'][number]}

export function mountWhatif(host:HTMLElement, bundle:Bundle, engine:TrialEngine) {
  let use:Use|undefined, nct='', trial:Trial|undefined
  let crowd:Crowd|undefined, names:string[]=[]
  const changes=new Map<string,number>()
  let reopened:Crowd|undefined
  let pending=0

  function place() {
    if (!crowd||!trial?.rules) return [] as Placed[]
    const limits=engine.limits(nct)
    const byRule=new Map<string,Limit[]>()
    for (const limit of limits) {
      const list=byRule.get(limit.rule_id)??[]
      list.push(limit)
      byRule.set(limit.rule_id,list)
    }
    return trial.rules
      .map((rule,index)=>({rule,door:index,limits:byRule.get(rule.id)??[],crowd:crowd!.doors[index]}))
      .filter(row=>row.limits.length>0&&row.crowd)
      .sort((a,b)=>b.crowd.n_shut-a.crowd.n_shut||a.door-b.door)
  }

  function request() {
    if (pending) return
    pending=requestAnimationFrame(()=>{pending=0;apply()})
  }
  function apply() {
    if (!use||!crowd) return
    const list:Change[]=[]
    for (const [key,value] of changes) {
      const [rule_id,slot]=key.split('|')
      list.push({rule_id,slot:Number(slot),value})
    }
    try {
      reopened=list.length?engine.what_if(use.id,nct,JSON.stringify(list)):crowd
    } catch(error) {
      console.warn('The what-if reading failed.',error)
      reopened=crowd
    }
    summary()
    diff()
  }

  function summary() {
    const box=host.querySelector<HTMLElement>('#whatif-summary')
    if (!box||!crowd||!reopened) return
    const before=crowd, after=reopened
    const backWho=peopleIn(before.shut_who,before)-peopleIn(after.shut_who,before)
    const backAny=peopleIn(before.shut_any,before)-peopleIn(after.shut_any,before)
    const heads=Math.round(headsIn(before.shut_who,before)-headsIn(after.shut_who,before))
    const anyHeads=Math.round(headsIn(before.shut_any,before)-headsIn(after.shut_any,before))
    box.innerHTML=`
      <dl class="whatif-pair">
        <div><dt>Shut out by who they are</dt>
          <dd><b>${percent(before.shut_who)}</b><span aria-hidden="true">→</span><b class="after">${percent(after.shut_who)}</b>
            <em>${pp(before.shut_who,after.shut_who)}</em></dd></div>
        <div><dt>Shut out by any door</dt>
          <dd><b>${percent(before.shut_any)}</b><span aria-hidden="true">→</span><b class="after">${percent(after.shut_any)}</b>
            <em>${pp(before.shut_any,after.shut_any)}</em></dd></div>
      </dl>
      <p class="let-in">People let back in:
        <strong>${signed(backWho)} Americans</strong> and
        <strong>${signed(heads)} survey participants</strong> on the rule about who they are.</p>
      <p class="note">Counting stage rules too: ${signed(backAny)} Americans and ${signed(anyHeads)} survey participants.</p>`
  }

  function diff() {
    const box=host.querySelector<HTMLElement>('#whatif-diff')
    if (!box||!crowd||!reopened) return
    const rows=crowd.doors.map((d,i)=>{
      const afterDoor=reopened?.doors[i]
      if (!afterDoor) return null
      const then=d.n_shut, now=afterDoor.n_shut
      return then===now?null:{door:i,name:names[i]??'' ,then,now}
    }).filter((row):row is {door:number,name:string,then:number,now:number}=>row!==null)
    if (!rows.length) {
      box.innerHTML=`<p class="note">No door has moved yet. Drag a threshold to reopen one.</p>`
      return
    }
    box.innerHTML=`<h3>Which doors moved</h3>
      <ul class="moved">${rows.map(r=>`<li>
        <span>Door ${r.door+1} · ${escape(r.name)}</span>
        <b>${number(r.then)} → ${number(r.now)}</b>
        <em>${signed(r.now-r.then)}</em></li>`).join('')}</ul>`
  }

  function row(placed:Placed) {
    const {rule,door,crowd:counts}=placed
    const page=pageOf(rule)
    const quote=lineOf(rule)
    const sliders=placed.limits.map(limit=>{
      const key=limit.rule_id+'|'+limit.slot
      const value=changes.get(key)??limit.value
      const {min,max,step}=rangeFor(limit.fact,limit.value)
      const id='limit-'+limit.slot+'-'+rule.id.replaceAll(/[^\w-]/g,'')
      const name=pretty(limit.fact)
      return `<div class="limit">
        <label for="${id}">${escape(name)} <em>${escape(limit.op)}</em></label>
        <input type="range" id="${id}" data-limit="${escape(key)}" data-value="${limit.value}"
          min="${min}" max="${max}" step="${step}" value="${value}"
          aria-label="${escape(name)} ${escape(limit.op)} threshold">
        <input type="number" data-limit="${escape(key)}" data-value="${limit.value}"
          min="${min}" max="${max}" step="${step}" value="${value}"
          aria-label="${escape(name)} ${escape(limit.op)} threshold as a number">
        <span class="was">was ${points(limit.value)}</span>
      </div>`
    }).join('')
    return `<li class="limit-row">
      <div class="limit-head">
        <p class="limit-door">Door ${door+1} · ${kind(rule)}</p>
        <h3>${escape(rule.label)}</h3>
        <p class="note">${number(counts.n_shut)} shut out by this rule alone before you change anything.</p>
      </div>
      <div class="limit-body">
        <blockquote>${escape(quote)}</blockquote>
        ${page===null?'':source(trial!,page)}
        ${sliders}
      </div>
    </li>`
  }

  function draw() {
    const matrix=place()
    if (!use||!trial) {host.innerHTML=''; return}
    if (!crowd||!matrix.length) {
      host.innerHTML=`<header class="view-head"><p class="kicker">Reopen a door</p>
        <h1>No door to reopen yet</h1>
        <p class="standfirst">${escape(trial.name)} has no settled rule with a number in it,
        so there is no threshold to move.</p></header>
        <p class="safety">${safety}</p>`
      return
    }
    host.innerHTML=`
      <header class="view-head">
        <p class="kicker">Reopen a door</p>
        <h1>${escape(use.brand)} · ${escape(trial.name)}</h1>
        <p class="standfirst">These are the doors with a threshold that can be moved.
        Slide one and the whole crowd is walked again. The doors are ordered by how many
        ${escape(use.brand)} patients for ${escape(use.use)} each one shut out.</p>
        <p class="note">${number(crowd.n)} survey participants met the label conditions.
        They stand for ${number(crowd.people)} Americans. Doors that shut nobody out come last.</p>
        ${bar(crowd.shut_any)}
        <button type="button" id="whatif-reset">Reset all thresholds</button>
      </header>
      <div id="whatif-summary" class="whatif-summary" role="status" aria-live="polite"></div>
      <div id="whatif-diff" class="whatif-diff"></div>
      <ol class="limit-list">${matrix.map(row).join('')}</ol>
      <p class="note">Every figure here comes from ${number(cohort.people)} NHANES adults weighted to
      ${number(cohort.adults)} US adults. Moving a threshold is what-if arithmetic, not a promise
      about a real trial.</p>
      <p class="safety">${safety}</p>`
    summary();diff()
  }

  // The range and the number box for one threshold always show the same value.
  function sync(key:string,value:number) {
    host.querySelectorAll<HTMLInputElement>('[data-limit]').forEach(input=>{
      if (input.dataset.limit===key && Number(input.value)!==value) input.value=String(value)
    })
  }
  host.oninput=event=>{
    const input=event.target as HTMLInputElement
    const key=input.dataset.limit
    if (!key) return
    const was=Number(input.dataset.value)
    const rawVal=Number(input.value)
    if (!Number.isFinite(rawVal)) return
    const lo=Number(input.min), hi=Number(input.max)
    const value=Number.isFinite(lo)&&Number.isFinite(hi)?Math.min(hi,Math.max(lo,rawVal)):rawVal
    if (value===was) changes.delete(key)
    else changes.set(key,value)
    sync(key,value)
    request()
  }
  host.onclick=event=>{
    if (!(event.target as HTMLElement).closest('#whatif-reset')) return
    changes.clear()
    host.querySelectorAll<HTMLInputElement>('[data-limit]').forEach(input=>{
      input.value=input.dataset.value ?? input.value
    })
    request()
  }

  // Another drug or trial starts from its own thresholds.
  function show(nextUse:Use, nextNct:string) {
    const nextTrial=bundle.trials[nextNct]
    const switching=use?.id!==nextUse.id||nct!==nextNct
    use=nextUse; nct=nextNct; trial=nextTrial
    if (switching) changes.clear()
    try {
      crowd=nextTrial?.rules?.length?engine.crowd(nextUse.id,nextNct):undefined
    } catch(error) {
      console.warn('The crowd could not be counted for this trial.',error)
      crowd=undefined
    }
    names=(nextTrial?.rules??[]).map(rule=>rule.label)
    reopened=crowd
    draw()
  }
  return {show}
}
