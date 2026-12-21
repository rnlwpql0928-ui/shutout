export type Facts = Record<string, number | boolean | null>
export type Answers = Record<string, boolean>
export type Limit = {rule_id:string, slot:number, fact:string, op:string, value:number}
// What a person tells us they take. unnamed marks a medicine with no name at all.
export type Medicines = {names:Set<string>, unnamed:boolean}
type Range = [number, number]
type Value = number | Range | null
type Read = (name:string) => number | null
type Run = (get:Read, answers:Answers, medicines:Medicines|null) => Value
type Term = {run:Run, name?:string, slot?:number, number?:number}
const reverse: Record<string,string> = {'<':'>','>':'<','<=':'>=','>=':'<=','==':'=='}

// Salt words after a medicine name. People say "metformin" for "metformin
// hydrochloride", so a name is also remembered with its salt words cut away.
const salts=new Set(['hydrochloride','sodium','potassium','calcium','maleate','besylate','mesylate',
  'succinate','tartrate','fumarate','citrate','acetate','sulfate','phosphate','bromide','chloride',
  'hcl','carbonate'])
export const plain=(text:string)=>text.trim().toLowerCase().replace(/\s+/g,' ')

// One entry can hold several medicines ("a; b"). Each is remembered whole and
// again as every run of words that is not a salt word, so "metformin
// hydrochloride" also answers to "metformin" and "sodium a" to "a".
export function namesOf(entry:string, into=new Set<string>()) {
  for (const part of plain(entry).split(';')) {
    const text=plain(part)
    if (!text) continue
    into.add(text)
    let run:string[]=[]
    for (const word of text.split(' ')) {
      if (!salts.has(word)) {run.push(word); continue}
      if (run.length) into.add(run.join(' '))
      run=[]
    }
    if (run.length) into.add(run.join(' '))
  }
  return into
}
// A whole entry of exactly "?" is a medicine whose name nobody wrote down.
export const isUnnamed=(entry:string)=>entry==='?'

function compare(op:string, a:Value, b:Value): number|null {
  if (a===null || b===null) return null
  const lo = typeof a==='number' ? a : a[0], hi = typeof a==='number' ? a : a[1]
  const min = typeof b==='number' ? b : b[0], max = typeof b==='number' ? b : b[1]
  switch(op) {
    case '<': return hi < min ? 1 : lo >= max ? 0 : null
    case '<=': return hi <= min ? 1 : lo > max ? 0 : null
    case '>': return lo > max ? 1 : hi <= min ? 0 : null
    case '>=': return lo >= max ? 1 : hi < min ? 0 : null
    default: return hi < min || lo > max ? 0 : lo===hi && min===max ? 1 : null
  }
}

export function compile(source:string, id='', changes = new Map<number,number>()) {
  const tokens:string[] = [], pattern = /\s*("(?:[^"\\]|\\.)*"|[a-zA-Z_]\w*|-?\d+(?:\.\d+)?|==|[<>]=?|[(),])/gy
  let i=0, offset=0, slot=0, prescribed=false
  const limits:Limit[]=[], asks:string[]=[]
  const asked=new Set<string>(), promises=new Set<string>(), names=new Set<string>()
  const error = () => new Error('Invalid rule '+id+' near '+(tokens[i] ?? source.slice(offset,offset+16)))
  const remember=(text:string) => {
    if (asked.has(text)) return
    asked.add(text)
    asks.push(text)
  }
  while (offset < source.trimEnd().length) {
    const match = pattern.exec(source)
    if (!match) throw error()
    tokens.push(match[1])
    offset = pattern.lastIndex
  }
  function take(token:string) {
    if (tokens[i] !== token) return false
    i++
    return true
  }
  function need(token:string) { if (!take(token)) throw error() }
  function logical(op:string, parse:()=>Term):Term {
    const first=parse()
    if (tokens[i] !== op) return first
    const parts=[first.run], short=op==='or'?1:0
    while (take(op)) parts.push(parse().run)
    return {run:(get,answers,medicines)=>{
      let result:number|null=1-short
      for (const run of parts) {
        const v=run(get,answers,medicines)
        if (v===short) return short
        if (v===null) result=null
      }
      return result
    }}
  }
  const expr = ():Term => logical('or',()=>logical('and',negate))
  function negate():Term {
    if (take('not')) {
      const child=negate().run
      return {run:(get,answers,medicines)=>{const v=child(get,answers,medicines); return v===null?null:+!v}}
    }
    let left=atom()
    if (!Object.hasOwn(reverse,tokens[i])) return left
    const tests:Run[]=[]
    while (Object.hasOwn(reverse,tokens[i])) {
      const op=tokens[i++], right=atom(), prev=left
      const limit=(fact:Term,num:Term,operator:string)=>{
        if (fact.name && num.slot!==undefined)
          limits.push({rule_id:id,slot:num.slot,fact:fact.name,op:operator,value:num.number!})
      }
      limit(prev,right,op)
      limit(right,prev,reverse[op])
      tests.push((get,answers,medicines)=>compare(op,prev.run(get,answers,medicines),right.run(get,answers,medicines)))
      left=right
    }
    if (tests.length===1) return {run:tests[0]}
    return {run:(get,answers,medicines)=>{
      let result:number|null=1
      for (const test of tests) {
        const v=test(get,answers,medicines)
        if (v===0) return 0
        if (v===null) result=null
      }
      return result
    }}
  }
  function atom():Term {
    if (take('(')) { const term=expr(); need(')'); return term }
    const token=tokens[i++]
    if (!token) throw error()
    if (token==='true'||token==='false') return {run:()=>+(token==='true')}
    if (Number.isFinite(+token)) {
      const n=changes.get(slot)??Number(token)
      return {number:n,slot:slot++,run:()=>n}
    }
    if (!/^[a-zA-Z_]/.test(token)) throw error()
    if (!take('(')) {
      names.add(token)
      return {name:token,run:get=>get(token)}
    }
    if (token==='count') {
      const terms=[expr().run]
      while(take(',')) terms.push(expr().run)
      need(')')
      return {run:(get,answers,medicines)=>{
        let min=0,max=0
        for (const run of terms) {
          const v=run(get,answers,medicines)
          if (v===1) min++
          if (v!==0) max++
        }
        return [min,max]
      }}
    }
    const strings:string[]=[]
    do {
      if (!tokens[i]?.startsWith('"')) throw error()
      strings.push(JSON.parse(tokens[i++]))
    } while (take(','))
    need(')')
    const text=strings[0]
    switch (token) {
      case 'ask':
        remember(text)
        return {run:(_,answers)=>Object.hasOwn(answers,text)?+answers[text]:null}
      case 'promise': promises.add(text); return {run:()=>1}
      case 'judge': case 'vague': return {run:()=>null}
      case 'takes': {
        const wanted=strings.map(plain)
        if (wanted.some(name=>!name)) throw new Error('Rule '+id+' has an empty medicine name')
        const question='Do you take any of these: '+wanted.join(', ')+'?'
        remember(question)
        prescribed=true
        return {run:(_,answers,medicines)=>{
          if (Object.hasOwn(answers,question)) return +answers[question]
          // No list at all: nobody has told us what this person takes.
          if (medicines===null) return null
          if (wanted.some(name=>medicines.names.has(name))) return 1
          // A medicine with no name could be any of them.
          return medicines.unnamed?null:0
        }}
      }
      default: throw error()
    }
  }
  const {run}=expr()
  if (i!==tokens.length) throw error()
  return {run,limits,asks,promises:[...promises],names:[...names],prescribed}
}
