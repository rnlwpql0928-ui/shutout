import {figures} from './ink.ts'
import {clamp,ease} from './story.ts'

// A line of people with a wall standing in it. The wall stands where the share
// of shut-out people ends: everyone to its left was sent home, everyone to its
// right may still walk on. The same picture carries the atlas and the sliders.
export type Wall={share:number|null, strict?:number|null, was?:number|null}
export type Look={
  count:number,   // people drawn, each one an equal part of the group
  rows:number,    // depth of the crowd, back to front
  tall:number,    // height of a front figure, in CSS pixels
  gap:number,     // space the wall takes up in the line
  floor?:boolean  // light on the ground, for the large picture
}

const TILE=[96,192] as const
const tints={
  shut:'#ff846e', loose:'#a85c53', free:'#dfe3df', lit:'#f6e7c6', ghost:'#54626f'
}
type Tint=keyof typeof tints
const dim=(hex:string,by:number)=>'#'+[1,3,5].map(i=>Math.round(parseInt(hex.slice(i,i+2),16)*by).toString(16).padStart(2,'0')).join('')
let sheets:Record<Tint,HTMLCanvasElement>|undefined
function sheet(tint:Tint) {
  if (!sheets) {
    const base=figures()
    sheets=Object.fromEntries(Object.entries(tints).map(([name,colour])=>{
      const flat=(paint:(pen:CanvasRenderingContext2D)=>void)=>{
        const copy=document.createElement('canvas')
        copy.width=base.width; copy.height=base.height
        const pen=copy.getContext('2d')!
        pen.drawImage(base,0,0)
        pen.globalCompositeOperation='source-atop'
        paint(pen)
        return copy
      }
      const edge=flat(pen=>{pen.fillStyle='#0a1018'; pen.fillRect(0,0,base.width,base.height)})
      // Lit from above: every figure is brightest at the head and falls off to the feet.
      const body=flat(pen=>{
        for (let row=0;row<8;row++) {
          const shade=pen.createLinearGradient(0,row*TILE[1],0,(row+1)*TILE[1])
          shade.addColorStop(0,colour); shade.addColorStop(.42,colour); shade.addColorStop(1,dim(colour,.52))
          pen.fillStyle=shade; pen.fillRect(0,row*TILE[1],base.width,TILE[1])
        }
      })
      const sheet=document.createElement('canvas')
      sheet.width=base.width; sheet.height=base.height
      const pen=sheet.getContext('2d')!
      // A dark edge keeps neighbours apart when they stand close.
      for (let turn=0;turn<12;turn++) pen.drawImage(edge,Math.cos(turn*Math.PI/6)*5,Math.sin(turn*Math.PI/6)*5)
      pen.drawImage(body,0,0)
      return [name,sheet]
    })) as Record<Tint,HTMLCanvasElement>
  }
  return sheets[tint]
}
const random=(i:number)=>{const v=Math.sin(91.7+i*127.1)*43758.5453; return v-Math.floor(v)}

