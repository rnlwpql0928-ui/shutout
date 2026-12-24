import type {Rule} from './engine.ts'
import {escape} from './paper.ts'

// What each AI wrote for a rule, before anything was settled. Made by tools/readings.mjs.
// a and b are the rules of the first and the second reader, each as its side and its formula. stuck: the third reader said it could not tell.
type Reading={a:[Rule['side'],string][],b:[Rule['side'],string][],split?:boolean,why?:string,stuck?:boolean}
type Readings=Record<string,{readers:[string,string],rules:Record<string,Reading>}>

let loaded:Promise<Readings>|null=null
function all() {
  loaded??=fetch('./readings.json',{credentials:'omit'}).then(response=>{
    if (!response.ok) throw new Error('readings.json: '+response.status)
    return response.json() as Promise<Readings>
  }).catch(error=>{loaded=null; throw error})
  return loaded
}

// One line for the door itself: how the AIs did on this sentence.
export const readBy={both:'Two AIs read this separately and agreed',third:'Two AIs disagreed here. A third one decided',
  page:'The AIs got this wrong or left it open. We went back to the page',open:'The AIs never settled this one, so it stops nobody'} satisfies Record<Rule['settled_by'],string>

// The formula in words a visitor can read: the same signs, names and questions, without the programmer's punctuation.
export const plain=(expr:string)=>expr.split(/("(?:[^"\\]|\\.)*")/).map((part,i)=>i%2?'“'+part.slice(1,-1)+'”':
  part.replace(/>=/g,'≥').replace(/<=/g,'≤').replace(/_/g,' ').replace(/\s*([≥≤<>])\s*/g,' $1 ')).join('')
  .replace(/\bask\((“[^”]*”)\)/g,'$1').replace(/\bjudge\((“[^”]*”)\)/g,'the investigator decides $1').replace(/\bpromise\((“[^”]*”)\)/g,'you agree to $1').replace(/\bvague\((“[^”]*”)\)/g,'unclear: $1')
  .replace(/\btakes\(\s*(“[^)]*”)\s*\)/g,(_,list:string)=>'takes '+list.slice(1,-1).split(/”\s*,\s*“/).join(' or '))

const wrote=(name:string,rules:Reading['a'])=>`<div><dt>${escape(name)} wrote</dt><dd>${rules.length?
  rules.map(([side,expr])=>`<code><b>${side==='admit'?'let in only if':'keep out if'}</b> ${escape(plain(expr))}</code>`).join(''):'<i>No rule. It passed over this sentence</i>'}</dd></div>`

function outcome(rule:Rule,reading:Reading) {
  if (rule.settled_by==='both') return 'We ran both on all 8,965 adults in the survey and nobody got a different answer, so we kept the rule.'
  const third=reading.why?` It said: “${escape(reading.why.replace(/[.\s]+$/,''))}.”`:''
  if (rule.settled_by==='third') return 'They did not agree, so a third model saw both and the page.'+third
  if (rule.settled_by==='page') {
    if (!reading.split) return 'They agreed, and we still had to change it. The correction above is what we use.'
    const settled='They did not agree, so a third model saw both and the page.'+third
    return rule.corrected?.from===rule.expr?settled+' Even so, the rule was left open at first. Then we went back to the page. The note above says why we kept it.':
      settled+' Then we went back to the page. The correction above is what we use.'
  }
  return (reading.stuck?'They did not agree, and a third model could not settle it.':'They did not agree, and no answer from a third model passed our checks.')+third+' So the rule is still open, and an open rule stops nobody in our count.'
}

// Fills the place kept for it in an open rule. Without the file the rule still works; the place stays empty.
export async function showReadings(place:HTMLElement,nct:string,rule:Rule) {
  const trial=await all().then(data=>data[nct],()=>undefined), reading=trial?.rules[rule.id]
  if (!trial||!reading||!place.isConnected) return
  place.innerHTML=`<h3>How AI read this sentence</h3>
    <dl>${wrote(trial.readers[0],reading.a)}${wrote(trial.readers[1],reading.b)}</dl>
    <p>${outcome(rule,reading)}</p>`
  place.hidden=false
}
