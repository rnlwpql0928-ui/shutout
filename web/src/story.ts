import type {Crowd, People, Rule} from './engine.ts'

export const NCT='NCT04184622', USE='zepbound-weight'
export const safety='Being shut out of a trial does not mean the drug is wrong for you. Later studies may cover people like you. Do not stop a medicine. Ask your doctor or pharmacist.'
export const number=(n:number)=>n.toLocaleString('en-US')
export const clamp=(v:number)=>Math.max(0,Math.min(1,v))
export function ease(n:number) {const x=clamp(n); return x*x*(3-2*x)}
export function result(c:Crowd,sample:boolean) {
  const share=c.shut_who
  const basis=sample?'sample people':'survey participants'
  return {
    headline:share==null?'Too few people for a share.':
      'At least '+Math.floor(share*100)+' in 100 of the '+(sample?'sample ':'')+'people this drug is for could not have joined this trial.',
    detail:number(c.n)+' '+basis+' met the label conditions. '+(share==null?'No share is shown.':
      'Only rules about who you are count here. With stage rules included, at least '+Math.floor(c.shut_any!*100)+' in 100 were shut out.'),
    end:number(c.first_shut.filter(i=>i<0).length)+' reached the end without a known stop. Some rules are still unknown.'
  }
}
export function clock(rules:Rule[]) {
  const beats = [8,...rules.map((r,i)=>{
    if (i===9) return 3.6
    if (r.kind==='stage') return 1.05
    if ([3,5,16,19,28,30,54].includes(i)) return i===30 ? 8 : 5.6
    return 1.32
  }),10,13]
  const starts=[0]
  for (const beat of beats) starts.push(starts.at(-1)!+beat)
  const duration=starts.at(-1)!
  function at(seconds:number) {
    const time=clamp(seconds/duration)*duration
    let step=0
    while (step<beats.length-1 && time>=starts[step+1]) step++
    const phase=(time-starts[step])/beats[step]
    return {step,phase,time,index:step-1,above:step===rules.length+1,ending:step===rules.length+2}
  }
  const cue=(step:number)=>starts[step]+beats[step]*.56
  return {at,starts,beats,duration,cue,last:beats.length-1}
}
export type Frame=ReturnType<ReturnType<typeof clock>['at']>
export function layout(w:number,h:number) {
  const narrow=w/h<1.1
  const width=Math.min(narrow?w*.97:w*.592,h*(narrow?.505:.88))
  const x=narrow?w*.50:w*.694
  const base=narrow?h*.696:h*.704
  const height=width*.635
  const skew=narrow?-.022:-.047
  return {narrow,width,height,x,base,skew,w,h}
}
export type Layout=ReturnType<typeof layout>
export function dolly(f:Frame,stage:boolean) {
  const rise=f.above?ease(f.phase*1.9):f.ending?1:0
  const travel=f.step===0 ? -.06+.09*ease(f.phase) : f.above||f.ending?.03:.03*(2*f.phase-1)
  return {rise,scale:(stage?.84:1)*(1+travel),travel}
}
export function overview(l:Layout,t:number) {
  const {narrow,w,h}=l
  return [w*(narrow?.405+.17*t:.633+.058*t),h*((narrow?.855:.849)-(narrow?.42:.696)*t)]
}

// Leave room for the printed rule at each stop. Unoccupied gates keep their order between stops.
export function stations(c:Crowd) {
  const occupied=c.doors.flatMap((d,i)=>d.n_first>0?[i]:[])
  const anchors=[-1,...occupied,c.doors.length]
  const positions=[0,...occupied.map((_,j)=>(j+.5)/occupied.length),1]
  return c.doors.map((d,i)=>{
    const right=anchors.findIndex(v=>v>=i)
    const ordinal=right-1
    const u=(i-anchors[ordinal])/(anchors[right]-anchors[ordinal])
    return {t:positions[ordinal]+(positions[right]-positions[ordinal])*u,
      side:ordinal%2===0?-1:1,count:d.n_first}
  })
}

export type Walker={stop:number,rank:number,total:number,weight:number,age:number|null,male:number|null,
  pregnant:boolean, seed:number, lane:number, depth:number}
export function walkers(c:Crowd,p:People):Walker[] {
  const total=new Map<number,number>(), ranks=new Map<number,number>()
  const random=(i:number)=>{const v=Math.sin(581.42+i*108.51)*43758.5453;return v-Math.floor(v)}
  // Equal portions of survey weight, in survey order. Keep the original row for each drawing.
  const n=c.people>0?3500:0
  const rows:number[]=[]
  let cursor=0, sum=0
  for(let i=0;i<n;i++){
    const mark=(i+.5)*c.people/n
    while(cursor<c.n-1 && sum+p.weight[c.members[cursor]]<=mark) sum+=p.weight[c.members[cursor++]]
    rows.push(cursor)
    const stop=c.first_shut[cursor]
    total.set(stop,(total.get(stop)??0)+1)
  }
  return rows.map((idx,i)=>{
    const stop=c.first_shut[idx],rank=ranks.get(stop)??0
    ranks.set(stop,rank+1)
    const fact=(name:string)=>{const v=p.facts[name]?.[c.members[idx]]; return v==null?null:+v}
    const age=fact('age'),male=fact('male')
    return {stop,rank,total:total.get(stop)!,age,male,weight:fact('weight_kg')??0,
      pregnant:fact('pregnant')===1, seed:random(i+182),lane:(i%49+random(i)*.8)/49-.5,
      depth:(Math.floor(i/49)+random(i+361)*.75)/72}
  })
}
