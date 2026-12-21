import {compile, type Facts, type Answers, type Limit} from './expression.ts'

export type Fact = {name:string,type:'number'|'bool',ask:string,role:string,unit?:string}
export type Rule = {
  id:string, item?:string, label:string, topic:string, kind:'who'|'stage', side:'admit'|'refuse',
  quotes:{page:number,text:string}[], expr:string, settled_by:'both'|'open'|'third'
}
export type Trial = {name:string, rules:Rule[], source_url:string, people_in_trial:number}
export type Bundle = {
  draft?: string, facts:Fact[], trials:Record<string,Trial>,
  uses:{id:string,for_expr:string,for_quotes:string[],trials:string[],target_facts:string[]}[]
}
export type People = {n:number,weight:number[],facts:Record<string,(number|boolean|null)[]>,sample?:boolean}
type Share = number|null
type Group = {n:number,people:number}
type Split = 'age'|'kidney'|'conditions'
type Everywhere = Group & {shut_everywhere_who:Share,shut_everywhere_any:Share,bands?:(Everywhere & {band:string})[]}
type Door = {rule_id:string,shut_alone:Share,shut_in_order:Share,fog_alone:Share,n_shut:number,n_first:number,n_fog:number}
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
type Change = Pick<Limit,'rule_id'|'slot'|'value'>
const numeric=(v:number|boolean|null|undefined) => v==null?null:+v
const share=(g:Group,w:number) => g.n>=30 && g.people>0?w/g.people:null
const empty:Answers={}
function prepare(rule:Rule, changes?:Map<number,number>) {
  const expr=compile(rule.expr,rule.id,changes)
  return {...expr,rule,decide:(get:(name:string)=>number|null,answers:Answers)=>{
    if (rule.settled_by==='open') return 'fog'
    const value=expr.run(get,answers)
    if (value===null) return 'fog'
    return (value===1)===(rule.side==='admit')?'open':'shut'
  }}
}

// TypeScript stand-in for the wasm-bindgen Engine. Public method inputs use the same JSON strings.
export class Engine implements TrialEngine {
  private bundle:Bundle
  private data:People
  private trials=new Map<string,ReturnType<typeof prepare>[]>()
  private groups=new Map<string,number[]>()
  constructor(bundle_json:string,people_json:string) {
    this.bundle=JSON.parse(bundle_json)
    this.data=JSON.parse(people_json)
    const {n,facts,weight}=this.data
    if (!Number.isInteger(n)||weight.length!==n||weight.some(w=>!Number.isInteger(w)||w<0)||
      Object.values(facts).some(column=>column.length!==n)) throw Error('Invalid survey columns')
    for (const [key,trial] of Object.entries(this.bundle.trials))
      this.trials.set(key,trial.rules.map(rule=>prepare(rule)))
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
    for (let i=0;i<n;i++) if (expr.run(k=>numeric(facts[k]?.[i]),empty)===1) rows.push(i)
    this.groups.set(id,rows)
    return rows
  }
  private total(rows:number[]):Group {
    return {n:rows.length,people:rows.reduce((sum,i)=>sum+this.data.weight[i],0)}
  }
  group(id:string) {return this.total(this.rows(id))}
  crowd(id:string,nct:string) {return this.count(id,this.trial(nct))}
  private count(id:string,rules:ReturnType<typeof prepare>[]):Crowd {
    const members=this.rows(id), group=this.total(members)
    const {weight,facts}=this.data
    const first_shut=members.map(()=>-1), who=new Uint8Array(group.n)
    let anyWeight=0,whoWeight=0
    const doors=rules.map(({rule,decide,names},index)=>{
      let alone=0,ordered=0,fog=0,n_shut=0,n_first=0,n_fog=0
      let row=0
      const get=(k:string)=>numeric(facts[k]?.[row])
      const fixed=names.length===0?decide(get,empty):null
      for (let i=0;i<members.length;i++) {
        row=members[i]
        const v=fixed??decide(get,empty), w=weight[row]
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
    return {...group,doors,first_shut,members:[...members],shut_who:share(group,whoWeight),shut_any:share(group,anyWeight)}
  }
  me(nct:string,facts_json:string,answers_json:string):Personal[] {
    const facts:Facts=JSON.parse(facts_json), answers:Answers=JSON.parse(answers_json)
    return this.trial(nct).map(({rule,decide,asks,promises})=>({
      rule_id:rule.id,verdict:decide(k=>numeric(facts[k]),answers),
      asks:asks.filter(k=>!Object.hasOwn(answers,k)), promises:[...promises]
    }))
  }
  limits(nct:string) {return this.trial(nct).flatMap(r=>r.limits.map(l=>({...l})))}
  what_if(id:string,nct:string,changes_json:string) {
    const limits=this.limits(nct), all=new Map<string,Map<number,number>>()
    for (const {rule_id,slot,value} of JSON.parse(changes_json) as Change[]) {
      const map=all.get(rule_id)??new Map<number,number>()
      if (!limits.some(l=>l.rule_id===rule_id&&l.slot===slot)||!Number.isFinite(value)||map.has(slot))
        throw Error('Invalid or duplicate limit')
      map.set(slot,value)
      all.set(rule_id,map)
    }
    return this.count(id,this.trial(nct).map(r=>all.has(r.rule.id)?prepare(r.rule,all.get(r.rule.id)):r))
  }
  everywhere(id:string,split:Split|null):Everywhere {
    const rows=this.rows(id), trials=this.bundle.uses.find(u=>u.id===id)!.trials.map(t=>this.trial(t))
    const tags=new Uint8Array(this.data.n)
    const get=(i:number,k:string)=>numeric(this.data.facts[k]?.[i])
    const indices:number[][]=[[],[],[],[]]
    for (const i of rows) {
      let all=trials.length?3:0
      for (const rules of trials) {
        let flags=0
        for (const r of rules) if (r.decide(k=>get(i,k),empty)==='shut') {
          flags|=r.rule.kind==='who'?3:1
          if (flags===3) break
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
      return {...group,shut_everywhere_who:share(group,sum(2)),shut_everywhere_any:share(group,sum(1))}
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
