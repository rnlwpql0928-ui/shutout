import {Engine,type Bundle,type People,type TrialEngine} from './engine.ts'
import {createInk,SceneFailure} from './ink.ts'
import {filmControl} from './film.ts'
import {aerial,escape,page,type Light} from './paper.ts'
import {NCT,USE,clock,dolly,ease,layout,number,walkers} from './story.ts'
import {visitor} from './visitor.ts'
import {headline,readerDoors,story,verdict} from './words.ts'

function el<T extends HTMLElement=HTMLElement>(id:string) {return document.getElementById(id) as T}
const params=new URLSearchParams(location.search)
const film=params.get('film')==='1'
const reduced=matchMedia('(prefers-reduced-motion: reduce)')
async function load(file:string) {
  const response=await fetch('./'+file,{credentials:'omit'})
  if (!response.ok) throw Error(file+' could not be read')
  return response.text()
}
function grain() {
  const tile=document.createElement('canvas')
  tile.width=tile.height=170
  const ctx=tile.getContext('2d')!
  const pixels=ctx.createImageData(170,170)
  let seed=327
  for(let i=0;i<pixels.data.length;i+=4) {
    seed=(Math.imul(seed,1664525)+1013904223)>>>0
    pixels.data[i]=pixels.data[i+1]=pixels.data[i+2]=seed>>>24
    pixels.data[i+3]=255
  }
  ctx.putImageData(pixels,0,0)
  el('grain').style.backgroundImage='url('+tile.toDataURL()+')'
}
async function main() {
  const [raw,rows]=await Promise.all([load('bundle.json'),load('people.json')])
  const bundle:Bundle=JSON.parse(raw), people:People=JSON.parse(rows)
  const engine:TrialEngine=new Engine(raw,rows)
  const sample=!!people.sample, trial=bundle.trials[NCT], rules=trial.rules
  const label=bundle.uses.find(use=>use.id===USE)!.for_quotes[0]
  const crowd=engine.crowd(USE,NCT), timeline=clock(rules)
  const paper=el('wall'), sky=el('sky'), canvas=el<HTMLCanvasElement>('ink')
  const rail=el<HTMLInputElement>('position'), panel=el<HTMLDialogElement>('panel')
  const reading=el('reading'), walk=el('walk'), copy=el('story')
  const credit=[sample?'Illustration with sample people':'NHANES · 2017 to March 2020',bundle.draft?'Draft rules · one reading':'',NCT].filter(Boolean).join('   /   ')
  el('credit').textContent=credit
  document.body.classList.toggle('film',film)
  const context=document.createElement('canvas').getContext('2d')
  const measure=(text:string,size:number)=>{
    if (!context) return text.length*size*.54
    context.font=size+'px "Times New Roman",serif'
    return context.measureText(text).width
  }
  const who=visitor(bundle,engine,crowd,jump=>{
    el('profile').textContent=who.active()?'Your answers':'Add yourself'
    invalidate()
    if (mode==='list') {
      updateReader()
      if (jump!==undefined) {
        const section=el('door-'+jump)
        section.closest('details')!.open=true
        section.focus()
      }
    } else if (jump!==undefined) go(jump+1)
    else draw()
  })

  let renderer:ReturnType<typeof createInk>|undefined
  let reason='',drawn=false
  let mode:'list'|'walk'='list'
  let playState:'paused'|'playing'|'ended'='paused'
  let l=layout(innerWidth,innerHeight)
  const pinned=params.has('t') && Number.isFinite(Number(params.get('t')))
  let time=pinned?Math.max(0,Math.min(timeline.duration,Number(params.get('t')))):0
  let previous=-1, lastPage='', scheduled=0, start=0
  const pages=new Map<string,string>()
  let warmed=0
  function warmNextPage() {
    if (!renderer || warmed>=rules.length) return
    const i=warmed++, d=crowd.doors[i]
    const light=d.n_first?'shut':d.n_fog?'fog':'open'
    const key=i+light
    if (!pages.has(key)) pages.set(key,page(rules,label,i,light,measure))
    if (warmed<rules.length) requestIdleCallback(warmNextPage,{timeout:1100})
  }
  let body=who.body
  function invalidate(){ previous=-1; body=who.body }
  function makeReader() {
    reading.innerHTML=`${reason?'<p class="fallback" role="status">'+escape(reason)+'</p>':''}<h1>Shut Out</h1>
      <p>${credit}</p>
      <h2>Who is Zepbound for?</h2><blockquote>${escape(label)}</blockquote>
      <p>${number(crowd.n)} ${sample?'sample people':'survey participants'} met the label conditions for weight loss. We walked them through ${rules.length} rules from SURMOUNT-1.</p>
      <p>Each person stops at their first shut door. An unknown rule lets them pass for now. We count stage rules separately. Your figure stops at the first shut door about who you are.</p>
      <p id="my-stop" class="your-stop"></p>
      <p><a href="#result">Skip to the result</a></p>
      <h2>The trial doors by topic</h2>
      ${readerDoors(trial,crowd)}
      <section id="result" tabindex="-1">${headline(crowd,sample).replace('<h1>','<h2>').replace('</h1>','</h2>')}</section>`
    updateReader()
  }
  function updateReader() {
    el('my-stop').innerHTML=who.active()?who.description:''
    reading.querySelectorAll<HTMLElement>('.status').forEach(node=>{
      const i=Number(node.dataset.index)
      const v=who.results[i]
      node.textContent='For you · '+verdict(v)+'   '
      node.nextElementSibling!.textContent=v.asks.length&&v.verdict==='fog'?'Full rule and questions':'Read the full rule'
    })
  }
  function resize() {
    l=layout(innerWidth,innerHeight)
    if (!renderer||mode==='list') return
    renderer.resize(l)
    sky.innerHTML=aerial(l,rules,crowd,measure)
    invalidate();draw()
  }
  function draw() {
    if (!renderer||mode!=='walk') return
    const f=timeline.at(time), i=f.index, rule=rules[i], stage=rule?.kind==='stage'
    const personal=who.active()
    const light:Light=!rule?'open':personal?who.results[i].verdict:
      crowd.doors[i].n_first>0?'shut':crowd.doors[i].n_fog>0?'fog':'open'
    const {scale,rise}=dolly(f,stage)
    if (previous!==f.step) {
      const title=f.step===0?'The label':f.ending?'The result':f.above?'From above':'Door '+(i+1)+' of '+rules.length
      rail.value=String(f.step)
      rail.setAttribute('aria-valuetext',title+(rule?', '+rule.label:''))
      el('location').textContent=title
      el<HTMLButtonElement>('prev').disabled=f.step===0
      el<HTMLButtonElement>('next').disabled=f.ending
      el('ticks').querySelectorAll('i').forEach((item,k)=>item.classList.toggle('done',k<=f.step))
      copy.className=f.step===0?'opening':f.ending?'ending':f.above?'above':i===who.stop?'stopped':stage?'stage':'door'
      copy.innerHTML=story(f,trial,crowd,who.results,sample,who.stop,personal,film)
      if (!film) el('announce').textContent=title+(rule?'. '+rule.label+'. '+(personal?'For you, '+verdict(who.results[i]):''):'')
      previous=f.step
    }
    const pageIndex=Math.min(rules.length-1,i)
    const key=pageIndex+light
    if (key!==lastPage && rise<1) {
      if (!pages.has(key)) pages.set(key,page(rules,label,pageIndex,light,measure))
      paper.innerHTML=pages.get(key)!
      lastPage=key
    }
    const edge=Math.min(.255,.32/timeline.beats[f.step])
    const enter=rule?1-ease(f.phase/edge):0
    const leave=f.above||f.ending?0:ease((f.phase-1+edge)/edge)
    const zoom=l.width*scale/1000*(1-rise*.58)*(1-.11*enter+.26*leave)
    const yaw=l.skew*(1+.12*Math.sin(time*.41))
    paper.setAttribute('transform',`translate(${l.x} ${l.base}) matrix(${zoom} ${yaw*zoom} 0 ${zoom} 0 0)`)
    paper.style.opacity=String((1-rise)*(1-enter*.63)*(1-leave*.89))
    sky.style.opacity=String(rise)
    const marker=renderer.draw(l,f,light,scale,rise,who.stop,rules.length,body)
    const tag=el('you')
    tag.style.left=marker.x+'px'
    tag.style.top=(marker.y-marker.h)+'px'
    tag.hidden=rise>.54 || (who.stop>=0 && i>who.stop)
    walk.dataset.scene=String(f.step)
    drawn=true
  }
  function controls() {
    const playing=playState==='playing'
    el('play').classList.toggle('playing',playing)
    el('play').querySelector('b')!.textContent=playing?'Pause':playState==='ended'?'Replay':'Play'
  }
  function pause() {
    cancelAnimationFrame(scheduled)
    playState=time>=timeline.duration?'ended':'paused'
    controls()
  }
  function tick(now:number) {
    if (playState!=='playing') return
    const elapsed=Math.max(0,(now-start)/1000)
    time=Math.min(timeline.duration,film?Math.floor(elapsed*60)/60:elapsed)
    draw()
    if (time>=timeline.duration) pause()
    else scheduled=requestAnimationFrame(tick)
  }
  function play() {
    if (mode!=='walk'||playState==='playing') return
    if (time>=timeline.duration) time=0
    playState='playing'
    start=performance.now()-time*1000
    controls()
    scheduled=requestAnimationFrame(tick)
  }
  function go(step:number) {
    const target=Math.min(timeline.last,Math.max(0,step))
    time=target===0?0:target===timeline.last?timeline.duration:timeline.cue(target)
    pause()
    draw()
  }
  function move(delta:number) { go(timeline.at(time).step+delta) }
  function view(list:boolean,focus=true) {
    pause()
    if (!list&&!renderer) {
      try {
        const gl=canvas.getContext('webgl2',{alpha:true,antialias:false,depth:false,stencil:false,preserveDrawingBuffer:false})
        if (!gl) throw new SceneFailure('WebGL 2 is unavailable, so the walk is shown as text.')
        renderer=createInk(canvas,gl,walkers(crowd,people),crowd)
        grain()
        reason=''
      } catch(error) {
        renderer=undefined
        reason=error instanceof SceneFailure?error.message:'The graphics system could not start the walk.'
        console.warn(reason,error)
        list=true
      }
    }
    mode=list?'list':'walk'
    document.body.classList.toggle('list',list)
    walk.hidden=list
    reading.hidden=!list
    el('mast').hidden=film&&!list
    el('transport').hidden=film
    el('skip').hidden=list||film
    el('credit').hidden=list
    el('switch').textContent=list?'Watch the walk':'Read all doors'
    el('switch').hidden=list&&!renderer&&!reduced.matches&&params.get('view')!=='list'
    el('start').hidden=true
    if (list) {
      makeReader()
      if (focus) reading.focus()
    } else {
      if (focus) el('play').focus()
      try { resize() } catch(error) {
        renderer=undefined
        reason='The graphics system could not draw the first frame.'
        console.warn(reason,error)
        view(true,focus)
      }
    }
  }
  el('ticks').innerHTML=timeline.beats.map((_,s)=>'<i class="'+(rules[s-1]?.kind??'')+'"></i>').join('')
  rail.max=String(timeline.last)
  rail.addEventListener('input',()=>go(+rail.value))
  el('play').onclick=()=>playState==='playing'?pause():play()
  el('prev').onclick=()=>move(-1)
  el('next').onclick=()=>move(1)
  el('home').onclick=()=>mode==='list'?scrollTo(0,0):go(0)
  el('profile').onclick=()=>{pause();who.open()}
  el('switch').onclick=()=>view(mode==='walk')
  el('skip').onclick=e=>{e.preventDefault();view(true)}
  document.addEventListener('click',e=>{
    const button=(e.target as Element).closest<HTMLElement>('[data-rule]')
    if (!button) return
    pause();who.open(Number(button.dataset.rule))
  })
  document.addEventListener('keydown',e=>{
    if (film||mode!=='walk'||panel.open||e.altKey||e.ctrlKey||e.metaKey||e.target===rail) return
    if (['ArrowDown','ArrowRight','PageDown'].includes(e.key)) move(1)
    else if (['ArrowUp','ArrowLeft','PageUp'].includes(e.key)) move(-1)
    else if (e.key==='Home') go(0)
    else if (e.key==='End') go(timeline.last)
    else if (e.key===' ' && !(e.target as Element).closest('a,button')) el('play').click()
    else return
    e.preventDefault()
  })
  let last=-Infinity, distance=0
  walk.addEventListener('wheel',e=>{
    if (film||panel.open||e.ctrlKey) return
    e.preventDefault()
    if (e.timeStamp-last<260) return
    distance+=e.deltaY*(e.deltaMode?30:1)
    if (Math.abs(distance)>24) {
      move(Math.sign(distance));distance=0;last=e.timeStamp
    }
  },{passive:false})
  let touch=0
  walk.addEventListener('touchstart',e=>{touch=e.touches[0].clientY},{passive:true})
  walk.addEventListener('touchend',e=>{
    const diff=touch-e.changedTouches[0].clientY
    if (!film&&Math.abs(diff)>45&&!(e.target as Element).closest('button,a,input')) move(Math.sign(diff))
  },{passive:true})
  window.addEventListener('resize',resize)
  canvas.addEventListener('webglcontextlost',()=>{
    reason='The browser lost its graphics connection, so the walk is shown as text.'
    renderer=undefined;drawn=false;view(true)
  })
  reduced.addEventListener('change',()=>{if(reduced.matches)view(true)})
  document.addEventListener('visibilitychange',()=>{if(document.hidden&&!film) pause()})
  view(params.get('view')==='list'||reduced.matches,false)
  if ('requestIdleCallback' in window && renderer) requestIdleCallback(warmNextPage,{timeout:1100})
  if (film) {
    window.shutoutFilm=filmControl(timeline,seconds=>{
      pause()
      time=seconds
      draw()
    },play,pause,()=>drawn&&!!renderer&&mode==='walk')
    if (!pinned) play()
  }
}
main().catch(error=>{
  el('start').hidden=false
  el('start').querySelector('p')!.textContent='The trial data could not be loaded. Please reload this page.'
  console.error(error)
})
