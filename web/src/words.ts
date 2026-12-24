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
  return p.verdict==='fog'?'Unknown':p.verdict==='shut'?'Shut':'Open'
}
export const kind=(r:Rule)=>r.kind==='who'?'Who you are':'Stage of illness'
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
const settledBy={both:'Both readers agreed',third:'A third reader settled it',open:'Unsettled, so it shuts nobody out',
  page:'Settled on the page itself'}
// What a corrected rule said before, and why it changed.
export function correction(rule:Rule) {
  const c=rule.corrected
  if (!c) return ''
  return `<div class="correction"><p><b>Corrected after our own check.</b> ${escape(c.why)}</p>${c.from===rule.expr?'':
    `<details><summary>What it said before</summary><code>${escape(c.from)}</code><p>Now</p><code>${escape(rule.expr)}</code></details>`}</div>`
}
export const demand=(r:Rule)=>r.side==='admit'?'You must meet this':'This keeps you out'
// The protocol as a marked-up sheet: its own words in the middle, our count in the margin.
export function readerDoors(trial:Trial,rules:Rule[],c:Crowd) {
  const groups=new Map<string,number[]>()
  rules.forEach((rule,i)=>groups.set(topicOf(rule),[...groups.get(topicOf(rule))??[],i]))
  return [...groups].map(([topic,ids])=>`<details class="topic" open>
    <summary><h2>${escape(topic)}</h2><span>${ids.length} ${ids.length===1?'door':'doors'}</span></summary>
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
        <p class="rule-mark" style="--share:${share.toFixed(1)}%">${alone>0?`<b>${shown}</b><span>shut out by this rule alone${rule.kind==='stage'?'. Counted separately, as a stage of illness':''}</span><i></i>`:
          fog>.995||door&&c.n>0&&door.n_fog===c.n?'<span>The survey cannot tell</span>':
          door&&door.n_shut>0?'<span>Too few people to show a share</span>':'<span>Stops nobody we can see</span>'}</p>
      </section>`
    }).join('')}
  </details>`).join('')
}
export function tally(c:Crowd,i:number) {
  const d=c.doors[i]
  return `${number(d.n_first)} stopped here first. ${number(d.n_shut)} would be shut out by this rule alone. ${number(d.n_fog)} unknown.`
}
export function headline(c:Crowd,sample:boolean,next='') {
  const r=result(c,sample)
  return `<h1>${r.headline}</h1><p>${r.detail}</p>${next}<p class="safety">${safety}</p>`
}
export function stopText(rules:Rule[],i:number) {
  return i<0?'No known stop at a rule about who you are. Unknown rules may still apply.':
    'Your first stop is door '+(i+1)+', '+escape(rules[i].label)+'.'
}
const counted=['','one','two','three','four','five']
export function story(f:Frame,use:Use,trial:Trial,rules:Rule[],c:Crowd,me:Personal[],sample:boolean,
  stop:number,active:boolean,film:boolean) {
  const i=f.index, rule=rules[i], v=me[i], d=c.doors[i]
  const unit=sample?'sample people':'survey participants'
  const book=(left:string,right:string)=>`<div class="book">${escape(left)} <span> / </span> ${escape(right)}</div>`
  if (f.step===0) return `
    <h1>Approved for you.<br>Tested without you.</h1>
    <p class="lead">${sample?number(c.n)+' sample people':'About '+millions(c.people)+' Americans'} fit the label of ${escape(use.brand)} for ${escape(use.use)}. ${use.trials.length>1?`One of its ${counted[use.trials.length]??use.trials.length} main trials`:'Its main trial'}, ${escape(trial.name)}, had ${rules.length} doors.</p>
    <p class="note">Walk through them with ${number(c.n)} ${sample?'sample people':'people from the US health survey'}, and see who is sent home.${!sample&&c.people>0?` The crowd has one figure for every ${number(Math.max(100,Math.round(c.people/350000)*100))} or so of the Americans they stand for.`:''}</p>
    ${film?'':'<p class="cue">Press Play, scroll, or use the arrow keys.</p><p class="cue made">Two AI models read every rule without seeing each other’s answers, and a program did the counting. <button type="button" data-view="proof">How we checked →</button></p>'}`
  if (f.ending) return `${book(use.brand,trial.name)}${headline(c,sample,film?'':'<p class="next"><button type="button" data-view="ask">Take one page to your doctor →</button><button type="button" data-view="whatif">Reopen one of its doors →</button><button type="button" data-view="atlas">See every drug →</button><button type="button" data-view="atlas" data-cut="race">Who is shut out more →</button></p>')}
    ${active?`<p class="your-stop">${stopText(rules,stop)}</p>`:''}`
  if (f.above) return `${book(trial.name,rules.length+' doors')}
    <h1>Those who stayed behind</h1>
    <p class="lead"><strong class="figure">${number(c.first_shut.filter(i=>i!==-1).length)}</strong> of ${number(c.n)} ${unit}. The other ${number(c.first_shut.filter(i=>i===-1).length)} reached the end.</p>
    <p class="note">Each group stands at the first door that shut on it. The survey left questions open for many of those who got through.</p>`
  const stage=rule.kind==='stage'
  const page=pageOf(rule)
  const status=active?'<p class="personal">For you: '+verdict(v).toLowerCase()+
    (stop>=0&&i>stop?'. You stayed at door '+(stop+1)+'.':'')+'</p>':''
  const personalStop=active && i===stop
  const kin=personalStop&&/\bdiabetes\b/.test(rule.expr)?kinOf(use.generic,{diabetes:1}):undefined
  const outcome=personalStop?'This is where you stop.':
    d.n_first>0?'<strong class="figure">'+number(d.n_first)+'</strong> of '+number(c.n)+' '+unit+' stop here.':
      d.n_fog===c.n&&c.n?'The survey cannot tell. Everyone walks on through the mist.':
      d.n_shut===0&&d.n_fog===0?'This door opens for everyone in the group.':
      d.n_fog?'Nobody new is stopped here. For '+number(d.n_fog)+' people the survey cannot say.':'Everyone this door would stop was stopped before it.'
  const offer=v.verdict==='fog'&&v.asks.length>0
  return `${book('Door '+String(i+1).padStart(2,'0'),kind(rule))}
    <h1>${escape(rule.label)}</h1>
    <p class="lead">${outcome}</p>
    ${stage?'<p class="note">A rule about the stage of illness, counted separately.</p>':''}
    ${status}
    <p class="tools">${film?'Protocol p. '+(page??'—'):
      (page===null?'':source(trial,page)+' ')+`<button type="button" data-rule="${i}">${offer?'Answer a question':'Read this rule'}</button>`}</p>
    ${film?'':`<p class="read-by ${rule.settled_by}"><button type="button" data-rule="${i}">${readBy[rule.settled_by]}</button></p>`}
    <span class="sr">${escape(lineOf(rule))}</span>
    ${personalStop?(film?'':'<p class="next"><button type="button" data-view="ask">Take this to my doctor →</button></p>')+'<p class="safety">'+(kin?safety.replace('Later studies may cover people like you.',`${kin.brand}, the same medicine at a lower dose, was tested on ${kin.who}.`):safety)+'</p>':''}`
}
