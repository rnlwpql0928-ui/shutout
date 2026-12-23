import {compile,type Answers,type Facts} from './expression.ts'
import {readable,type Bundle,type Crowd,type Personal,type Trial,type Rule,type TrialEngine,type Use} from './engine.ts'
import {readMedicines} from './medicines.ts'
import {escape} from './paper.ts'
import {showReadings} from './readings.ts'
import {safety} from './story.ts'
import {quotes,verdict,stopText,tally,correction} from './words.ts'

// "Has a doctor told you that you have diabetes?" becomes "Diabetes".
export function brief(ask:string) {
  const text=ask.replace(/\?$/,'').replace(/^Has a doctor told you that your cholesterol is high$/,'High cholesterol')
    .replace(/^(Has a doctor told you that you have|Have you ever had|Have you had|Do you have|Do you take|Do you use|Are you|What is your|What was your last|What was your|What are your|How many|Do you|Have you) /,'')
    .replace(/^(an?|any) /,'').replace(/,? in [^ ]+$/,'').replace(/ now$/,'')
  return text[0].toUpperCase()+text.slice(1)
}

export function visitor(bundle:Bundle,engine:TrialEngine,initial:{nct:string,trial:Trial,crowd:Crowd,use:Use,drugs:string[]},
  changed:(jump?:number)=>void) {
  const panel=document.querySelector<HTMLDialogElement>('#panel')!
  const form=document.querySelector<HTMLFormElement>('#form')!
  const title=document.querySelector<HTMLElement>('#dialog-title')!
  const contents=document.querySelector<HTMLElement>('#contents')!
  const map=new Map(bundle.facts.map(f=>[f.name,f]))
  let nct=initial.nct, trial=initial.trial, crowd=initial.crowd, use=initial.use
  const named=new Set(initial.drugs.flatMap(name=>name.split('; ')))
  let rules:Rule[]=readable(trial)?trial.rules??[]:[]
  let questions=rules.map(rule=>compile(rule.expr))
  let facts:Facts={},answers:Answers={},height:number|null=null,medicines=''
  let results:Personal[]=[],stop=-1,current=-1
  const taken=()=>medicines.split(',').map(name=>name.trim()).filter(Boolean)
  // Everything we know: what was answered outright, and what the medicine list says where nothing was answered.
  function known():Facts {
    const list=taken(), said=Object.fromEntries(Object.entries(facts).filter(([,v])=>v!=null))
    return list.length?{...readMedicines(list,named).facts,...said}:said
  }
  // What the engine is asked with. A blank medicine list is left out, so those questions stay unknown.
  function input() {
    const list=taken()
    return {facts:JSON.stringify(list.length?{...known(),medicines:readMedicines(list,named).names}:known()),answers:JSON.stringify(answers)}
  }
  // Whether the label itself covers this person, as far as the answers go.
  function covered():boolean|null {
    const now=known(), value=compile(use.for_expr).run(name=>now[name]==null?null:Number(now[name]),answers,null)
    return value===1?true:value===0?false:null
  }
  const recompute=()=>{
    // A trial that has not been read has no rules to answer for.
    if (!rules.length) {results=[];stop=-1;return}
    const asked=input()
    results=engine.me(nct,asked.facts,asked.answers)
    stop=results.findIndex((p,i)=>p.verdict==='shut'&&rules[i]?.kind==='who')
  }
  recompute()
  function active() {
    return Object.values(facts).some(v=>v!=null) || Object.keys(answers).length>0 || medicines.trim()!==''
  }
  function pick(text:string,key:string,value:unknown,items=['Yes','No']) {
    const yes=value===1||value===true, no=value===0||value===false
    const option=(name:string,at:string,on:boolean)=>
      `<label><input type="radio" name="${escape(key)}" value="${at}"${on?' checked':''}><span>${name}</span></label>`
    return `<fieldset class="pick"><legend>${escape(text)}</legend>
      <div>${option(items[0],'1',yes)}${option(items[1],'0',no)}${option('Skip','',!yes&&!no)}</div></fieldset>`
  }
  // The answers as short lines, for the page a visitor can print.
  function lines():[string,string][] {
    const out:[string,string][]=[], no:string[]=[]
    for (const key of ['age','male','bmi']) {
      const value=facts[key]
      if (value==null) continue
      out.push(key==='age'?['Age',String(value)]:key==='male'?['Sex at birth',value?'male':'female']:['Body mass index',Number(value).toFixed(1)])
    }
    for (const [key,value] of Object.entries(facts)) {
      const def=map.get(key)
      if (value==null||!def||['age','male','bmi','weight_kg'].includes(key)) continue
      if (def.type!=='bool') out.push([brief(def.ask),value+(def.unit&&def.unit.length<8?' '+def.unit:'')])
      else if (value) out.push([brief(def.ask),'yes'])
      else no.push(brief(def.ask))
    }
    if (no.length) out.push(['I answered no to',no.map(text=>/^[A-Z][a-z]/.test(text)?text[0].toLowerCase()+text.slice(1):text).join(', ')])
    const list=taken()
    if (list.length) out.push(['Medicines I take',list.join(', ')])
    return out
  }
  // Only what decides a door of this trial is asked, the busiest doors first.
  function telling() {
    const weight=new Map<string,number>()
    rules.forEach((rule,i)=>{
      if (rule.settled_by==='open'||rule.kind!=='who') return
      const share=crowd.doors[i]?.shut_alone??0
      for (const name of questions[i].names) weight.set(name,Math.max(weight.get(name)??0,share))
    })
    // The label comes first: is this medicine for you at all?
    for (const name of compile(use.for_expr).names.filter(name=>map.get(name)?.type==='bool').slice(0,4))
      weight.set(name,1+(weight.get(name)??0))
    for (const name of ['age','male','bmi','height','weight_kg']) weight.delete(name)
    return [...weight].filter(([name])=>map.has(name)).sort((a,b)=>b[1]-a[1]).slice(0,9).map(([name])=>name)
      .sort((a,b)=>+(map.get(a)!.type!=='bool')-+(map.get(b)!.type!=='bool'))
  }
  function field(key:string) {
    const def=map.get(key)
    const text=({age:'Age in years',height:'Height in cm',weight_kg:'Weight in kg',male:'Sex at birth'} as Record<string,string>)[key]??def?.ask??key
    const value=key==='height'?height:facts[key]
    if (def?.type==='bool') return pick(text,key,value,key==='male'?['Male','Female']:undefined)
    const extra=key==='age'?'min="0" step="1"':key==='height'||key==='weight_kg'?'min=".01" step="any"':'step="any"'
    return `<label>${escape(text)}<input type="number" inputmode="decimal" name="${escape(key)}" ${extra} value="${escape(String(value??''))}"></label>`
  }
  function strange() {
    const list=readMedicines(taken(),named).strangers
    return list.length?`<small>We do not know ${escape(list.join(', '))}, so rules about medicines may stay unknown. Try the generic name.</small>`:''
  }
  function open(index=-1,send='Walk to my first shut door') {
    current=index
    if (index<0) {
      title.textContent='Would '+trial.name+' have let you in?'
      const asked=telling(), numbers=asked.filter(name=>map.get(name)!.type!=='bool')
      contents.innerHTML=`<p class="card-lead">Fill in what you like and skip the rest. Nothing you write here leaves this tab.</p>
        <div class="pair">${['age','height','weight_kg'].map(field).join('')}</div>
        ${field('male')}
        ${asked.filter(name=>map.get(name)!.type==='bool').map(field).join('')}
        ${numbers.length?`<p class="card-part">If you know these numbers</p><div class="pair">${numbers.map(field).join('')}</div>`:''}
        <label>Prescription medicines you take, with commas between them<textarea name="medicines" rows="2" spellcheck="false"
          placeholder="metformin, Lipitor">${escape(medicines)}</textarea></label>
        ${strange()}
        <button class="primary" type="submit">${send}</button>
        ${active()?'<button type="button" data-reset>Clear my answers</button>':''}
        <p class="safety">${safety}</p>`
    } else {
      const rule=rules[index], me=results[index], expr=questions[index]
      if (!rule||!expr) return
      title.textContent='Door '+(index+1)+' · '+rule.label
      const names=new Set(expr.names)
      if (names.delete('bmi')) {names.add('height');names.add('weight_kg')}
      const asks=rule.settled_by==='open'?[]:expr.asks
      const prompt=asks.map((q,i)=>pick(q,'ask'+i,answers[q])).join('')
      const fields=rule.settled_by==='open'?'':[...names].map(field).join('')
      contents.innerHTML=`
        ${quotes(trial,rule)}
        <p id="decision" role="status" class="${me.verdict}">For you: ${verdict(me).toLowerCase()}</p>
        <small>${rule.side==='admit'?'You have to meet this rule.':'This rule keeps people out.'}</small>
        ${prompt}${fields}
        ${rule.settled_by!=='open'&&/\bon_|takes\(|_kinds\b/.test(rule.expr)?'<p>This rule is about medicines. It is answered from the medicines you typed in with your answers.</p>':''}
        ${me.promises.map(text=>'<p>You would have to agree to the following.</p><blockquote>'+escape(text)+'</blockquote>').join('')}
        ${rule.settled_by==='open'?'<p>The reading of this rule is unsettled.</p>':''}
        ${correction(rule)}
        <p id="unknown"></p>
        <button class="primary" type="submit">Done</button>
        <p>${tally(crowd,index)}</p>
        <section class="readings" hidden></section><p class="safety">${safety}</p>`
      explain()
      void showReadings(contents.querySelector<HTMLElement>('.readings')!,nct,rule)
    }
    if (!panel.open) panel.showModal()
    panel.scrollTop=0
    contents.querySelector<HTMLElement>('input,button')?.focus({preventScroll:true})
  }
  function explain() {
    const me=results[current]
    if (!me) return
    const decision=contents.querySelector<HTMLElement>('#decision')!
    decision.textContent='For you: '+verdict(me).toLowerCase()
    decision.className=me.verdict
    const message=me.verdict==='fog' ?
      me.asks.length?'An unanswered question may change this result.':'Some facts or a judgment are still missing.':''
    contents.querySelector('#unknown')!.textContent=message
  }
  function save() {
    const entries=new FormData(form)
    for(const [key,raw] of entries) {
      if (key==='medicines') {medicines=typeof raw==='string'?raw:''; continue}
      const value=raw===''?null:Number(raw)
      if (key==='height') height=value
      else if (key.startsWith('ask')) {
        const q=questions[current]?.asks[+key.slice(3)]
        if (q===undefined) continue
        if (value===null) delete answers[q]
        else answers[q]=!!value
      } else facts[key]=value
    }
    if (entries.has('weight_kg')||entries.has('height'))
      facts.bmi=height && facts.weight_kg ? +facts.weight_kg/(height/100)**2:null
    recompute()
  }
  form.addEventListener('input',()=>{
    if (current>=0 && form.checkValidity()) {save();explain();changed()}
  })
  form.addEventListener('submit',event=>{
    event.preventDefault()
    save()
    panel.close()
    changed(current<0&&active()?stop:undefined)
  })
  form.addEventListener('click',event=>{
    if ((event.target as HTMLElement).hasAttribute('data-reset')) {
      facts={};answers={};height=null;medicines=''
      recompute();panel.close();changed()
    }
  })
  document.querySelector('#close')!.addEventListener('click',()=>panel.close())
  // Another drug or trial means new doors. The form listeners above stay as they are.
  function setTrial(next:string, nextTrial:Trial, nextCrowd:Crowd, nextUse:Use) {
    nct=next; trial=nextTrial; crowd=nextCrowd; use=nextUse
    rules=readable(trial)?trial.rules??[]:[]
    questions=rules.map(rule=>compile(rule.expr))
    answers={}
    recompute()
  }
  return {open,active,setTrial,get input(){return input()},get lines(){return lines()},get covered(){return covered()},get results(){return results},get stop(){return stop},
    get description(){return stopText(rules,stop)},
    get body(){return Object.fromEntries(Object.entries(facts).filter(([,v])=>v!=null).map(([k,v])=>[k,Number(v)]))}}
}
