import {compile, isUnnamed, namesOf, type Answers, type Facts, type Limit, type Medicines} from './expression.ts'

export type Fact = {name:string,type:'number'|'bool',ask:string,role:string,unit?:string,means?:string,from?:string}
export type Rule = {
  id:string, item?:string, label:string, topic:string, kind:'who'|'stage', side:'admit'|'refuse',
  quotes:{page:number,text:string,shown?:string}[], expr:string, settled_by:'both'|'open'|'third'|'page',
  corrected?:{was:'both'|'open'|'third',from:string,found_by:string,why:string}
}
export type Trial = {
  name:string, title?:string, people_in_trial?:number, source?:string, source_url?:string,
  status?:'read'|'unread', reason?:string, rules?:Rule[], readers?:string[]
}
export type Share = number|null
export type Group = {n:number,people:number}
export type Counts = {
  trials_listed?:number, trials_read?:number,
  trials?:Record<string,Group&{shut_who:Share,shut_any:Share,doors?:Door[]}>,
  everywhere?:Group&{shut_everywhere_who:Share,shut_everywhere_any:Share,shut_everywhere_strict?:Share}
}
export type Use = {
  id:string, brand:string, generic:string, use:string, label_set_id?:string, label_date?:string,
  for_expr:string, for_quotes:string[], target_facts:string[], trials:string[],
  group?:string, left_out?:{nct:string,why:string}[], counts?:Counts
}
export type Bundle = {made?:string, draft?:string, facts:Fact[], uses:Use[], trials:Record<string,Trial>}
export type People = {
  n:number, weight:number[], facts:Record<string,(number|boolean|null)[]>,
  drugs?:string[], takes?:(number[]|null)[], sample?:boolean
}
export type Split = 'age'|'kidney'|'conditions'
export type Band = Group & {band:string,shut_everywhere_who:Share,shut_everywhere_any:Share,shut_everywhere_strict?:Share}
export type Everywhere = Group & {shut_everywhere_who:Share,shut_everywhere_any:Share,shut_everywhere_strict?:Share,bands?:Band[]}
export type Door = {rule_id:string,shut_alone:Share,shut_in_order:Share,fog_alone:Share,n_shut:number,n_first:number,n_fog:number}
export type Crowd = Group & {
  shut_who:Share,shut_any:Share,doors:Door[],first_shut:number[],members:number[]
}
export type Personal = {rule_id:string,verdict:'open'|'shut'|'fog',asks:string[],promises:string[]}
export interface TrialEngine {
  group(use_id:string):Group
  crowd(use_id:string,nct:string):Crowd
  everywhere(use_id:string,split:Split|null):Everywhere
  me(nct:string,facts_json:string,answers_json:string):Personal[]
  limits(nct:string):Limit[]
  what_if(use_id:string,nct:string,changes_json:string):Crowd
}
export type Backend='wasm'|'ts'
type Change = Pick<Limit,'rule_id'|'slot'|'value'>|{rule_id:string,off:boolean}
// Rules that could read differently at the next visit, or that the survey only stands in for,
// are left out of the strict floor. The Rust engine draws the same line.
const firm=(names:string[],prescribed:boolean)=>!prescribed&&!names.some(name=>
  name.startsWith('on_')||name.endsWith('_kinds')||['systolic_bp','diastolic_bp','likely_type1_diabetes'].includes(name))
type Prepared=ReturnType<typeof prepare>
const numeric=(v:number|boolean|null|undefined) => v==null?null:+v
const share=(g:Group,w:number) => g.n>=30 && g.people>0?w/g.people:null
const empty:Answers={}
function prepare(rule:Rule, changes?:Map<number,number>) {
  const expr=compile(rule.expr,rule.id,changes)
  return {...expr,rule,decide:(get:(name:string)=>number|null,answers:Answers,medicines:Medicines|null)=>{
    if (rule.settled_by==='open') return 'fog'
    const value=expr.run(get,answers,medicines)
    if (value===null) return 'fog'
    if (Array.isArray(value)) {
      if (value[0]!==value[1]) return 'fog'
      return (value[0]===1)===(rule.side==='admit')?'open':'shut'
    }
    return (value===1)===(rule.side==='admit')?'open':'shut'
  }}
}
// A survey row lists the medicines a person takes by number. A row that was
// never recorded, or a medicine written as "?", leaves the question open.
function fromRow(row:number[]|null|undefined, name:(index:number)=>string|undefined):Medicines|null {
  if (!Array.isArray(row)) return null
  const names=new Set<string>()
  let unnamed=false
  for (const index of row) {
    const text=name(index)
    if (text===undefined) continue
    if (isUnnamed(text)) {unnamed=true; continue}
    namesOf(text,names)
  }
  return {names,unnamed}
}
// A visitor's own list. An empty list means "I take none of these".
function fromVisitor(raw:unknown):Medicines|null {
  if (raw===null || raw===undefined) return null
  if (!Array.isArray(raw)) throw Error('medicines: expected a list of names')
  const names=new Set<string>()
  let unnamed=false
  for (const entry of raw) {
    if (typeof entry!=='string') throw Error('medicines: expected a list of names')
    if (isUnnamed(entry)) {unnamed=true; continue}
    namesOf(entry,names)
  }
  return {names,unnamed}
}
export const readable=(trial:Trial|undefined):trial is Trial=>
  !!trial && trial.status!=='unread' && (trial.rules?.length ?? 0)>0

