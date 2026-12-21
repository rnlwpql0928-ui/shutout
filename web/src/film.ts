import type {clock} from './story.ts'

type Timeline=ReturnType<typeof clock>
export function filmMarks(timeline:Timeline) {
  const at=(step:number)=>Number(timeline.cue(step).toFixed(3))
  return Object.freeze({opening:at(0),first_shut:at(6),fog:at(20),blood_pressure:at(31),
    above:at(timeline.last-1),ending:at(timeline.last)})
}

export function filmControl(timeline:Timeline, render:(second:number)=>void,
                            play:()=>void, pause:()=>void, available:()=>boolean) {
  const duration=Number(timeline.duration.toFixed(3))
  const nextPaint=()=>new Promise<void>(done=>requestAnimationFrame(()=>done()))
  let queue=Promise.resolve()
  return {
    get ready(){return available()},
    duration, marks:filmMarks(timeline),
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
