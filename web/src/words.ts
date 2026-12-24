import type {Crowd,Personal,Rule,Trial,Use} from './engine.ts'
import {readBy} from './readings.ts'
import {kinOf} from './kin.ts'
import {escape, joined, lineOf, pageOf} from './paper.ts'
import {number,result,safety,type Frame} from './story.ts'
import {floor,millions} from './atlas.ts'

export function source(trial:Trial,page:number) {
  if (!trial.source_url) return `<span>Protocol p. ${page}</span>`
  return `<a target="_blank" rel="noopener noreferrer" href="${escape(trial.source_url)}#page=${page}">Protocol p. ${page}<span aria-hidden="true"> ↗</span></a>`
}
// Everything the rule rests on, one block for each page it stands on.
export function quotes(trial:Trial,rule:Rule) {
  const pages=[...new Set(rule.quotes.map(q=>q.page))]
  return pages.map(page=>`<blockquote>${escape(joined(rule.quotes.filter(q=>q.page===page)))}</blockquote>${source(trial,page)}`).join('')
}
export function verdict(p:Personal) {
  return p.verdict==='fog'?'Can’t tell':p.verdict==='shut'?'Turned away':'Let through'
}
export const kind=(r:Rule)=>r.kind==='who'?'Who you are':'How ill you are'
const topics:Record<string,string>={
  weight:'Weight',opinion:'Investigator decisions',age:'Age',agreement:'Agreements',
  pregnancy:'Pregnancy and breastfeeding',diabetes:'Diabetes',kidney:'Kidneys',gut:'Digestion',
  other_drugs:'Medicines',other_illness:'Other conditions',mind:'Mental health',
  blood_pressure:'Blood pressure',heart:'Heart',stroke:'Stroke',liver:'Liver',cancer:'Cancer',
  habits:'Habits',blood:'Blood',paperwork:'Study participation',lungs:'Lungs',infection:'Infections',
  cardiovascular:'Heart','recent cardiovascular events':'Heart',laboratory:'Blood',other:'Other conditions',
  adherence:'Study participation',treatment_adherence:'Study participation'
}
export const topicName=(topic:string)=>topics[topic]??topic[0].toUpperCase()+topic.slice(1).replaceAll('_',' ')
export const topicOf=(rule:Rule)=>topicName(rule.topic)
const settledBy={both:'Both AIs read it the same way',third:'The AIs disagreed, a third one decided',open:'Never settled, so it stops nobody here',
  page:'We settled it from the page'}