// TypeScript stand-in for the wasm-bindgen Engine. Public method inputs use the same JSON strings.
export class Engine implements TrialEngine {
  private bundle:Bundle
  private data:People
  private trials=new Map<string,Prepared[]>()
  private groups=new Map<string,number[]>()
  private medicines:(Medicines|null)[]
  constructor(bundle_json:string,people_json:string) {
    this.bundle=JSON.parse(bundle_json)
    this.data=JSON.parse(people_json)
    const {n,facts,weight,drugs,takes}=this.data
    if (!Number.isInteger(n)||weight.length!==n||weight.some(w=>!Number.isInteger(w)||w<0)||
      Object.values(facts).some(column=>column.length!==n)) throw Error('Invalid survey columns')
    const names=drugs??[]
    const name=(index:number)=>{const text=names[index]; return text===undefined?undefined:text}
    this.medicines=takes?.length===n?takes.map(row=>fromRow(row,name))
      :Array.from({length:n},()=>null)
    for (const [key,trial] of Object.entries(this.bundle.trials))
      if (readable(trial)) this.trials.set(key,trial.rules!.map(rule=>prepare(rule)))
  }
  private trial(nct:string) {
    const rules=this.trials.get(nct)
    if (!rules) throw Error('Unknown trial '+nct)
    return rules
  }
  private rows(id:string) {
    const cached=this.groups.get(id)
    if (cached) return cached
    const use=this.bundle.uses.find(u=>u.id===id)
    if (!use) throw Error('Unknown use '+id)
    const expr=compile(use.for_expr), rows:number[]=[]
    const {n,facts}=this.data
    for (let i=0;i<n;i++) if (expr.run(k=>numeric(facts[k]?.[i]),empty,null)===1) rows.push(i)
    this.groups.set(id,rows)
    return rows
  }
  private total(rows:number[]):Group {
    return {n:rows.length,people:rows.reduce((sum,i)=>sum+this.data.weight[i],0)}
  }
  group(id:string) {return this.total(this.rows(id))}
  crowd(id:string,nct:string) {return this.count(id,this.trial(nct))}
  private count(id:string,rules:Prepared[]):Crowd {
    const members=this.rows(id), group=this.total(members)
    const {weight,facts}=this.data
    const first_shut=members.map(()=>-1), who=new Uint8Array(group.n)
    let anyWeight=0,whoWeight=0
    const doors=rules.map(({rule,decide,names,prescribed},index)=>{
      let alone=0,ordered=0,fog=0,n_shut=0,n_first=0,n_fog=0
      let row=0
      const get=(k:string)=>numeric(facts[k]?.[row])
      // A rule that reads no survey column is the same verdict for everyone in the group.
      const fixed=names.length===0&&!prescribed?decide(get,empty,null):null
      for (let i=0;i<members.length;i++) {
        row=members[i]
        const v=fixed??decide(get,empty,this.medicines[row]??null), w=weight[row]
        if (v==='fog') {fog+=w; n_fog++}
        if (v!=='shut') continue
        n_shut++
        alone+=w
        if (first_shut[i]===-1) {
          first_shut[i]=index
          n_first++
          ordered+=w
          anyWeight+=w
        }
        if (rule.kind==='who'&&!who[i]) {who[i]=1; whoWeight+=w}
      }
      return {rule_id:rule.id,shut_alone:share(group,alone),shut_in_order:share(group,ordered),
        fog_alone:share(group,fog),n_shut,n_first,n_fog}
    })
    return {...group,shut_who:share(group,whoWeight),shut_any:share(group,anyWeight),
      doors,first_shut,members:[...members]}
  }
  me(nct:string,facts_json:string,answers_json:string):Personal[] {
    const facts:Facts=JSON.parse(facts_json), answers:Answers=JSON.parse(answers_json)
    const medicines=fromVisitor((facts as unknown as Record<string,unknown>).medicines)
    return this.trial(nct).map(({rule,decide,asks,promises})=>({
      rule_id:rule.id, verdict:decide(k=>numeric(facts[k]),answers,medicines),
      asks:asks.filter(k=>!Object.hasOwn(answers,k) && !(medicines!==null && k.startsWith('Do you take any of these: '))), promises:[...promises]
    }))
  }
  limits(nct:string) {return this.trial(nct).flatMap(r=>r.limits.map(l=>({...l})))}
  what_if(id:string,nct:string,changes_json:string) {
    const limits=this.limits(nct), all=new Map<string,Map<number,number>>(), opened=new Set<string>()
    for (const change of JSON.parse(changes_json) as Change[]) {
      if ('off' in change) {
        if (!this.trial(nct).some(r=>r.rule.id===change.rule_id)) throw Error('Unknown rule '+change.rule_id)
        if (change.off) opened.add(change.rule_id)
        continue
      }
      const {rule_id,slot,value}=change
      const map=all.get(rule_id)??new Map<number,number>()
      if (!limits.some(l=>l.rule_id===rule_id&&l.slot===slot)||!Number.isFinite(value)||map.has(slot))
        throw Error('Invalid or duplicate limit')
      map.set(slot,value)
      all.set(rule_id,map)
    }
    return this.count(id,this.trial(nct).map(r=>opened.has(r.rule.id)?{...r,names:[],prescribed:false,decide:()=>'open' as const}:
      all.has(r.rule.id)?prepare(r.rule,all.get(r.rule.id)):r))
  }
  everywhere(id:string,split:Split|null):Everywhere {
    if (split!==null && !['age','kidney','conditions'].includes(split)) throw Error('Unknown split '+split)
    const use=this.bundle.uses.find(u=>u.id===id)
    if (!use) throw Error('Unknown use '+id)
    const rows=this.rows(id)
    // Only trials that were actually read can shut anybody out.
    const trials=use.trials.map(t=>this.trials.get(t)).filter((r):r is Prepared[]=>!!r)
      .map(rules=>rules.map(r=>({...r,flags:r.rule.kind!=='who'?1:firm(r.names,r.prescribed)?7:3})))
    const tags=new Uint8Array(this.data.n)
    const get=(i:number,k:string)=>numeric(this.data.facts[k]?.[i])
    const indices:number[][]=[[],[],[],[]]
    for (const i of rows) {
      let all=trials.length?7:0
      for (const rules of trials) {
        let flags=0
        for (const r of rules) if (r.decide(k=>get(i,k),empty,this.medicines[i]??null)==='shut') {
          flags|=r.flags
          if (flags===7) break
        }
        all&=flags
      }
      tags[i]=all
      if (!split) continue
      let band=3
      if (split==='conditions') {
        const vals=['diabetes','hypertension','high_cholesterol'].map(k=>get(i,k))
        const yes=vals.filter(Boolean).length
        band=yes>=2?2:vals.includes(null)?3:yes
      } else {
        const age=split==='age', value=get(i,age?'age':'egfr')
        if (value!==null) band=value<(age?45:30)?0:value<(age?65:60)?1:2
      }
      indices[band].push(i)
    }
    const measure=(ids:number[])=>{
      const group=this.total(ids)
      const sum=(bit:number)=>ids.reduce((n,i)=>n+((tags[i]&bit)?this.data.weight[i]:0),0)
      return {...group,
        shut_everywhere_who:trials.length?share(group,sum(2)):null,
        shut_everywhere_any:trials.length?share(group,sum(1)):null,
        shut_everywhere_strict:trials.length?share(group,sum(4)):null}
    }
    const result:Everywhere=measure(rows)
    if (split) {
      const labels={age:['Under 45','45–64','65 and over'],kidney:['eGFR under 30','eGFR 30–59','eGFR 60 and over'],
        conditions:['None','One','Two or more']}[split]
      result.bands=indices.map((ids,i)=>({band:labels[i]??'Unknown',...measure(ids)}))
    }
    return result
  }
}

