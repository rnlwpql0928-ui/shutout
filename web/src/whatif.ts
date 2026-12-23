import {readable,type Bundle,type Crowd,type Rule,type Share,type Trial,type TrialEngine,type Use} from './engine.ts'
import type {Limit} from './expression.ts'
import {floor,millions,percent} from './atlas.ts'
import {crowdWall,type CrowdWall} from './crowd.ts'
import {escape,lineOf,pageOf} from './paper.ts'
import {number,safety} from './story.ts'
import {source,topicName} from './words.ts'

// A sensible range for each measurement, so a slider never runs off the page.
const ranges:Record<string,[number,number,number]> = {
  age:[18,90,1], egfr:[10,90,5], bmi:[18,60,1], a1c:[5,14,.5],
  systolic_bp:[90,220,5], diastolic_bp:[50,130,5], potassium:[3,6.5,.1], ldl:[40,220,5],
  triglycerides:[50,600,10], hemoglobin:[7,18,.5], platelets:[50,400,10], depression_score:[0,27,1]
}
// The slider must be able to stand exactly where the protocol put it, so the steps get finer until it can.
export function rangeFor(fact:string,value:number) {
  const [lo,hi,wide]=ranges[fact]??[0,Math.max(Number.isFinite(value)?value*2:100,1),value<10?.1:1]
  if (!Number.isFinite(value)) return {min:lo,max:hi,step:wide}
  const min=Math.min(lo,value), fits=(step:number)=>Math.abs((value-min)/step-Math.round((value-min)/step))<1e-6
  const step=[wide,...[5,1,.5,.1,.05,.01,.001].filter(s=>s<wide)].find(fits)??.0001
  return {min,max:Math.max(hi,value),step}
}
const names:Record<string,string>={
  age:'Age',egfr:'Kidney function (eGFR)',bmi:'Body mass index',a1c:'HbA1c, %',
  systolic_bp:'Upper blood pressure',diastolic_bp:'Lower blood pressure',potassium:'Potassium',ldl:'LDL cholesterol',
  triglycerides:'Triglycerides',hemoglobin:'Hemoglobin',platelets:'Platelets',depression_score:'Depression score (PHQ-9)',
  blood_pressure_drug_kinds:'Kinds of blood pressure medicine',diabetes_pill_kinds:'Kinds of diabetes pill'
}
const pretty=(fact:string)=>names[fact]??
  fact.replace(/_x_upper_limit$/,', times the normal limit').replaceAll('_',' ').replace(/^./,c=>c.toUpperCase())
const words:Record<string,string>={'<':'below','<=':'up to','>':'above','>=':'from','==':'exactly'}
const plain=(n:number)=>n.toLocaleString('en-US',{maximumFractionDigits:1})

type Change={rule_id:string,slot:number,value:number}|{rule_id:string,off:true}
type Placed={rule:Rule, door:number, limits:Limit[], shut:number, alone:Share}

