import type {Crowd, People, Rule} from './engine.ts'

export const safety='Being shut out of a trial does not mean the drug is wrong for you. Later studies may cover people like you. Please don’t stop taking anything because of this site. Ask your doctor or pharmacist.'
export const number=(n:number)=>n.toLocaleString('en-US')
export const clamp=(v:number)=>Math.max(0,Math.min(1,v))
export function ease(n:number) {const x=clamp(n); return x*x*(3-2*x)}
export function result(c:Crowd,sample:boolean) {
  const share=c.shut_who, any=c.shut_any
  const basis=sample?'sample people':'survey participants'
  return {
    headline:share==null?'Too few people for a share.':
      'At least <em>'+Math.floor(share*100)+' in 100</em> of the '+(sample?'sample ':'')+'people this drug is for couldn’t have joined this trial.',
    detail:share==null?number(c.n)+' '+basis+' fit the label.':
      number(c.n)+' '+basis+' fit the label. '+number(c.first_shut.filter(i=>i<0).length)+' of them got past every rule we could check. '+
      (any!=null&&Math.floor(any*100)>Math.floor(share*100)?
        'If you also count the rules about how ill they are, it is at least '+Math.floor(any*100)+' in 100. ':'')+
      'The survey can’t check every rule, so the true share may be higher.'
  }
}

// How long the camera lingers on each stop. Doors that actually stopped people
// get time to be read; the busiest door gets the longest look.
export function clock(rules:Rule[], crowd:Crowd) {
  const stopping=crowd.doors
    .map((d,i)=>({i,n:d.n_first}))
    .filter(d=>d.n>0 && rules[d.i]?.kind==='who')
    .sort((a,b)=>b.n-a.n||a.i-b.i)
  const slow=new Map<number,number>()
  stopping.slice(0,6).forEach((d,rank)=>slow.set(d.i,rank===0?7.2:4.8))
  const fog=rules.findIndex((rule,i)=>rule.kind==='who' && crowd.n>0 && crowd.doors[i]?.n_fog===crowd.n)
  const beats=[8,...rules.map((rule,i)=>{
    if (rule.kind==='stage') return 1
    const held=slow.get(i)
    if (held) return held
    if (i===fog) return 3.8
    return 1.25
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
  // Nobody stopped anywhere: space the gates out evenly instead of dividing by zero.
  if (!occupied.length) {
    const count=Math.max(1,c.doors.length)
    return c.doors.map((d,i)=>({t:i/count,side:i%2===0?-1:1,count:d.n_first}))
  }
  const anchors=[-1,...occupied,c.doors.length]
  const positions=[0,...occupied.map((_,j)=>(j+.5)/occupied.length),1]
  return c.doors.map((d,i)=>{
    const right=anchors.findIndex(v=>v>=i)
    const ordinal=right-1
    const span=anchors[right]-anchors[ordinal]
    const u=span>0?(i-anchors[ordinal])/span:0
    return {t:positions[ordinal]+(positions[right]-positions[ordinal])*u,
      side:ordinal%2===0?-1:1,count:d.n_first}
  })
}

export type Walker={stop:number,rank:number,total:number,weight:number,age:number|null,male:number|null,
  pregnant:boolean, seed:number, lane:number, depth:number,
  who:boolean,  // first stopped by a rule about who the person is, not about the stage of an illness
  out:boolean,  // drawn as turned away in the opening picture
  side:number}  // the place across the road once the crowd has parted: turned away on the left, the rest on the right
export function walkers(c:Crowd,p:People,rules:Rule[]):Walker[] {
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
  // The opening picture has as many red figures as the count says. Where a rule about the stage of an illness
  // stopped people first, the count alone knows how many of them a rule about who they are would stop as well.
  // With too few people for a share, nobody is red: a picture would give away the share we don't state.
  const share=c.shut_who??0, who=rows.map(idx=>rules[c.first_shut[idx]]?.kind==='who')
  const out=who.map(stopped=>stopped&&c.shut_who!=null)
  // Taken at even steps from all of them, because the first rows stand far off, where nobody is drawn.
  const others=rows.flatMap((idx,i)=>!who[i]&&c.first_shut[idx]>=0?[i]:[])
  const missing=Math.min(others.length,Math.max(0,Math.round(share*n)-who.filter(Boolean).length))
  for(let k=0;k<missing;k++) out[others[Math.floor((k+.5)*others.length/missing)]]=true
  const placed=[0,0]
  return rows.map((idx,i)=>{
    const across=(placed[+out[i]]++*.618033989+random(i+723)*.02)%1
    const stop=c.first_shut[idx],rank=ranks.get(stop)??0
    ranks.set(stop,rank+1)
    const fact=(name:string)=>{const v=p.facts[name]?.[c.members[idx]]; return v==null?null:+v}
    const age=fact('age'),male=fact('male')
    return {stop,rank,total:total.get(stop)!,age,male,weight:fact('weight_kg')??0,
      pregnant:fact('pregnant')===1, seed:random(i+182),lane:(i%49+random(i)*.8)/49-.5,
      depth:(Math.floor(i/49)+random(i+361)*.75)/72, who:who[i], out:out[i],
      side:out[i]?-.5+share*across:-.5+share+(1-share)*across}
  })
}
