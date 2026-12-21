import type {Crowd,Rule} from './engine.ts'
import type {clock} from './story.ts'

type Timeline=ReturnType<typeof clock>
// Named moments in the film, found from the data instead of fixed door numbers.
export function filmMarks(timeline:Timeline, rules:Rule[], crowd:Crowd) {
  const at=(step:number)=>Number(timeline.cue(step).toFixed(3))
  const door=(pick:(door:Crowd['doors'][number],i:number)=>boolean, fallback:number)=>{
    const i=crowd.doors.findIndex(pick)
    return at(i<0?fallback:i+1)
  }
  const first_shut=door(d=>d.n_first>0,1)
  const fog=door(d=>crowd.n>0&&d.n_fog===crowd.n,1)
  let biggest=1, most=0
  for (let i=0;i<crowd.doors.length&&i<rules.length;i++) {
    const n=crowd.doors[i].n_first
    if (n>most) {most=n; biggest=i+1}
  }
  return Object.freeze({opening:at(0),first_shut,fog,biggest,
    above:at(timeline.last-1),ending:at(timeline.last)})
}

export function filmControl(timeline:Timeline, marks:ReturnType<typeof filmMarks>,
                            render:(second:number)=>void,
                            play:()=>void, pause:()=>void, available:()=>boolean) {
  const duration=Number(timeline.duration.toFixed(3))
  const nextPaint=()=>new Promise<void>(done=>requestAnimationFrame(()=>done()))
  let queue=Promise.resolve()
  return {
    get ready(){return available()},
    duration, marks,
    seek(seconds:number) {
      if (!Number.isFinite(seconds)) return Promise.reject(new TypeError('Expected seconds'))
      pause()
      const next=queue.then(async()=>{
        if (!available()) throw Error('No scene available')
        // Render in a fresh frame, then let the browser composite the SVG, text and WebGL layers.
        await nextPaint()
        if (!available()) throw Error('Scene lost before capture')
        render(Math.max(0,Math.min(seconds,duration)))
        await nextPaint()
        if (!available()) throw Error('Scene lost during capture')
      })
      queue=next.catch(()=>{})
      return next
    },
    play
  }
}

declare global {
  interface Window { shutoutFilm?:ReturnType<typeof filmControl> }
}
