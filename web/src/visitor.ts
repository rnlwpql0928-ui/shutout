import {compile,type Answers,type Facts} from './expression.ts'
import type {Bundle,Crowd,Personal,TrialEngine} from './engine.ts'
import {escape} from './paper.ts'
import {NCT,safety} from './story.ts'
import {quotes,verdict,stopText,tally} from './words.ts'

export function visitor(bundle:Bundle,engine:TrialEngine,crowd:Crowd,changed:(jump?:number)=>void) {
  const trial=bundle.trials[NCT], rules=trial.rules
  const panel=document.querySelector<HTMLDialogElement>('#panel')!
  const form=document.querySelector<HTMLFormElement>('#form')!
  const title=document.querySelector<HTMLElement>('#dialog-title')!
  const contents=document.querySelector<HTMLElement>('#contents')!
  const map=new Map(bundle.facts.map(f=>[f.name,f]))
  const questions=rules.map(rule=>compile(rule.expr))
  let facts:Facts={},answers:Answers={},height:number|null=null
  let results:Personal[]=[],stop=-1,current=-1
  const recompute=()=>{
    results=engine.me(NCT,JSON.stringify(facts),JSON.stringify(answers))
    stop=results.findIndex((p,i)=>p.verdict==='shut'&&rules[i].kind==='who')
  }
  recompute()
  function active() { return Object.values(facts).some(v=>v!=null) || Object.keys(answers).length>0 }
  function pick(text:string,key:string,value:unknown,items=['Yes','No']) {
    return `<label>${escape(text)}<select name="${escape(key)}">
      <option value="">Not answered</option>
      <option value="1" ${value===1||value===true?'selected':''}>${items[0]}</option>
      <option value="0" ${value===0||value===false?'selected':''}>${items[1]}</option>
    </select></label>`
  }
  function field(key:string) {
    const def=map.get(key)
    const text=({age:'Age in years',height:'Height in cm',weight_kg:'Weight in kg',male:'Sex at birth'} as Record<string,string>)[key]??def?.ask??key
    const value=key==='height'?height:facts[key]
    if (def?.type==='bool') return pick(text,key,value,key==='male'?['Male','Female']:undefined)
    const extra=key==='age'?'min="0" step="1"':key==='height'||key==='weight_kg'?'min=".01" step="any"':'step="any"'
    return `<label>${escape(text)}<input type="number" inputmode="decimal" name="${key}" ${extra} value="${value??''}"></label>`
  }
  function open(index=-1) {
    current=index
    if (index<0) {
      title.textContent='Walk with the crowd'
      contents.innerHTML=`<p>Share only what you want. Your answers stay in this tab. Blank answers stay unknown.</p>
        <div class="pair">${['age','male','height','weight_kg'].map(field).join('')}</div>
        ${['pregnant','diabetes','hypertension','high_cholesterol','on_metformin','on_any_diabetes_drug','on_steroid_pills','on_thyroid_hormone'].map(field).join('')}
        <button class="primary" type="submit">Show my walk</button>
        <button type="button" data-reset>Clear my answers</button>
        <p class="safety">${safety}</p>`
    } else {
      const rule=rules[index], me=results[index], expr=questions[index]
      title.textContent='Door '+(index+1)+' · '+rule.label
      const names=new Set(expr.names)
      if (names.delete('bmi')) {names.add('height');names.add('weight_kg')}
      const asks=rule.settled_by==='open'?[]:expr.asks
      const prompt=asks.map((q,i)=>pick(q,'ask'+i,answers[q])).join('')
      const fields=rule.settled_by==='open'?'':[...names].map(field).join('')
      contents.innerHTML=`
        <p id="decision" role="status" class="person">For you · ${verdict(me)}</p>
        <small>${rule.side==='admit'?'You have to meet this rule.':'This rule keeps people out.'}</small>
        ${prompt}${fields}
        ${me.promises.map(text=>'<p>You would have to agree to the following.</p><blockquote>'+escape(text)+'</blockquote>').join('')}
        ${rule.settled_by==='open'?'<p>The reading of this rule is unsettled.</p>':''}
        <p id="unknown"></p>
        <button class="primary" type="submit">Done</button>
        <p>${tally(crowd,index)}</p>
        ${quotes(trial,rule)}<p class="safety">${safety}</p>`
      explain()
    }
    if (!panel.open) panel.showModal()
    panel.scrollTop=0
  }
  function explain() {
    const me=results[current]
    if (!me) return
    contents.querySelector('#decision')!.textContent='For you · '+verdict(me)
    const message=me.verdict==='fog' ?
      me.asks.length?'An unanswered question may change this result.':'Some facts or a judgment are still missing.':''
    contents.querySelector('#unknown')!.textContent=message
  }
  function save() {
    const entries=new FormData(form)
    for(const [key,raw] of entries) {
      const value=raw===''?null:Number(raw)
      if (key==='height') height=value
      else if (key.startsWith('ask')) {
        const q=questions[current].asks[+key.slice(3)]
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
    changed(current<0&&stop>=0?stop:undefined)
  })
  form.addEventListener('click',event=>{
    if ((event.target as HTMLElement).hasAttribute('data-reset')) {
      facts={};answers={};height=null
      recompute();panel.close();changed()
    }
  })
  document.querySelector('#close')!.addEventListener('click',()=>panel.close())
  return {open,active,get results(){return results},get stop(){return stop},
    get description(){return stopText(rules,stop)},
    get body(){return Object.fromEntries(Object.entries(facts).filter(([,v])=>v!=null).map(([k,v])=>[k,Number(v)]))}}
}
