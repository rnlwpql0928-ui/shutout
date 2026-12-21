export type Facts = Record<string, number | boolean | null>
export type Answers = Record<string, boolean>
export type Limit = {rule_id:string, slot:number, fact:string, op:string, value:number}
type Range = [number, number]
type Value = number | Range | null
type Read = (name:string) => number | null
type Run = (get:Read, answers:Answers) => Value
type Term = {run:Run, name?:string, slot?:number, number?:number}
const reverse: Record<string,string> = {'<':'>','>':'<','<=':'>=','>=':'<=','==':'=='}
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
  let i=0, offset=0, slot=0
  const limits:Limit[]=[], asks = new Set<string>(), promises = new Set<string>(), names = new Set<string>()
  const error = () => new Error('Invalid rule '+id+' near '+(tokens[i] ?? source.slice(offset,offset+16)))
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
    return {run:(get,answers)=>{
      let result:number|null=1-short
      for (const run of parts) {
        const v=run(get,answers)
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
      return {run:(get,answers)=>{const v=child(get,answers); return v===null?null:+!v}}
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
      tests.push((get,answers)=>compare(op,prev.run(get,answers),right.run(get,answers)))
      left=right
    }
    if (tests.length===1) return {run:tests[0]}
    return {run:(get,answers)=>{
      let result:number|null=1
      for (const test of tests) {
        const v=test(get,answers)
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
      return {run:(get,answers)=>{
        let min=0,max=0
        for (const run of terms) {
          const v=run(get,answers)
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
        asks.add(text)
        return {run:(_,answers)=>Object.hasOwn(answers,text)?+answers[text]:null}
      case 'promise': promises.add(text); return {run:()=>1}
      case 'judge': case 'vague': return {run:()=>null}
      // The draft contains drug names without a matching individual-drug column.
      case 'takes': return {run:()=>null}
      default: throw error()
    }
  }
  const {run}=expr()
  if (i!==tokens.length) throw error()
  return {run,limits,asks:[...asks],promises:[...promises],names:[...names]}
}
