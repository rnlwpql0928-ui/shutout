import type {Band,Bundle} from './engine.ts'
import {escape} from './paper.ts'

// Who is shut out more: the count of the atlas again, one group next to another. Made by `shutout gaps`.
export type Axis='race'|'sex'
type Door={nct:string,rule_id:string,share:number,against:number}
export type Gap={band:string,against:string,by:number,low:number,high:number,clear:boolean,door?:Door}
export type Tally={band:string,against:string,of:number,higher:number,clearly_higher:number,clearly_lower:number,
  strict_higher:number,strict_clearly_higher:number,strict_clearly_lower:number,
  same_ages_higher:number,same_ages_clearly_higher:number,same_ages_clearly_lower:number}
export type Gaps={freedom:number,summary:Record<Axis,Tally[]>,uses:Record<string,Record<Axis,{bands:Band[],gaps:Gap[]}>>}

let loaded:Promise<Gaps>|null=null
export function loadGaps() {
  loaded??=fetch('./gaps.json',{credentials:'omit'}).then(response=>{
    if (!response.ok) throw new Error('gaps.json: '+response.status)
    return response.json() as Promise<Gaps>
  }).catch(error=>{loaded=null; throw error})
  return loaded
}

const adults:Record<string,string>={Black:'Black adults',Hispanic:'Hispanic adults',Asian:'Asian adults',White:'white adults',Women:'women',Men:'men'}
export const group=(name:string)=>adults[name]??name

// The two groups the page is about: the first tally of the axis.
export const pair=(gaps:Gaps,axis:Axis)=>gaps.summary[axis][0]
export const gapOf=(gaps:Gaps,axis:Axis,use:string)=>{
  const {band}=pair(gaps,axis)
  return gaps.uses[use]?.[axis].gaps.find(gap=>gap.band===band)
}
// The two groups next to each other, then the rest.
export function bandsOf(gaps:Gaps,axis:Axis,use:string) {
  const {band,against}=pair(gaps,axis), order=[band,against]
  const place=(b:Band)=>order.includes(b.band)?order.indexOf(b.band):order.length
  return [...(gaps.uses[use]?.[axis].bands??[])].sort((a,b)=>place(a)-place(b))
}

// The same comparison counted again in other ways, so that a visitor can see it does not hang on one choice.
function ways(gaps:Gaps,axis:Axis) {
  const [first,...others]=gaps.summary[axis]
  const name=(t:Tally)=>`${t.band}, next to ${axis==='race'?t.against.toLowerCase():group(t.against)}`
  const line=(label:string,of:number,higher:number,clear:number,other:number)=>
    `<tr><th scope="row">${label}</th><td>${higher} of ${of}</td><td>${clear}</td><td>${other}</td></tr>`
  return `<table><thead><tr><td></td><th scope="col">Shut out more often</th><th scope="col">Clearly more</th><th scope="col">Clearly less</th></tr></thead><tbody>
    ${line(name(first),first.of,first.higher,first.clearly_higher,first.clearly_lower)}
    ${line('<span>at the same ages</span>',first.of,first.same_ages_higher,first.same_ages_clearly_higher,first.same_ages_clearly_lower)}
    ${line('<span>without the least certain rules*</span>',first.of,first.strict_higher,first.strict_clearly_higher,first.strict_clearly_lower)}
    ${others.map(t=>line(name(t),t.of,t.higher,t.clearly_higher,t.clearly_lower)).join('')}
  </tbody></table>
  <p class="fine">Number of uses. “Clearly” means the gap is bigger than the survey’s margin of error. *Leaves out the rules on medicines, one day’s blood pressure and our stand-in for type 1 diabetes.</p>`
}

// `widest` is the picture of the use with the biggest gap, drawn by the page that shows it.
export function finding(gaps:Gaps,axis:Axis,widest='') {
  const [first]=gaps.summary[axis]
  return `<div class="finding">
    <h2>In <b>${first.higher} of ${first.of}</b> uses, ${group(first.band)} were shut out more often than ${group(first.against)}.</h2>
    ${widest}
    <div>
      <p>In ${first.clearly_higher} of them the gap is bigger than the survey’s margin of error.
      ${first.clearly_lower?`In ${first.clearly_lower} it is that clear in the other direction.`:'It is never that clear in the other direction.'}</p>
      ${axis==='race'?`<p>None of the rules ask about race. The gap comes from rules such as those on blood pressure, blood sugar, blood tests, kidneys and age,
      which stop some groups more often than others.</p>`:''}
      <p class="fine">We made this count after the others, so it is not one of our four tests. It can’t tell us what causes the gap.
      ${axis==='race'?'People told the survey their own race. Black, white and Asian here mean not Hispanic. People of other or several races are in Everyone only. ':''}A group of fewer than 30 people gets no share.</p>
    </div>
    <div>${ways(gaps,axis)}</div>
  </div>`
}

// Under each medicine: the rule that parts the two groups the most, and whether the survey is big enough to be sure.
export function parting(gaps:Gaps,axis:Axis,use:string,bundle:Bundle,floor:(share:number)=>string) {
  const gap=gapOf(gaps,axis,use)
  if (!gap) return ''
  const trial=gap.door&&bundle.trials[gap.door.nct], rule=trial?.rules?.find(r=>r.id===gap.door!.rule_id)
  return `<div class="parting${gap.clear?' clear':''}"><p><b>${gap.clear?'This gap is bigger than the margin of error.':'The survey is too small to be sure of this gap.'}</b>
    ${rule&&gap.door?`The rule with the widest gap: ${escape(rule.label)} (${escape(trial!.name)}). It stops ${floor(gap.door.share)} of ${group(gap.band)} and ${floor(gap.door.against)} of ${group(gap.against)}.`:''}</p></div>`
}
