import {readable,type Bundle,type Crowd,type Personal,type Rule,type Trial,type TrialEngine,type Use} from './engine.ts'
import {floor} from './atlas.ts'
import {kinOf} from './kin.ts'
import {escape,lineOf,pageOf} from './paper.ts'
import {number} from './story.ts'
import {source,topicOf} from './words.ts'
import type {visitor} from './visitor.ts'

type Who=ReturnType<typeof visitor>
type Door={i:number,rule:Rule,note:string}
type Other={nct:string,trial:Trial,use:Use,shut:Rule[],fog:number,fits?:Rule}
type Found={trial:Trial,nct:string,title:string,doors:Door[],unsure:string}

const join=(list:string[])=>list.length<2?list.join(''):list.slice(0,-1).join(', ')+' and '+list.at(-1)
const things=(n:number,name:string)=>number(n)+' '+name+(n===1?'':'s')

// Who the question is about, in words that stay true whichever side of the rule shut the door.
const mine:Record<string,string>={
  Age:'people my age',Weight:'people of my weight',Kidneys:'people with my kidney results',Heart:'people with my heart history',
  Liver:'people with my liver results','Blood pressure':'people with my blood pressure',Diabetes:'people with my blood sugar',
  'Mental health':'people with my mental health history',Medicines:'people who take what I take',Digestion:'people with my digestive history',
  Lungs:'people with my lung history',Infections:'people with my history of infections',Blood:'people with my blood results',
  Habits:'people with my habits','Other conditions':'people with my other conditions'
}
export function people(rule:Rule|undefined,facts:Record<string,unknown>,label:string) {
  if (!rule||rule.side==='admit'&&topicOf(rule)==='Medicines') return 'people like me'
  // An illness the medicine is for says nothing about this person that the label does not say already.
  const has=(name:string,text:string)=>new RegExp('\\b'+name+'\\b').test(text)
  const yes=(name:string)=>rule.side==='refuse'&&(facts[name]===1||facts[name]===true)&&has(name,rule.expr)&&!has(name,label)
  if (yes('diabetes')) return 'people who have diabetes'
  if (yes('heart_failure')) return 'people who have heart failure'
  if (yes('stroke_ever')) return 'people who have had a stroke'
  if (yes('cancer_ever')) return 'people who have had cancer'
  return mine[topicOf(rule)]??'people like me'
}