// What a corrected rule said before, and why it changed.
export function correction(rule:Rule) {
  const c=rule.corrected
  if (!c) return ''
  return `<div class="correction"><p><b>Corrected after our own check.</b> ${escape(c.why)}</p>${c.from===rule.expr?'':
    `<details><summary>What it said before</summary><code>${escape(c.from)}</code><p>Now</p><code>${escape(rule.expr)}</code></details>`}</div>`
}
export const demand=(r:Rule)=>r.side==='admit'?'You had to meet this':'This kept people out'
// The protocol as a marked-up sheet: its own words in the middle, our count in the margin.
export function readerDoors(trial:Trial,rules:Rule[],c:Crowd) {
  const groups=new Map<string,number[]>()
  rules.forEach((rule,i)=>groups.set(topicOf(rule),[...groups.get(topicOf(rule))??[],i]))
  return [...groups].map(([topic,ids])=>`<details class="topic" open>
    <summary><h2>${escape(topic)}</h2><span>${ids.length} ${ids.length===1?'rule':'rules'}</span></summary>
    ${ids.map(i=>{
      const rule=rules[i], page=pageOf(rule), door=c.doors[i], alone=door?.shut_alone??0, fog=door?.fog_alone??0
      const share=alone*100, shown=share>0&&share<.1?'under 0.1%':floor(alone)
      return `<section id="door-${i}" class="rule ${rule.kind}${alone>0?' shuts':''}" tabindex="0" aria-labelledby="title-${i}">
        <p class="rule-n">${i+1}</p>
        <div class="rule-text">
          <h3 id="title-${i}">${escape(rule.label)}</h3>
          <blockquote>${escape(lineOf(rule,420))}</blockquote>
          <p class="rule-meta"><span>${demand(rule)}</span>${page===null?'':source(trial,page)}<span>${settledBy[rule.settled_by]}</span></p>
          <p class="door-tools"><span class="status" data-index="${i}"></span>
          <button type="button" data-rule="${i}">Read the full rule</button></p>
        </div>
        <p class="rule-mark" style="--share:${share.toFixed(1)}%">${alone>0?`<b>${shown}</b><span>turned away by this rule alone${rule.kind==='stage'?'. Counted separately, because it is about how ill they are':''}</span><i></i>`:
          fog>.995||door&&c.n>0&&door.n_fog===c.n?'<span>The survey can’t tell</span>':
          door&&door.n_shut>0?'<span>Too few people to show a share</span>':'<span>Stops nobody, as far as we can see</span>'}</p>
      </section>`
    }).join('')}
  </details>`).join('')
}
export function tally(c:Crowd,i:number) {
  const d=c.doors[i]
  return `${number(d.n_first)} people were stopped here first. This rule alone would turn away ${number(d.n_shut)}. For ${number(d.n_fog)} the survey can’t tell.`
}
export function headline(c:Crowd,sample:boolean,next='') {
  const r=result(c,sample)
  return `<h1>${r.headline}</h1><p>${r.detail}</p>${next}<p class="safety">${safety}</p>`
}
export function stopText(rules:Rule[],i:number) {
  return i<0?'We found no rule about who you are that would have stopped you. Some rules can’t be checked from your answers.':
    'You would have been stopped at rule '+(i+1)+': '+escape(rules[i].label)+'.'
}
const counted=['','one','two','three','four','five']
// The rules that turned the most people away, as bars: the first thing to see on the sheet.
export function busiest(rules:Rule[],c:Crowd,most=5) {
  const top=rules.map((rule,i)=>({rule,i,share:c.doors[i]?.shut_alone??0})).filter(d=>d.rule.kind==='who'&&d.share>0)
    .sort((a,b)=>b.share-a.share||a.i-b.i).slice(0,most)
  if (!top.length) return ''
  return `<section class="busiest"><h2>${top.length===1?'The rule that turned people away':'The rules that turned the most people away'}</h2>
    <ol>${top.map(d=>`<li><button type="button" data-door="${d.i}" style="--share:${(d.share*100).toFixed(1)}%">
      <b>${floor(d.share)}</b><span>${escape(d.rule.label)}</span><i></i></button></li>`).join('')}</ol>
    <p>A full bar would be everyone the label covers. Some people are stopped by more than one rule.</p></section>`
}
export function story(f:Frame,use:Use,trial:Trial,rules:Rule[],c:Crowd,me:Personal[],sample:boolean,
  stop:number,active:boolean,film:boolean) {
  const i=f.index, rule=rules[i], v=me[i], d=c.doors[i]
  const unit=sample?'sample people':'survey participants'
  const book=(left:string,right:string)=>`<div class="book">${escape(left)} <span> / </span> ${escape(right)}</div>`
  if (f.step===0) {
    const many=use.trials.length, behind=many>1?'one of the '+(counted[many]??many)+' trials':'the trial'
    return `
    <h1>Approved for you.<br>Tested without you.</h1>
    ${c.shut_who==null?'':`<p class="toll"><strong><small>at least</small>${Math.floor(c.shut_who*100)}</strong>
      <span>in 100 people on the ${escape(use.brand)} label couldn’t have joined ${escape(trial.name)}, ${behind} behind it.</span></p>`}
    <p class="lead">This is the ${escape(use.brand)} label for ${escape(use.use)}. ${sample?number(c.n)+' sample people':'About '+millions(c.people)+' Americans'} fit it. The trial had ${rules.length} rules about who could join.</p>
    ${film?'':`<p class="go"><button type="button" data-go>See who gets turned away</button><button type="button" data-me>Would I get in?</button></p>
    <p class="cue">${!sample&&c.people>0?`Each figure stands for about ${number(Math.max(100,Math.round(c.people/350000)*100))} Americans. `:''}<button type="button" data-view="proof">How we counted →</button></p>`}`
  }
  if (f.ending) return `${book(use.brand,trial.name)}${headline(c,sample,film?'':'<p class="next"><button type="button" data-view="ask">Get a page for your doctor →</button><button type="button" data-view="whatif">What if a rule were different? →</button><button type="button" data-view="atlas">See all the drugs →</button><button type="button" data-view="atlas" data-cut="race">Compare by race →</button></p>')}
    ${active?`<p class="your-stop">${stopText(rules,stop)}</p>`:''}`
  if (f.above) return `${book(trial.name,rules.length+' rules')}
    <h1>Where they were stopped</h1>
    <p class="lead"><strong class="figure">${number(c.first_shut.filter(i=>i!==-1).length)}</strong> of ${number(c.n)} ${unit} were turned away. The other ${number(c.first_shut.filter(i=>i===-1).length)} got past every rule we could check.</p>
    <p class="note">Each group stands at the first rule that stopped it.</p>`
  const stage=rule.kind==='stage'
  const page=pageOf(rule)
  const status=active?'<p class="personal">For you: '+verdict(v).toLowerCase()+
    (stop>=0&&i>stop?'. You were already stopped at rule '+(stop+1)+'.':'')+'</p>':''
  const personalStop=active && i===stop
  const kin=personalStop&&/\bdiabetes\b/.test(rule.expr)?kinOf(use.generic,{diabetes:1}):undefined
  const outcome=personalStop?'This rule would have stopped you.':
    d.n_first>0?'<strong class="figure">'+number(d.n_first)+'</strong> of '+number(c.n)+' '+unit+' are turned away here.':
      d.n_fog===c.n&&c.n?'The survey can’t tell, so everyone walks on.':
      d.n_shut===0&&d.n_fog===0?'This rule stops nobody here.':
      d.n_fog?'Nobody new is stopped here. For '+number(d.n_fog)+' people the survey can’t tell.':'Everyone this rule would stop is already out.'
  const offer=v.verdict==='fog'&&v.asks.length>0
  const still=c.n-c.doors.slice(0,i+1).reduce((n,door)=>n+door.n_first,0)
  return `${book('Rule '+(i+1)+' of '+rules.length,kind(rule))}
    <h1>${escape(rule.label)}</h1>
    <p class="lead">${outcome}</p>
    ${personalStop||!c.n?'':`<p class="still" style="--still:${(still/c.n*100).toFixed(1)}%"><i aria-hidden="true"></i><span>${number(still)} still in, ${number(c.n-still)} out</span></p>`}
    ${stage?'<p class="note">This one is about how ill you are, so we count it separately.</p>':''}
    ${status}
    <p class="tools">${film?'Protocol p. '+(page??'—'):
      (page===null?'':source(trial,page)+' ')+`<button type="button" data-rule="${i}">${offer?'Answer a question':'Read this rule'}</button>`}</p>
    ${film?'':`<p class="read-by ${rule.settled_by}"><button type="button" data-rule="${i}">${readBy[rule.settled_by]}</button></p>`}
    <span class="sr">${escape(lineOf(rule))}</span>
    ${personalStop?(film?'':'<p class="next"><button type="button" data-view="ask">Get a page for my doctor →</button></p>')+'<p class="safety">'+(kin?safety.replace('Later studies may cover people like you.',`${kin.brand}, the same medicine at a lower dose, was tested on ${kin.who}.`):safety)+'</p>':''}`
}