export function mountWhatif(host:HTMLElement, bundle:Bundle, engine:TrialEngine) {
  let use:Use|undefined, nct='', trial:Trial|undefined
  let crowd:Crowd|undefined, after:Crowd|undefined
  let wall:CrowdWall|undefined, placed:Placed[]=[], quiet=false
  const moved=new Map<string,number>(), off=new Set<string>()
  let pending=0

  function place():Placed[] {
    if (!crowd||!trial?.rules) return []
    const byRule=new Map<string,Limit[]>()
    for (const limit of engine.limits(nct)) byRule.set(limit.rule_id,[...byRule.get(limit.rule_id)??[],limit])
    return trial.rules
      .map((rule,door)=>({rule,door,limits:byRule.get(rule.id)??[],shut:crowd!.doors[door]?.n_shut??0,alone:crowd!.doors[door]?.shut_alone??0}))
      .filter(row=>row.rule.settled_by!=='open'&&row.rule.kind==='who'&&(row.shut>0||row.limits.length>0))
      .sort((a,b)=>b.shut-a.shut||a.door-b.door)
  }
  function apply() {
    if (!use||!crowd) return
    const list:Change[]=[...off].map(rule_id=>({rule_id,off:true as const}))
    for (const [key,value] of moved) {
      const [rule_id,slot]=key.split('|')
      if (!off.has(rule_id)) list.push({rule_id,slot:Number(slot),value})
    }
    try {
      after=list.length?engine.what_if(use.id,nct,JSON.stringify(list)):crowd
    } catch(error) {
      console.warn('The what-if reading failed.',error)
      after=crowd
    }
    read()
  }
  function request() {
    if (!pending) pending=requestAnimationFrame(()=>{pending=0;apply()})
  }
  // The numbers beside the crowd, and the wall in it.
  function read(moving=true) {
    if (!crowd||!after) return
    const was=crowd.shut_who, now=after.shut_who
    const back=was==null||now==null?0:(was-now)*crowd.people
    const touched=off.size>0||moved.size>0
    wall?.set({share:now,was:touched?was:null},moving)
    const put=(id:string,html:string)=>{const node=host.querySelector('#'+id); if (node) node.innerHTML=html}
    put('wall-share',`<b>${floor(now)}</b> shut out by who they are${touched&&floor(now)!==floor(was)?', '+((now??0)<(was??0)?'down':'up')+' from '+floor(was):''}`)
    put('wall-back',!touched?`Nothing moved yet. As written, ${escape(trial!.name)} shuts out at least ${floor(was)}.`:
      Math.abs(back)<500?'The wall has not moved. The people behind this door are stopped by other doors too.':
      `<b>${millions(Math.abs(back))}</b> Americans ${back>0?'let back in':'more shut out'}`)
    put('wall-any',`Counting rules about the stage of illness too: ${percent(crowd.shut_any)}${touched?' as written, '+percent(after.shut_any)+' now':''}.`)
    const reset=host.querySelector<HTMLButtonElement>('#whatif-reset')
    if (reset) reset.disabled=!touched
    host.querySelectorAll<HTMLElement>('.hinge').forEach(item=>{
      const id=item.dataset.rule_id!, gone=off.has(id)
      item.classList.toggle('off',gone)
      item.querySelector('[data-off]')?.setAttribute('aria-pressed',String(gone))
      item.querySelectorAll<HTMLInputElement>('input').forEach(input=>{input.disabled=gone})
    })
    host.querySelectorAll<HTMLElement>('[data-topic]').forEach(button=>{
      const ids=placed.filter(p=>p.rule.topic===button.dataset.topic&&p.shut>0).map(p=>p.rule.id)
      button.setAttribute('aria-pressed',String(ids.length>0&&ids.every(id=>off.has(id))))
    })
  }

  function slider(limit:Limit) {
    const key=limit.rule_id+'|'+limit.slot, value=moved.get(key)??limit.value
    const {min,max,step}=rangeFor(limit.fact,limit.value)
    const share=(v:number)=>((v-min)/(max-min)*100).toFixed(2)+'%'
    const label=pretty(limit.fact)+' '+(words[limit.op]??limit.op)
    return `<div class="limit" style="--was:${share(limit.value)};--now:${share(value)}">
      <span class="limit-name">${escape(label)}</span>
      <output data-out="${escape(key)}">${plain(value)}</output>
      <span class="ruler"><input type="range" data-limit="${escape(key)}" data-value="${limit.value}"
        min="${min}" max="${max}" step="${step}" value="${value}" aria-label="${escape(label)}"><i></i></span>
      <small>The protocol says ${plain(limit.value)}</small>
    </div>`
  }
  function hinge(row:Placed) {
    const {rule,door,limits,shut,alone}=row, page=pageOf(rule)
    return `<li class="hinge" data-rule_id="${escape(rule.id)}">
      <div class="hinge-page">
        <p class="hinge-top"><span>Door ${door+1}</span><span>${escape(trial!.name)}${page===null?'':', page '+page}</span></p>
        <blockquote>${escape(lineOf(rule,320))}</blockquote>
        ${page===null?'':source(trial!,page)}
      </div>
      <div class="hinge-side">
        <h3>${escape(rule.label)}</h3>
        <p class="hinge-count">${shut?`Shuts out <b>${percent(alone)}</b> on its own, ${number(shut)} of ${number(crowd!.n)} surveyed`:'Stops nobody in this group as written'}</p>
        ${shut?`<button type="button" class="off-switch" data-off="${escape(rule.id)}" aria-pressed="false"><i></i><span>Open this door</span></button>`:''}
        ${limits.map(slider).join('')}
      </div>
    </li>`
  }
  function draw() {
    wall?.dispose(); wall=undefined
    if (!use||!trial) {host.innerHTML=''; return}
    placed=place()
    if (!crowd||!placed.length||crowd.shut_who==null) {
      host.innerHTML=`<header class="view-head"><h1>No door to reopen here</h1>
        <p class="standfirst">${escape(trial.name)} has no rule about who people are that this survey can check.</p></header>
        <p class="safety">${safety}</p>`
      return
    }
    const busy=placed.filter(row=>row.shut>0), idle=placed.filter(row=>row.shut===0)
    const topics=[...new Set(busy.map(row=>row.rule.topic))]
      .map(topic=>({topic,n:busy.filter(row=>row.rule.topic===topic).length}))
      .filter(t=>t.n>1)
    host.innerHTML=`
      <header class="view-head">
        <h1>Open a door. Watch the wall move.</h1>
        <p class="standfirst">${escape(trial.name)} is ${use.trials.length>1?'one of the main trials':'the main trial'} behind ${escape(use.brand)} for ${escape(use.use)}.
        Change one of its rules, and everyone the label covers walks up to it again.</p>
      </header>
      <section class="wall-stage" aria-label="The crowd and the wall">
        <div class="wall-top"><p id="wall-share" role="status"></p><p id="wall-back" aria-live="polite"></p>
          <button type="button" id="whatif-reset">Put every door back</button></div>
        <canvas class="field" aria-hidden="true"></canvas>
      </section>
      ${topics.length?`<div class="topics" role="group" aria-label="Open all doors of one kind">${topics.map(t=>
        `<button type="button" data-topic="${escape(t.topic)}" aria-pressed="false">Open all ${t.n} ${escape(topicName(t.topic).toLowerCase())} doors</button>`).join('')}</div>`:''}
      <ol class="hinges">${busy.map(hinge).join('')}</ol>
      ${idle.length?`<details class="idle"${quiet?' open':''}><summary>${idle.length} more ${idle.length===1?'door':'doors'} with a limit you can move. ${idle.length===1?'It stops':'They stop'} nobody as written.</summary>
        <ol class="hinges">${idle.map(hinge).join('')}</ol></details>`:''}
      <p class="note" id="wall-any"></p>
      <p class="note">${number(crowd.n)} people in the survey fit the label. They stand in for ${number(crowd.people)} Americans.
      This is arithmetic on the written rules. It does not say a wider trial would have been safe.</p>
      <p class="safety">${safety}</p>`
    const canvas=host.querySelector<HTMLCanvasElement>('canvas.field')!
    wall=crowdWall(canvas,{count:innerWidth<700?260:620,rows:7,tall:innerWidth<700?46:64,gap:innerWidth<700?34:62,floor:true})
    read(false)
  }

  function shown(input:HTMLInputElement,value:number) {
    const box=input.closest<HTMLElement>('.limit')!, min=+input.min, max=+input.max
    box.style.setProperty('--now',((value-min)/(max-min)*100).toFixed(2)+'%')
    box.querySelector('output')!.textContent=plain(value)
  }
  host.oninput=event=>{
    const input=event.target as HTMLInputElement, key=input.dataset.limit
    if (!key) return
    const value=Number(input.value)
    if (!Number.isFinite(value)) return
    if (value===Number(input.dataset.value)) moved.delete(key)
    else moved.set(key,value)
    shown(input,value)
    request()
  }
  host.onclick=event=>{
    const target=event.target as HTMLElement
    if (target.closest('#whatif-reset')) {
      moved.clear(); off.clear(); quiet=host.querySelector<HTMLDetailsElement>('.idle')?.open??false
      host.querySelectorAll<HTMLInputElement>('[data-limit]').forEach(input=>{
        input.value=input.dataset.value!
        shown(input,Number(input.dataset.value))
      })
      request()
      return
    }
    const one=target.closest<HTMLElement>('[data-off]')?.dataset.off
    const topic=target.closest<HTMLElement>('[data-topic]')?.dataset.topic
    const ids=one?[one]:topic?placed.filter(p=>p.rule.topic===topic&&p.shut>0).map(p=>p.rule.id):[]
    if (!ids.length) return
    const opening=ids.some(id=>!off.has(id))
    ids.forEach(id=>opening?off.add(id):off.delete(id))
    request()
  }

  // Another drug or trial starts from its own rules.
  function show(nextUse:Use, nextNct:string) {
    if (use?.id===nextUse.id&&nct===nextNct&&host.childElementCount) {wall?.redraw(); return}
    use=nextUse; nct=nextNct; trial=bundle.trials[nextNct]
    moved.clear(); off.clear()
    try {
      crowd=readable(trial)?engine.crowd(use.id,nct):undefined
    } catch(error) {
      console.warn('The crowd could not be counted for this trial.',error)
      crowd=undefined
    }
    after=crowd
    draw()
  }
  return {show}
}