// One page to take to a doctor: the label, the trials, the doors, and what to ask.
// An example of what is still open, in the rule's own short name.
const asked=(mine:Personal[],rules:Rule[])=>{
  const i=mine.findIndex((p,i)=>p.verdict==='fog'&&p.asks.length>0&&rules[i].kind==='who'&&rules[i].settled_by!=='open')
  return i<0?'':', such as “'+rules[i].label+'”'
}
export function mountAsk(host:HTMLElement,bundle:Bundle,engine:TrialEngine,who:Who,crowdOf:(use:Use,nct:string)=>Crowd) {
  let use:Use=bundle.uses[0], message=''

  // With answers, the doors that shut on this person. Without, the doors that shut on most people.
  function look(nct:string,most:number):Found {
    const trial=bundle.trials[nct], rules=trial.rules??[], crowd=crowdOf(use,nct)
    const alone=(i:number)=>crowd.doors[i]?.shut_alone??0
    if (!who.active()) {
      const share=crowd.shut_who
      return {trial,nct,unsure:'',
        title:share===null?`${trial.name} had ${things(rules.length,'rule')} about who could join.`:
          `${trial.name} shut out at least ${Math.floor(share*100)} in 100 of the people the label is for.`,
        doors:rules.map((rule,i)=>({rule,i})).filter(d=>d.rule.kind==='who'&&alone(d.i)>0)
          .sort((a,b)=>alone(b.i)-alone(a.i)).slice(0,most)
          .map(d=>({...d,note:'Turns away '+floor(alone(d.i))+' by itself'}))}
    }
    const {facts,answers}=who.input
    const mine=engine.me(nct,facts,answers)
    const shut=rules.map((rule,i)=>({rule,i})).filter(d=>mine[d.i]?.verdict==='shut')
      .sort((a,b)=>+(a.rule.kind==='stage')-+(b.rule.kind==='stage')||a.i-b.i)
    const fog=mine.filter(p=>p.verdict==='fog').length
    return {trial,nct,
      title:shut.length?`${trial.name} would not have let me in.`:`I found no rule of ${trial.name} that shuts me out.`,
      doors:shut.slice(0,most).map(d=>({...d,note:d.rule.kind==='stage'?'About how ill I am':''})),
      unsure:(shut.length>most?`${things(shut.length-most,'more rule')} also ${shut.length-most===1?'shuts':'shut'} me out. `:'')+
        (fog?`${number(fog)} of its ${number(rules.length)} rules could not be checked from my answers${asked(mine,rules)}.`:'')}
  }

  // The other main trials of the same medicine. Did any of them take people like this one?
  function elsewhere(chief:Rule|undefined):Other[] {
    const {facts,answers}=who.input, seen=new Set(use.trials), out:Other[]=[]
    for (const other of bundle.uses) if (other.generic===use.generic) for (const nct of other.trials) {
      const trial=bundle.trials[nct]
      if (seen.has(nct)||!readable(trial)) continue
      seen.add(nct)
      const rules=trial.rules??[], mine=engine.me(nct,facts,answers)
      out.push({nct,trial,use:other,shut:rules.filter((_,i)=>mine[i]?.verdict==='shut'),fog:mine.filter(p=>p.verdict==='fog').length,
        // A rule that asks for the very thing the other trial turned away.
        fits:chief&&rules.find((rule,i)=>rule.side==='admit'&&rule.settled_by!=='open'&&topicOf(rule)===topicOf(chief)&&mine[i]?.verdict!=='shut')})
    }
    return out.sort((a,b)=>a.shut.length-b.shut.length||+!a.fits-+!b.fits)
  }

  function show(next:Use) {
    use=next
    const active=who.active(), known=use.trials.filter(nct=>readable(bundle.trials[nct]))
    const found=known.map(nct=>look(nct,known.length>2?1:known.length>1?2:3))
    const first=active?found.flatMap(f=>f.doors)[0]:undefined
    const chief=active?found.flatMap(f=>f.doors).find(d=>d.rule.kind==='who'):undefined
    const about=people(chief?.rule,who.body,use.for_expr), closed=found.filter(f=>f.doors.length)
    const names=found.length>2?'these trials':!found.length?'its trials':join(found.map(f=>f.trial.name)), label=use.for_quotes[0]??use.use
    // Trials with no door to show share one line, so the page stays a page.
    const clear=active&&found.length>2?found.filter(f=>!f.doors.length):[]
    const shown=found.filter(f=>!clear.includes(f)), room=found.length>2?130:260
    const title=`Which studies tested ${use.brand} on ${about}?`
    const reason=first?`the rule about ${topicOf(first.rule).toLowerCase()}`:'a rule like these'
    const covers=active?who.covered:null
    const others=active&&closed.length?elsewhere(chief?.rule):[], open=others.filter(o=>!o.shut.length), barred=others.filter(o=>o.shut.length)
    // Trials shut by a rule of the same name share a line: "STEP 1, STEP 3 and STEP 4 shut out “Has type 1 or 2 diabetes”."
    const kinds=new Map<string,Other[]>()
    for (const o of barred) {
      const key=o.shut[0].side+o.shut[0].label.toLowerCase()
      kinds.set(key,[...kinds.get(key)??[],o])
    }
    const why=[...kinds.values()].map(list=>{
      const rule=list[0].shut[0], one=list.length===1
      return join(list.map(o=>o.trial.name))+(rule.side==='admit'?one?' asks for ':' ask for ':one?' shuts out ':' shut out ')+'“'+rule.label+'”'
    })
    const best=open[0], kin=active&&closed.length&&closed.length===found.length?kinOf(use.generic,who.body):undefined
    // With a study of people like this one to point at, the trials that would not have taken them either only cost room.
    const place=!others.length||kin&&!best?undefined:best?{
      title:`${best.trial.name} tested the same medicine for ${best.use.use}. I found no rule of it that shuts me out.`,
      rule:best.fits,
      fine:`${best.nct}. ${best.fog?`${number(best.fog)} of its ${number(best.trial.rules!.length)} rules could not be checked from my answers. `:''}It may have used another dose.${open.length>1?' I found no rule that shuts me out in '+join(open.slice(1).map(o=>`${o.trial.name} (${o.use.use})`))+' either.':''}${why.length?' '+why.join('; ')+'.':''}`
    }:{
      title:`${others.length===1?`The other trial of ${use.generic} on this site would not have let me in either`:`None of the other ${others.length} trials of ${use.generic} on this site would have let me in`}.`,
      rule:undefined,fine:why.join('; ')+'.'}
    // The same medicine under another name, tested on people like this one.
    const kinTitle=kin?`${kin.brand} is the same medicine. It was tested on ${kin.who}.`:''
    const kinFine=kin?`${kin.trial} (${kin.nct}): ${number(kin.people)} people, at ${kin.dose}. Its rules are not on this site. From the ${kin.brand} label, ${kin.part}.`:''
    const questions=active&&!closed.length?[
      `What should I know about how ${use.brand} was tested before I ${use.brand==='Paxlovid'?'take':'start or go on taking'} it?`,
      'Is there anything about me that you would check more often?'
    ]:[
      ...(kin?[`What did ${kin.trial} find, and does it hold for me at my dose?`]:best?[`What did ${best.trial.name} find for ${about}, and is it enough to go on?`]:[]),
      `Do the results of ${names} still hold for me? What makes you think so?`,
      `Was ${reason} there to keep people safe, or to keep the study simple?`,
      ...(best||kin?[]:['Is there anything you would check more often, because of this?'])
    ]
    const rows=who.lines
    message=[title,'',`${use.brand}, for ${use.use}. ${covers?'The label covers me. It says':'The label says'}: "${label}".`,
      ...(rows.length?['','About me: '+rows.map(([k,v])=>k+' '+v).join('; ')+'.']:[]),'',
      ...shown.flatMap(f=>[`${f.title} (${f.nct})`,...f.doors.map(d=>`- Rule ${d.i+1}: "${lineOf(d.rule,room)}"${pageOf(d.rule)===null?'':' Protocol p. '+pageOf(d.rule)}`)]),
      ...(kin?['',kinTitle,kinFine+' '+kin.url]:[]),
      ...(place?['',place.title,...(place.rule?[`- It asks for: "${lineOf(place.rule,room)}"${pageOf(place.rule)===null?'':' Protocol p. '+pageOf(place.rule)}`]:[]),place.fine]:[]),
      ...(clear.length?[`I found no rule that shuts me out in ${join(clear.map(f=>f.trial.name))}.`]:[]),'',
      'I would also like to ask:',...questions.map((q,i)=>(i+1)+'. '+q),'','I will not stop or change a medicine because of this page.'].join('\n')

    host.innerHTML=`
      <div class="ask-bar">
        <p>${active?'Filled in from your answers. Nothing here has left this tab.':'Answer a few questions and this page lists the rules that would have kept you out.'}</p>
        <div><button type="button" class="${active?'':'loud'}" data-ask="me">${active?'Change my answers':'Answer the questions'}</button>
        <button type="button" data-ask="copy">Copy as a message</button>
        <button type="button" class="${active?'loud':''}" data-ask="print">Print or save as PDF</button></div>
      </div>
      <div class="letter${shown.length+shown.flatMap(f=>f.doors).length>3?' many':''}${shown.length>4?' most':''}">
        <p class="folio"><span>For my doctor or pharmacist</span><span>${escape(use.brand)} · ${escape(use.use)}</span></p>
        <h1>${escape(title)}</h1>
        <p class="sheet-lead">${covers===true?`The label covers me: it is for “${escape(label)}”.`:`The label says it is for “${escape(label)}”.${covers===false?' From my answers, that does not look like me.':''}`} ${known.length>1?`The ${known.length} main trials behind it had their own rules about who could join.`:'The main trial behind it had its own rules about who could join.'}</p>
        <section class="ask-me"><h2>About me</h2>
          ${rows.length?`<dl>${rows.map(([k,v])=>`<div><dt>${escape(k)}</dt><dd>${escape(v)}</dd></div>`).join('')}</dl>`:
            '<dl class="blank"><div><dt>Age</dt><dd></dd></div><div><dt>My conditions</dt><dd></dd></div><div><dt>My medicines</dt><dd></dd></div></dl>'}
        </section>
        <section class="ask-found"><h2>What the ${known.length>1?'trials say':'trial says'}</h2>
          ${shown.map(f=>`<div class="ask-trial"><div class="ask-head"><h3>${escape(f.title)}</h3><span>${escape(f.nct)}</span></div>
            ${f.doors.map(d=>`<div class="ask-door"><span>${d.i+1}</span><div>
              <blockquote>${escape(lineOf(d.rule,room))}</blockquote>
              <p>${pageOf(d.rule)===null?'':source(f.trial,pageOf(d.rule)!)}${d.note?`<span>${escape(d.note)}</span>`:''}</p></div></div>`).join('')}
            ${f.unsure?`<p class="ask-fine">${escape(f.unsure)}</p>`:''}</div>`).join('')}
          ${clear.length?`<div class="ask-trial"><h3>I found no rule that shuts me out in ${escape(join(clear.map(f=>f.trial.name)))}.</h3>
            ${clear.some(f=>f.unsure)?`<p class="ask-fine">${clear.length===1?'It has':clear.every(f=>f.unsure)?'Each has':'Some have'} rules that could not be checked from my answers.</p>`:''}</div>`:''}
        </section>
        ${kin?`<section class="ask-found ask-other"><h2>Where to look first</h2><div class="ask-trial">
          <h3>${escape(kinTitle)}</h3>
          <p class="ask-fine">${escape(kinFine.replace(/From the .*$/,''))}<a target="_blank" rel="noopener noreferrer" href="${escape(kin.url)}">From the ${escape(kin.brand)} label, ${escape(kin.part)}<span aria-hidden="true"> ↗</span></a></p></div></section>`:''}
        ${place?`<section class="ask-found ask-other"><h2>${best&&!kin?'Where to look first':'Other trials of the same medicine'}</h2><div class="ask-trial">
          <h3>${escape(place.title)}</h3>
          ${place.rule?`<div class="ask-door fits"><span>${best!.trial.rules!.indexOf(place.rule)+1}</span><div><blockquote>${escape(lineOf(place.rule,room))}</blockquote>
            <p>${pageOf(place.rule)===null?'':source(best!.trial,pageOf(place.rule)!)}<span>It asked for this</span></p></div></div>`:''}
          <p class="ask-fine">${escape(place.fine)}</p></div></section>`:''}
        <section class="ask-list"><h2>I would also like to ask</h2>
          <ol>${questions.map(q=>`<li>${escape(q)}</li>`).join('')}</ol>
        </section>
        <p class="ask-foot">This page is not medical advice. A trial that left me out doesn’t tell me whether the medicine would work for me or be safe for me. Later studies may cover people like me. I will not stop or change a medicine because of this page. The quotes are from the trials’ own protocols, on ClinicalTrials.gov. Made with Shut Out.</p>
      </div>`
  }

  host.addEventListener('click',async event=>{
    const button=(event.target as Element).closest<HTMLButtonElement>('[data-ask]')
    if (!button) return
    if (button.dataset.ask==='me') who.open(-1,'Fill in my page')
    else if (button.dataset.ask==='print') window.print()
    else {
      const said=await (async()=>navigator.clipboard.writeText(message))().then(()=>'Copied',()=>'Could not copy')
      button.textContent=said
      setTimeout(()=>{if (button.isConnected) button.textContent='Copy as a message'},1800)
    }
  })
  return {show}
}