type WasmRaw = {
  group(use_id:string):string
  crowd(use_id:string,nct:string):string
  everywhere(use_id:string,split?:string|null):string
  me(nct:string,facts_json:string,answers_json:string):string
  limits(nct:string):string
  what_if(use_id:string,nct:string,changes_json:string):string
}
// The Rust engine answers with JSON text. Wrap it so both engines share one interface.
class WasmTrialEngine implements TrialEngine {
  private inner:WasmRaw
  constructor(inner:WasmRaw) {this.inner=inner}
  group(use_id:string) {return JSON.parse(this.inner.group(use_id)) as Group}
  crowd(use_id:string,nct:string) {return JSON.parse(this.inner.crowd(use_id,nct)) as Crowd}
  everywhere(use_id:string,split:Split|null) {
    return JSON.parse(this.inner.everywhere(use_id,split)) as Everywhere
  }
  me(nct:string,facts_json:string,answers_json:string) {
    return JSON.parse(this.inner.me(nct,facts_json,answers_json)) as Personal[]
  }
  limits(nct:string) {return JSON.parse(this.inner.limits(nct)) as Limit[]}
  what_if(use_id:string,nct:string,changes_json:string) {
    return JSON.parse(this.inner.what_if(use_id,nct,changes_json)) as Crowd
  }
}

// Start the Rust engine, and fall back to the TypeScript reading if it will not start.
export async function createEngine(bundle_json:string,people_json:string):Promise<{engine:TrialEngine,backend:Backend}> {
  try {
    const [module, wasm] = await Promise.all([
      import('./wasm/shutout_engine_wasm.js'),
      import('./wasm/shutout_engine_wasm_bg.wasm?url')
    ])
    await module.default({ module_or_path: wasm.default })
    return {engine:new WasmTrialEngine(new module.Engine(bundle_json,people_json) as unknown as WasmRaw),backend:'wasm'}
  } catch (error) {
    console.warn('The Rust engine could not start, so the TypeScript reading is used instead.',error)
    return {engine:new Engine(bundle_json,people_json),backend:'ts'}
  }
}
