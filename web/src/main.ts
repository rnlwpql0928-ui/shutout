import {createEngine,readable,type Bundle,type Crowd,type People,type Rule,type Trial,
  type Use} from './engine.ts'
import {createInk,SceneFailure} from './ink.ts'
import {filmControl,filmMarks} from './film.ts'
import {aerial,escape,page,type Light} from './paper.ts'
import {clamp,clock,dolly,ease,layout,number,walkers} from './story.ts'
import {visitor} from './visitor.ts'
import {busiest,headline,readerDoors,story,topicOf,verdict} from './words.ts'
import {mountAtlas} from './atlas.ts'
import {mountWhatif} from './whatif.ts'
import {mountProof} from './proof.ts'
import {mountAsk} from './ask.ts'

type View='walk'|'list'|'atlas'|'whatif'|'ask'|'proof'
const views:View[]=['walk','list','atlas','whatif','ask','proof']
// What the page opens on when the link says nothing else.
const HOME={use:'wegovy-heart',trial:'NCT03574597'}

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
  const {engine,backend}=await createEngine(raw,rows)
  const sample=!!people.sample
  const firstReadable=(pick:Use)=>pick.trials.find(id=>readable(bundle.trials[id]))
  const anyReadable=()=>Object.keys(bundle.trials).find(id=>readable(bundle.trials[id]))
  // A trial that was never read has no doors at all, so the page says so instead of guessing.
  const noDoors:Crowd={n:0,people:0,shut_who:null,shut_any:null,doors:[],first_shut:[],members:[]}
  // Never ask the engine about a trial that has no doors; it has nothing to count.
  const crowdFor=(pick:Use,id:string):Crowd=>
    readable(bundle.trials[id])?engine.crowd(pick.id,id):noDoors

  // Honour the link if the data can, and otherwise fall back to something readable.
  const wanted=bundle.uses.find(u=>u.id===params.get('use'))??bundle.uses.find(u=>u.id===HOME.use)??bundle.uses[0]
  if (!wanted) throw Error('This copy of the bundle has no drug uses in it.')
  const askedNct=params.get('trial')
  let use:Use=wanted
  // A link may name a medicine and no trial, or a trial of another medicine.
  let nct=askedNct&&use.trials.includes(askedNct)&&readable(bundle.trials[askedNct])?askedNct:
    firstReadable(use)??use.trials[0]??anyReadable()??HOME.trial
  let trial:Trial=bundle.trials[nct]
  let rules:Rule[]=readable(trial)?trial.rules??[]:[]
  let crowd:Crowd=crowdFor(use,nct)
  let timeline=clock(rules,crowd)

  const paper=el('wall'), sky=el('sky'), canvas=el<HTMLCanvasElement>('ink')
  const rail=el<HTMLInputElement>('position'), panel=el<HTMLDialogElement>('panel')
  const reading=el('reading'), walk=el('walk'), copy=el('story'), board=el('atlas')
  const lab=el('whatif'), proof=el('proof'), letter=el('ask')
  const drugSelect=el<HTMLSelectElement>('drug-select'), trialSelect=el<HTMLSelectElement>('trial-select')
  const context=document.createElement('canvas').getContext('2d')
  const measure=(text:string,size:number)=>{
    if (!context) return text.length*size*.54
    context.font=size+'px "Times New Roman",serif'
    return context.measureText(text).width
  }
  const label=()=>use.for_quotes[0]??use.for_expr

  let renderer:ReturnType<typeof createInk>|undefined
  let reason='',drawn=false
  let mode:View='list'
  let playState:'paused'|'playing'|'ended'='paused'
  let l=layout(innerWidth,innerHeight)
  const pinned=params.has('t') && Number.isFinite(Number(params.get('t')))
  let time=pinned?Math.min(timeline.duration,Math.max(0,Number(params.get('t')))):0
  let previous=-1, lastPage='', scheduled=0, start=0, warmed=0
  // How far the opening picture has got: 0 is a crowd, 1 is a crowd parted into those turned away and the rest.
  let reveal=1, parting=0
  const pages=new Map<string,string>()
  let body:Record<string,number>={}
  let whatifLab:ReturnType<typeof mountWhatif>|undefined, askPage:ReturnType<typeof mountAsk>|undefined

  const who=visitor(bundle,engine,{nct,trial,crowd,use,drugs:people.drugs??[]},jump=>{
    el('profile').textContent=who.active()?'Your answers':'Would I get in?'
    invalidate()
    if (mode==='ask') askPage?.show(use)
    else if (mode==='list') {
      updateReader()
      if (jump!==undefined) openDoor(jump)
    } else if (jump===undefined) draw()
    else {
      // The answer is shown on the walk. Without graphics the walk is the list.
      if (mode!=='walk') show('walk')
      if (mode==='walk') go(jump<0?timeline.last:jump+1)
      else openDoor(jump)
    }
  })
  function openDoor(i:number) {
    const section=document.getElementById('door-'+i)
    if (!section) {reading.focus();return}
    section.closest('details')!.open=true
    section.focus()
  }
  body=who.body

  function credit() {
    return [sample?'Illustration with sample people':'NHANES · 2017 to March 2020',
      bundle.draft?'Draft rules · one reading':'',trial.name,nct].filter(Boolean).join('   /   ')
  }
  // How the atlas splits people is part of its address, so a comparison can be sent to someone.
  let atlasCut=params.get('split'), atlas:ReturnType<typeof mountAtlas>|undefined
  function syncUrl() {
    if (film) return
    const next=new URLSearchParams(location.search)
    next.set('use',use.id)
    next.set('trial',nct)
    if (mode==='walk') next.delete('view')
    else next.set('view',mode)
    if (mode==='atlas'&&atlasCut) next.set('split',atlasCut)
    else next.delete('split')
    const query=next.toString()
    history.replaceState(null,'',location.pathname+(query?'?'+query:'')+location.hash)
  }

  function warmNextPage() {
    if (!renderer || warmed>=rules.length) return
    const i=warmed++, d=crowd.doors[i]
    const light=d.n_first?'shut':d.n_fog?'fog':'open'
    const key=i+light
    if (!pages.has(key)) pages.set(key,page(use,trial,rules,label(),i,light,measure))
    if (warmed<rules.length) requestIdleCallback(warmNextPage,{timeout:1100})
  }
  function invalidate(){ previous=-1; body=who.body }
  function makeReader() {
    const topics=[...new Set(rules.map(topicOf))]
    reading.innerHTML=`${reason?'<p class="fallback" role="status">'+escape(reason)+'</p>':''}
      <header class="sheet-head">
        <p class="folio"><span>${escape(trial.name)}</span><span>${escape(nct)}</span></p>
        <h1>The ${rules.length} rules for joining ${escape(trial.name)}</h1>
        <p class="sheet-lead">The label says ${escape(use.brand)} is for “${escape(label())}”. ${number(crowd.n)} ${sample?'sample people':'people in the survey'} fit that. To join the trial they had to get past all of these, quoted here from its protocol.</p>
        <p id="my-stop" class="your-stop"></p>
        ${busiest(rules,crowd)}
        <nav class="sheet-topics" aria-label="Topics">${topics.map((topic,i)=>`<button type="button" data-topic-jump="${i}">${escape(topic)}</button>`).join('')}</nav>
      </header>
      ${readerDoors(trial,rules,crowd)}
      <section id="result" tabindex="-1">${headline(crowd,sample).replace('<h1>','<h2>').replace('</h1>','</h2>')}</section>`
    updateReader()
  }
  function updateReader() {
    const mine=el('my-stop')
    mine.innerHTML=who.active()?who.description:''
    reading.querySelectorAll<HTMLElement>('.status').forEach(node=>{
      const i=Number(node.dataset.index), v=who.results[i]
      if (!v) return
      node.textContent=who.active()?'For you: '+verdict(v).toLowerCase():''
      node.nextElementSibling!.textContent=v.asks.length&&v.verdict==='fog'?'Answer this one':'More about this rule'
    })
  }
  function resize() {
    l=layout(innerWidth,innerHeight)
    if (!renderer||mode!=='walk') return
    renderer.resize(l)
    sky.innerHTML=aerial(l,rules,crowd,measure)
    invalidate();draw()
  }
  function draw() {
    if (!renderer||mode!=='walk') return
    const f=timeline.at(time), i=f.index, rule=rules[i], isStage=rule?.kind==='stage'
    const personal=who.active()
    const light:Light=!rule?'open':personal&&who.results[i]?who.results[i].verdict:
      crowd.doors[i].n_first>0?'shut':crowd.doors[i].n_fog>0?'fog':'open'
    const {scale,rise}=dolly(f,isStage)
    if (previous!==f.step) {
      const title=f.step===0?'The label':f.ending?'The result':f.above?'From above':'Rule '+(i+1)+' of '+rules.length
      rail.value=String(f.step)
      rail.setAttribute('aria-valuetext',title+(rule?', '+rule.label:''))
      el('location').textContent=title
      el<HTMLButtonElement>('prev').disabled=f.step===0
      el<HTMLButtonElement>('next').disabled=f.ending
      el('ticks').querySelectorAll('i').forEach((item,k)=>item.classList.toggle('done',k<=f.step))
      copy.className=f.step===0?'opening':f.ending?'ending':f.above?'above':i===who.stop?'stopped':isStage?'stage':'door'
      copy.innerHTML=story(f,use,trial,rules,crowd,who.results,sample,who.stop,personal,film)
      if (!film) el('announce').textContent=title+(rule?'. '+rule.label+'. '+(personal&&who.results[i]?'For you, '+verdict(who.results[i]):''):'')
      previous=f.step
    }
    const pageIndex=Math.min(rules.length-1,i)
    const key=pageIndex+light
    if (key!==lastPage && rise<1) {
      if (!pages.has(key)) pages.set(key,page(use,trial,rules,label(),pageIndex,light,measure))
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
    const marker=renderer.draw(l,f,light,scale,rise,who.stop,rules.length,body,reveal)
    sides(f,marker)
    const tag=el('you')
    tag.style.left=marker.x+'px'
    tag.style.top=(marker.y-marker.h)+'px'
    tag.hidden=rise>.54 || (who.stop>=0 && i>who.stop)
    walk.dataset.scene=String(f.step)
    drawn=true
  }
  // Names for the two halves of the crowd, over the opening picture only.
  const half=(id:string)=>el('half-'+id)
  const splits=()=>crowd.shut_who!=null&&crowd.shut_who>0&&crowd.shut_who<1
  function sides(f:ReturnType<typeof timeline.at>,at:{x:number,halves:Record<'out'|'rest',[number,number]>}) {
    const seen=!splits()||f.step!==0?0:clamp((reveal-.72)/.28)*(1-clamp((f.phase-.2)/.2))
    for (const [id,side] of [['out',-1],['rest',1]] as const) {
      const name=half(id)
      name.style.opacity=String(seen)
      if (!seen) continue
      // Clear of the visitor's own mark, and inside the screen.
      const [x,y]=at.halves[id], room=name.offsetWidth/2, clear=at.x+side*(room+21)
      name.style.left=Math.max(room+8,Math.min(l.w-room-8,side<0?Math.min(x,clear):Math.max(x,clear)))+'px'
      name.style.top=y+'px'
    }
  }
  function nameSides() {
    const share=Math.floor((crowd.shut_who??0)*100)
    half('out').innerHTML=`<b>${share}</b> turned away`
    half('rest').innerHTML=`<b>${100-share}</b> not stopped`
  }
  // The crowd parts once, soon after it comes on. Any other move jumps to the finished picture.
  function part() {
    cancelAnimationFrame(parting)
    if (film||pinned||reduced.matches||!splits()) {reveal=1; return}
    reveal=0
    const from=performance.now()+700
    const frame=(now:number)=>{
      if (mode!=='walk'||timeline.at(time).step!==0) {reveal=1; return}
      reveal=clamp((now-from)/3000)
      draw()
      if (reveal<1) parting=requestAnimationFrame(frame)
    }
    parting=requestAnimationFrame(frame)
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
    cancelAnimationFrame(parting); reveal=1
    playState='playing'
    start=performance.now()-time*1000
    controls()
    scheduled=requestAnimationFrame(tick)
  }
  function go(step:number) {
    const target=Math.min(timeline.last,Math.max(0,step))
    time=target===0?0:target===timeline.last?timeline.duration:timeline.cue(target)
    cancelAnimationFrame(parting); reveal=1
    pause()
    draw()
  }
  function move(delta:number) { go(timeline.at(time).step+delta) }

  // Only one view is ever on screen at a time.
  function panels(next:View) {
    walk.hidden=next!=='walk'
    reading.hidden=next!=='list'
    board.hidden=next!=='atlas'
    lab.hidden=next!=='whatif'
    proof.hidden=next!=='proof'
    letter.hidden=next!=='ask'
    document.body.classList.toggle('list',next!=='walk')
    document.body.classList.toggle('page',next!=='walk'&&next!=='list')
    el('mast').hidden=film&&next!=='list'
    el('transport').hidden=film||next!=='walk'
    el('skip').hidden=film||next!=='walk'
    el('credit').hidden=next!=='walk'
    el('start').hidden=true
    document.querySelectorAll<HTMLElement>('[data-view]').forEach(button=>{
      if (button.dataset.view===next) {
        button.setAttribute('aria-current','page')
        // On a phone the names run past the edge, so the one just chosen is brought into sight.
        const row=button.parentElement!
        if (row.scrollWidth>row.clientWidth) row.scrollLeft=button.offsetLeft-row.offsetLeft-(row.clientWidth-button.offsetWidth)/2
      }
      else button.removeAttribute('aria-current')
    })
  }
  // The three added views are built the first time they are asked for.
  const built=new Set<View>()
  function build(next:View) {
    if (next==='atlas'&&!built.has(next)) {
      built.add(next)
      atlas=mountAtlas(board,bundle,engine,{walk:walkTo,reopen,split:cut=>{atlasCut=cut; syncUrl()}},atlasCut)
    } else if (next==='whatif') {
      built.add(next)
      whatifLab??=mountWhatif(lab,bundle,engine)
      whatifLab.show(use,nct)
    } else if (next==='ask') {
      askPage??=mountAsk(letter,bundle,engine,who,crowdFor)
      askPage.show(use)
    } else if (next==='proof'&&!built.has(next)) {
      built.add(next)
      mountProof(proof,bundle,backend)
    }
  }
  function show(next:View,focus=true) {
    if (next==='walk'&&!renderer) {
      try {
        const gl=canvas.getContext('webgl2',{alpha:true,antialias:false,depth:false,stencil:false,preserveDrawingBuffer:false})
        if (!gl) throw new SceneFailure('WebGL 2 is unavailable, so the walk is shown as text.')
        nameSides()
        part()
        renderer=createInk(canvas,gl,walkers(crowd,people,rules),crowd)
        grain()
        reason=''
      } catch(error) {
        renderer=undefined
        reason=error instanceof SceneFailure?error.message:'The graphics system could not start the walk.'
        console.warn(reason,error)
        next='list'
      }
    }
    if (next!=='walk') pause()
    mode=next
    build(next)
    panels(next)
    syncUrl()
    if (next==='list') {
      makeReader()
      if (focus) top(reading)
    } else if (next==='walk') {
      if (focus) el('play').focus()
      try { resize() } catch(error) {
        renderer=undefined
        reason='The graphics system could not draw the first frame.'
        console.warn(reason,error)
        show('list',focus)
      }
    } else if (focus) {
      const host=next==='atlas'?board:next==='whatif'?lab:next==='ask'?letter:proof
      top(host)
    }
  }
  // A new view opens at its top. Left alone, the focus scrolls its heading under the bar.
  function top(host:HTMLElement) {
    host.focus({preventScroll:true})
    scrollTo(0,0)
  }
  function walkTo(useId:string, trialId:string) {
    const next=bundle.uses.find(u=>u.id===useId)
    if (!next) return
    switchTrial(next,trialId)
    show('walk')
  }
  function reopen(useId:string) {
    const next=bundle.uses.find(u=>u.id===useId)
    if (!next) return
    switchTrial(next,firstReadable(next)??nct)
    show('whatif')
  }

  // The player is a small chart: the taller a mark, the more people its rule stopped first.
  function ticks() {
    const most=Math.max(1,...crowd.doors.map(d=>d.n_first))
    el('ticks').innerHTML=timeline.beats.map((_,s)=>{
      const n=crowd.doors[s-1]?.n_first??0, kind=rules[s-1]?.kind??''
      return `<i class="${kind}${n?' hit':''}"${n?` style="height:${(9+27*Math.sqrt(n/most)).toFixed(1)}px"`:''}></i>`
    }).join('')
  }
  function fillPickers() {
    drugSelect.innerHTML=bundle.uses.map(entry=>
      `<option value="${escape(entry.id)}">${escape(entry.brand)} · ${escape(entry.use)}</option>`).join('')
    fillTrials()
  }
  function fillTrials() {
    const known=use.trials.filter(id=>bundle.trials[id])
    trialSelect.innerHTML=known.map(id=>{
      const entry=bundle.trials[id] as Trial
      const doors=entry.rules?.length??0
      const note=entry.status!=='unread'&&doors>0?'':` (${doors>0?'not read yet':'no doors'})`
      return `<option value="${escape(id)}">${escape(entry.name)}${escape(note)}</option>`
    }).join('')
  }
  function syncPickers() {
    if (drugSelect.value!==use.id) drugSelect.value=use.id
    if (trialSelect.value!==nct) trialSelect.value=nct
  }
  // Another drug or trial means a new crowd, a new timeline and new printed pages.
  function switchTrial(next:Use, nextNct:string) {
    const fits=next.trials.includes(nextNct)&&readable(bundle.trials[nextNct])
    const chosen=fits?nextNct:firstReadable(next)??next.trials.find(id=>bundle.trials[id])
    const picked=chosen?bundle.trials[chosen]:undefined
    if (!chosen||!picked) {syncPickers();return}
    pause()
    if (renderer) {renderer.dispose(); renderer=undefined}
    use=next; nct=chosen; trial=picked
    rules=readable(trial)?trial.rules??[]:[]
    crowd=crowdFor(use,nct)
    timeline=clock(rules,crowd)
    warmed=0; pages.clear(); previous=-1; lastPage=''
    playState='paused'
    controls()
    time=pinned?Math.min(timeline.duration,Math.max(0,Number(params.get('t')))):0
    who.setTrial(nct,trial,crowd,use)
    ticks()
    rail.max=String(timeline.last)
    rail.value='0'
    el('credit').textContent=credit()
    document.title='Shut Out · '+trial.name
    fillTrials()
    syncPickers()
    invalidate()
    if (whatifLab) whatifLab.show(use,nct)
    if (mode==='ask') askPage?.show(use)
    if (mode==='walk') show('walk',false)
    else if (mode==='list') makeReader()
    syncUrl()
  }

  ticks()
  rail.max=String(timeline.last)
  rail.addEventListener('input',()=>go(+rail.value))
  el('play').onclick=()=>playState==='playing'?pause():play()
  el('prev').onclick=()=>move(-1)
  el('next').onclick=()=>move(1)
  el('home').onclick=()=>mode==='walk'?go(0):show('walk')
  el('profile').onclick=()=>{pause();mode==='ask'?who.open(-1,'Fill in my page'):who.open()}
  el('skip').onclick=e=>{e.preventDefault();show('list')}
  drugSelect.onchange=()=>{
    const next=bundle.uses.find(u=>u.id===drugSelect.value)
    if (next) switchTrial(next,firstReadable(next)??nct)
  }
  trialSelect.onchange=()=>{
    const next=bundle.trials[trialSelect.value]
    if (next) switchTrial(use,next===trial?nct:trialSelect.value)
  }
  document.addEventListener('click',e=>{
    const jump=(e.target as Element).closest<HTMLElement>('[data-topic-jump]')
    if (jump) {
      const topic=reading.querySelectorAll<HTMLDetailsElement>('.topic')[Number(jump.dataset.topicJump)]
      topic.open=true
      topic.scrollIntoView({behavior:reduced.matches?'auto':'smooth'})
      return
    }
    const door=(e.target as Element).closest<HTMLElement>('[data-door]')
    if (door) {openDoor(Number(door.dataset.door)); return}
    if ((e.target as Element).closest('[data-go]')) {play(); return}
    if ((e.target as Element).closest('[data-me]')) {pause(); who.open(); return}
    const button=(e.target as Element).closest<HTMLElement>('button[data-rule]')
    if (button) {pause();who.open(Number(button.dataset.rule));return}
    const tab=(e.target as Element).closest<HTMLElement>('[data-view]')
    if (tab) {
      const next=tab.dataset.view as View|undefined
      if (next&&views.includes(next)) show(next)
      if (tab.dataset.cut) atlas?.cut(tab.dataset.cut)
    }
  })
  document.addEventListener('keydown',e=>{
    if (film||mode!=='walk'||panel.open||e.altKey||e.ctrlKey||e.metaKey||(e.target as Element).closest('input,select,textarea')) return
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
    renderer?.dispose();renderer=undefined;drawn=false;show('list')
  })
  reduced.addEventListener('change',()=>{if(reduced.matches&&mode==='walk')show('list')})
  document.addEventListener('visibilitychange',()=>{if(document.hidden&&!film) pause()})

  el('credit').textContent=credit()
  document.title='Shut Out · '+trial.name
  fillPickers(); syncPickers()
  const opening=params.get('view') as View
  show(film?(opening==='list'?'list':'walk'):
    views.includes(opening)?opening:reduced.matches?'list':'walk',false)
  if ('requestIdleCallback' in window && renderer) requestIdleCallback(warmNextPage,{timeout:1100})
  if (film) {
    window.shutoutFilm=filmControl(timeline,filmMarks(timeline,rules,crowd),seconds=>{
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