export function crowdWall(canvas:HTMLCanvasElement,look:Look) {
  const pen=canvas.getContext('2d')!
  const people=Array.from({length:look.count},(_,i)=>({
    rank:(i+.5)/look.count,
    // Neighbours stand in different rows, so the line reads as a crowd and nobody hides anybody.
    row:(i*(look.rows>4?3:1))%look.rows,
    sway:random(i+400)-.5, tile:Math.floor(random(i+900)*64)
  })).sort((a,b)=>a.row-b.row||a.rank-b.rank)
  let shown:Wall={share:null}, goal:Wall={share:null}, from:Wall={share:null}
  let started=0, running=0, lasts=620
  const still=matchMedia('(prefers-reduced-motion: reduce)')

  // While the wall moves, whoever it passes takes a moment to step by it and change colour.
  function paint(wall:Wall,passing=0) {
    const box=canvas.getBoundingClientRect()
    const w=box.width||canvas.clientWidth, h=box.height||canvas.clientHeight
    if (!w||!h) return
    const dpr=Math.min(devicePixelRatio||1,2)
    if (canvas.width!==Math.round(w*dpr)||canvas.height!==Math.round(h*dpr)) {
      canvas.width=Math.round(w*dpr); canvas.height=Math.round(h*dpr)
    }
    pen.setTransform(dpr,0,0,dpr,0,0)
    pen.clearRect(0,0,w,h)
    const {rows,tall}=look, none=wall.share==null
    const share=none?0:clamp(wall.share!), gap=none?0:look.gap
    const pad=tall*.2, room=w-gap-pad*2
    const past=(rank:number)=>none?0:passing?ease((rank-share)/passing+.5):rank<share?0:1
    const at=(rank:number)=>pad+rank*room+past(rank)*gap
    const edge=pad+share*room+gap/2
    const ground=h-tall*.05, step=(h-tall-6)/Math.max(1,rows-1)
    if (look.floor&&!none) {
      const light=pen.createLinearGradient(edge,0,Math.min(w,edge+w*.62),0)
      light.addColorStop(0,'#f3ddb055'); light.addColorStop(.4,'#d9c29426'); light.addColorStop(1,'#d9c29400')
      pen.fillStyle=light
      pen.beginPath(); pen.moveTo(edge,h*.4); pen.lineTo(w,h*.3); pen.lineTo(w,h); pen.lineTo(edge-tall*.2,h); pen.fill()
      const dark=pen.createLinearGradient(edge,0,Math.max(0,edge-w*.24),0)
      dark.addColorStop(0,'#04090fb0'); dark.addColorStop(1,'#04090f00')
      pen.fillStyle=dark; pen.fillRect(0,h*.3,edge,h*.7)
    }
    const slab=(x:number,alpha:number)=>{
      const top=1, lean=Math.min(7,gap*.24), half=Math.max(1.1,gap*.105)
      pen.globalAlpha=alpha
      const face=pen.createLinearGradient(x-half,0,x+half+lean,0)
      face.addColorStop(0,'#8f9698'); face.addColorStop(.28,'#cfd2ce'); face.addColorStop(.5,'#fbf8ec'); face.addColorStop(1,'#d8d3c2')
      pen.fillStyle=face
      pen.beginPath()
      pen.moveTo(x-half,top+lean*.7); pen.lineTo(x+half+lean,top); pen.lineTo(x+half+lean,h-lean*.5); pen.lineTo(x-half,h); pen.fill()
      pen.fillStyle='#ffffffb8'; pen.fillRect(x+half*.2,top+lean*.4,Math.max(.7,half*.22),h-lean)
      pen.globalAlpha=1
    }
    let raised=none
    const depth=(row:number)=>rows<2?1:row/(rows-1)
    people.forEach((person,index)=>{
      const near=depth(person.row), size=tall*(.66+.34*near)
      const y=ground-(rows-1-person.row)*step*(look.floor?1:.8)
      const x=at(person.rank)+person.sway*(room/look.count)*(look.floor?rows*.7:rows*.32)
      const shut=!none&&person.rank<share
      const strict=wall.strict==null||person.rank<wall.strict
      const back_=wall.was!=null&&!shut&&person.rank<wall.was
      const tint:Tint=none?'ghost':shut?strict?'shut':'loose':back_?'lit':'free'
      // The wall stands in the middle of the crowd: rows behind it are drawn first.
      if (!raised&&near>=.55) {raised=true; slab(edge,1)}
      const width=size*.5, stamp=(name:Tint,alpha:number)=>{
        pen.globalAlpha=(.5+.5*near)*alpha
        pen.drawImage(sheet(name),(person.tile%8)*TILE[0],Math.floor(person.tile/8)*TILE[1],TILE[0],TILE[1],
          x-width/2,y-size,width,size)
        pen.globalAlpha=1
      }
      stamp(tint,shut||back_?1:.82)
      const through=past(person.rank)
      if (passing&&back_&&through<1) stamp('shut',1-through)
      if (index===people.length-1&&!raised) {raised=true; slab(edge,1)}
    })
    if (wall.was!=null&&!none&&Math.abs(wall.was-share)>.002) {
      const x=pad+clamp(wall.was)*room+(wall.was<share?0:gap)
      pen.strokeStyle='#ffffff8c'; pen.lineWidth=1; pen.setLineDash([3,5])
      pen.beginPath(); pen.moveTo(x,2); pen.lineTo(x,h-2); pen.stroke(); pen.setLineDash([])
    }
  }
  const mix=(a:number|null|undefined,b:number|null|undefined,t:number)=>a==null||b==null?b:a+(b-a)*t
  function step(now:number) {
    const t=ease((now-started)/lasts)
    shown={share:mix(from.share,goal.share,t)??null,strict:mix(from.strict,goal.strict,t),was:goal.was}
    paint(shown,t<1?.07:0)
    if (t<1) running=requestAnimationFrame(step)
    else running=0
  }
  // The wall walks to its new place, unless the visitor asked for less motion.
  function set(next:Wall,moving=true) {
    goal=next
    if (!moving||still.matches||shown.share==null||next.share==null) {
      cancelAnimationFrame(running); running=0
      shown=next; paint(shown)
      return
    }
    from=shown; started=performance.now()
    // A long way takes longer, so the eye can follow it.
    lasts=620+1900*Math.abs(next.share-shown.share)
    if (!running) running=requestAnimationFrame(step)
  }
  const watch=new ResizeObserver(()=>paint(shown))
  watch.observe(canvas)
  // Where the wall stands, as a part of the picture's width, for labels beside it.
  function place(share:number) {
    const w=canvas.clientWidth||1, pad=look.tall*.2
    return (pad+clamp(share)*(w-look.gap-pad*2)+look.gap/2)/w
  }
  return {set,place,redraw:()=>paint(shown),dispose() {cancelAnimationFrame(running); watch.disconnect()}}
}
export type CrowdWall=ReturnType<typeof crowdWall>
