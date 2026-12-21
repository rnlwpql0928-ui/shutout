import type {Crowd,Personal,Rule,Trial,Use} from './engine.ts'
import {escape, lineOf, pageOf} from './paper.ts'
import {number,result,safety,type Frame} from './story.ts'

export function source(trial:Trial,page:number) {
  if (!trial.source_url) return `<span>Protocol p. ${page}</span>`
  return `<a target="_blank" rel="noopener noreferrer" href="${escape(trial.source_url)}#page=${page}">Protocol p. ${page}<span aria-hidden="true"> ↗</span></a>`
}
export const quotes=(trial:Trial,rule:Rule)=>rule.quotes.map(q=>
  `<blockquote>${escape(q.text)}</blockquote>${source(trial,q.page)}`).join('')
export function verdict(p:Personal) {
  return p.verdict==='fog'?'Unknown':p.verdict==='shut'?'Shut':'Open'
}
export const kind=(r:Rule)=>r.kind==='who'?'Who you are':'Stage of illness'
const topics:Record<string,string>={
  weight:'Weight',opinion:'Investigator decisions',age:'Age',agreement:'Agreements',
  pregnancy:'Pregnancy and breastfeeding',diabetes:'Diabetes',kidney:'Kidneys',gut:'Digestion',
  other_drugs:'Medicines',other_illness:'Other conditions',mind:'Mental health',
  blood_pressure:'Blood pressure',heart:'Heart',stroke:'Stroke',liver:'Liver',cancer:'Cancer',
  habits:'Habits',blood:'Blood',paperwork:'Study participation'
}
export const topicName=(topic:string)=>topics[topic]??topic.replaceAll('_',' ')
export function readerDoors(trial:Trial,rules:Rule[],c:Crowd) {
  const groups=new Map<string,number[]>()
  rules.forEach((rule,i)=>{
    const ids=groups.get(rule.topic)??[]
    ids.push(i)
    groups.set(rule.topic,ids)
  })
  return [...groups].map(([topic,ids])=>`<details class="topic">
    <summary>${escape(topicName(topic))}<span>${ids.length} ${ids.length===1?'door':'doors'}</span></summary>
    ${ids.map(i=>{
      const rule=rules[i], page=pageOf(rule)
      return `<section id="door-${i}" tabindex="0" aria-labelledby="title-${i}">
        <h3 id="title-${i}">${i+1}. ${escape(rule.label)}</h3>
        <p>${kind(rule)} · ${rule.side==='admit'?'Required for entry':'Reason for exclusion'}</p>
        <p><b>${number(c.doors[i].n_first)}</b> stopped here first.</p>
        <blockquote>${escape(lineOf(rule))}</blockquote>${page===null?'':source(trial,page)}
        <div class="door-tools"><span class="status" data-index="${i}"></span>
        <button type="button" data-rule="${i}">Read the full rule</button></div>
      </section>`
    }).join('')}
  </details>`).join('')
}
export function tally(c:Crowd,i:number) {
  const d=c.doors[i]
  return `${number(d.n_first)} stopped here first. ${number(d.n_shut)} would be shut out by this rule alone. ${number(d.n_fog)} unknown.`
}
export function headline(c:Crowd,sample:boolean) {
  const r=result(c,sample)
  return `<h1>${r.headline}</h1><p>${r.detail}</p><p>${r.end}</p><p class="safety">${safety}</p>`
}
export function stopText(rules:Rule[],i:number) {
  return i<0?'No known stop at a rule about who you are. Unknown rules may still apply.':
    'Your first stop is door '+(i+1)+', '+escape(rules[i].label)+'.'
}
export function story(f:Frame,use:Use,trial:Trial,rules:Rule[],c:Crowd,me:Personal[],sample:boolean,
  stop:number,active:boolean,film:boolean) {
  const i=f.index, rule=rules[i], v=me[i], d=c.doors[i]
  const unit=sample?'sample people':'survey participants'
  const book=(left:string,right:string)=>`<div class="book">${escape(left)} <span> / </span> ${escape(right)}</div>`
  if (f.step===0) return `
    ${book(use.brand,trial.name)}
    <h1>Shut Out</h1>
    <p class="lead">Who is ${escape(use.brand)} for?</p>
    <p class="note"><strong class="figure">${number(c.n)}</strong> ${unit} meet the label conditions for ${escape(use.use)}. ${escape(trial.name)} had ${rules.length} narrower doors.</p>
    ${!sample&&c.people>0?`<p class="unit">Each figure represents about ${number(Math.max(1,Math.round(c.people/3500000)*1000))} people.</p>`:''}
    ${film?'':'<p class="cue">Scroll or use the arrow keys to walk.</p>'}`
  if (f.ending) return `${book(use.brand,trial.name)}${headline(c,sample)}
    ${active?`<p class="your-stop">${stopText(rules,stop)}</p>`:''}`
  if (f.above) return `${book(trial.name,rules.length+' doors')}
    <h1>Those who stayed behind</h1>
    <p class="lead"><strong class="figure">${number(c.first_shut.filter(i=>i===-1).length)}</strong> of ${number(c.n)} ${unit} reached the end.</p>
    <p class="note">Each group stands by its first shut door. The people who walked through mist still have unanswered questions.</p>`
  const stage=rule.kind==='stage'
  const page=pageOf(rule)
  const status=active?'<p class="personal">For you · '+verdict(v)+
    (stop>=0&&i>stop?' · You stayed at door '+(stop+1)+'.':'')+'</p>':''
  const personalStop=active && i===stop
  const outcome=personalStop?'This is your first shut door about who you are.':
    d.n_first>0?'<strong class="figure">'+number(d.n_first)+'</strong> of '+number(c.n)+' '+unit+' stopped here first.':
      d.n_fog===c.n&&c.n?'We can’t tell from these records. Everyone walks through the mist.':
      d.n_shut===0&&d.n_fog===0?'This door opens for everyone in the group.':
      number(d.n_fog)+' unknown. No one stopped here first.'
  const offer=v.verdict==='fog'&&v.asks.length>0
  return `${book('Door '+String(i+1).padStart(2,'0'),kind(rule))}
    <h1>${escape(rule.label)}</h1>
    <p class="lead">${outcome}</p>
    ${stage?'<p class="note">Stage rules are counted separately.</p>':''}
    ${status}
    <p class="tools">${film?'Protocol p. '+(page??'—'):
      (page===null?'':source(trial,page)+' ')+`<button type="button" data-rule="${i}">${offer?'Answer a question':'Read this rule'}</button>`}</p>
    <span class="sr">${escape(lineOf(rule))}</span>
    ${personalStop?'<p class="safety">'+safety+'</p>':''}`
}
