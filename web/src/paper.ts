import type {Crowd,Rule,Trial,Use} from './engine.ts'
import {number,overview,stations,type Layout} from './story.ts'

export const escape=(s:string)=>s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
export type Light='open'|'fog'|'shut'

// The line that is printed large on a door's page and on its plaque from above.
// A sentence broken up by a list or a page turn is stored as several quotes, so they are
// read out together, up to a length that still fits.
export function lineOf(rule:Rule,most=190) {
  return joined(rule.quotes,most)||rule.label
}
export function joined(quotes:Rule['quotes'],most=Infinity) {
  let line=''
  for (const q of quotes) {
    const part=(q.shown??q.text).trim()
    if (line&&line.length+part.length>most) return line+' …'
    line+=!line?part:/[.:;,]$/.test(line)?' '+part:' … '+part
  }
  return line
}
export function pageOf(rule:Rule) {return rule.quotes[0]?.page ?? null}

function lines(text:string, width:number, size:number, measured:(s:string,size:number)=>number) {
  const out:string[]=[]
  let row=''
  for (const word of text.split(/\s+/)) {
    if (!word) continue
    if (measured(word,size)>width) {
      if (row) {out.push(row); row=''}
      let chunk=''
      for (const ch of word) {
        if (chunk && measured(chunk+ch,size)>width) {out.push(chunk); chunk=''}
        chunk+=ch
      }
      row=chunk
      continue
    }
    if (row && measured(row+' '+word,size)>width) {out.push(row); row=''}
    row+= (row?' ':'')+word
  }
  if (row) out.push(row)
  return out
}
export function typeset(text:string,measure:(s:string,n:number)=>number) {
  let size=56
  let rows=lines(text,862,size,measure)
  while (size>20 && rows.length*size*1.12>207) {size--; rows=lines(text,862,size,measure)}
  return {rows,size}
}

const defs=`<defs>
 <linearGradient id="leaf" x1="0" x2="1" y1=".55" y2=".4">
 <stop stop-color="#a7adae"/><stop offset=".05" stop-color="#caced0"/>
 <stop offset=".29" stop-color="#eeeee7"/><stop offset=".57" stop-color="#f8f6ed"/>
 <stop offset=".83" stop-color="#deded8"/><stop offset="1" stop-color="#afb2b1"/></linearGradient>
 <linearGradient id="edge"><stop stop-color="#565962"/><stop offset="1" stop-color="#ececdf"/></linearGradient>
 <linearGradient id="sheetShade" x2="0" y2="1"><stop stop-color="#14202b" stop-opacity="0"/>
 <stop offset=".53" stop-color="#16202b" stop-opacity=".04"/><stop offset="1" stop-color="#0f1721" stop-opacity=".54"/></linearGradient>
 <linearGradient id="beam" x2="0" y2="1"><stop stop-color="#fff0c4" stop-opacity=".95"/>
 <stop offset=".38" stop-color="#f4d89e" stop-opacity=".57"/><stop offset="1" stop-color="#d5ac7f" stop-opacity="0"/></linearGradient>
 <linearGradient id="haze" x1=".15" y1="0" x2=".8" y2=".8"><stop stop-color="#8a949e"/>
 <stop offset=".72" stop-color="#e8ecde"/><stop offset="1" stop-color="#b5b8b6"/></linearGradient>
 <radialGradient id="pool"><stop stop-color="#fff1d3" stop-opacity=".7"/><stop offset=".44" stop-color="#e0d2b6" stop-opacity=".22"/>
 <stop offset="1" stop-color="#d1c6b2" stop-opacity="0"/></radialGradient>
 <radialGradient id="dusk"><stop stop-color="#89959d" stop-opacity=".75"/><stop offset="1" stop-color="#3f4955" stop-opacity="0"/></radialGradient>
 <radialGradient id="light"><stop stop-color="#fffef1"/><stop offset=".68" stop-color="#fff3d2"/><stop offset="1" stop-color="#f5d094"/></radialGradient>
 <pattern id="ruling" patternUnits="userSpaceOnUse" width="52" height="15">
   <path d="M1 2H50 M1 5H48 M1 8H50 M1 11H37" fill="none" stroke="#273039" stroke-opacity=".4" stroke-width=".8"/>
 </pattern>
 <linearGradient id="vellum" x1="0" y1=".5" x2="1" y2=".5">
   <stop stop-color="#a0aab0"/><stop offset=".08" stop-color="#e3e6e1"/><stop offset=".52" stop-color="#c8d1d1"/>
   <stop offset=".76" stop-color="#eef0e9"/><stop offset="1" stop-color="#b6bdc3"/>
 </linearGradient>
 </defs>`

function stack(half:number,top:number) {
  // Project successive leaves into the aperture. Let the bright floor remain continuous.
  let pages=`<path d="M${-half} 0 L-15 -104 H15 L${half} 0Z" fill="#fff5d8"/>`
  for (let n=4;n>=0;n--) {
    const k=.685**n, x=(1-k)*26,y=-106*(1-k)-10
    const w=half*.98*k, h=(-top-13)*k, cut=w*.64
    const silhouette=`M${-w} 0V${-h}H${w}V0H${cut}V${-h*.76}H${-cut}V0Z`
    pages+=`<g transform="translate(${x} ${y})" opacity="${.83-n*.115}">
      <path d="${silhouette}" fill="url(#leaf)" stroke="#493c2e" stroke-width="${1.4*k}"/>
      <path d="${silhouette}" fill="url(#ruling)" opacity=".57"/>
      <path d="M${-w} 1L${-cut} 1L${-cut*1.24} 9L${-w*1.12} 9 M${w} 1L${cut} 1L${cut*1.24} 9L${w*1.12} 9" fill="#56483b" opacity=".32"/>
      <path d="M${-cut} 0V${-h*.76}H${cut}V0" stroke="#fff4ce" stroke-width="3" fill="none"/>
    </g>`
  }
  return pages
}
function printing(text:string[],x:number,y:number,width:number,measure:(s:string,n:number)=>number) {
  const size=11.5
  let result=''
  for (const block of text) {
    for (const row of lines(block,width,size,measure)) {
      if (y>-30) return result
      result+=`<text x="${x}" y="${y}">${escape(row)}</text>`
      y+=14
    }
    y+=10
  }
  return result
}
// The heading gives the protocol's own item number and nothing more: a rule we test as
// "keeps you out" may be printed under the entry requirements, and the other way round.
export function page(use:Use,trial:Trial,rules:Rule[],label:string,index:number,light:Light,
  measure:(s:string,n:number)=>number) {
  const rule=rules[index], intro=index<0, stage=rule?.kind==='stage'
  const half=intro?243:134, top=intro?-302:-313
  const {rows,size}=typeset(intro?label:rule?lineOf(rule):label,measure)
  const head=intro?`${use.brand}   /   Prescribing information`:
    rule.item?`Protocol item ${rule.item}`:"From the protocol"
  const folio=intro?use.use:`${trial.name}      /      ${rule?pageOf(rule)??'—':'—'}`
  const at=rule?pageOf(rule):null
  const source=rules.filter(r=>intro||at===null||r.quotes.some(q=>q.page===at))
  const n=Math.max(0,rule?source.indexOf(rule):0)
  const body=source.slice(n).concat(source.slice(0,n)).flatMap(r=>r.quotes.length?r.quotes.map(q=>q.shown??q.text):[r.label])
  const column=421-half, ink=light==='shut'?'#080e17':light==='fog'?'url(#vellum)':'url(#light)'
  const printLeft=printing(body,-455,top+40,column,measure)
  const printRight=printing(body.slice(2).concat(body.slice(0,2)),half+34,top+40,column,measure)
  const text=rows.map((line,i)=>`<text y="${-436+(i-(rows.length-1)*.5)*size*1.1+size*.29}">${escape(line)}</text>`).join('')
  const cut=`M-500 0V-635H500V0H${half}V${top}H-${half}V0Z`
  return defs+`
  <ellipse rx="930" ry="690" cy="-224" fill="url(#dusk)" opacity=".44"/>
  <path d="M-900 -80 L-500 0 H500 L950 46 L1600 910 H-1550Z" fill="url(#dusk)" opacity=".4"/>
  <ellipse cy="12" rx="875" ry="305" fill="url(#pool)" opacity="${light==='shut'?.41:light==='fog'?.45:.92}"/>
  <path d="M-500 0L-775 65V-778L-500 -635Z M500 0L760 65V-778L500 -635Z" fill="#1b2734" opacity=".46"/>
  <path d="M-500 0L-695 46M500 0L695 46M-500 -635L-695 -741M500 -635L695 -741" fill="none" stroke="#8a9397" stroke-width="2" opacity=".45"/>
  <path d="M-500 0L-1200 369L-1100 480L-367 0 M500 0L995 366L1020 252L473 0" fill="#060c15" opacity=".38"/>
  <path d="M-${half} 0H${half}L${half*3+114} 645H-${half*3+198}Z" fill="url(#beam)" opacity="${light==='open'?.96:0}"/>
  ${light==='shut'?'<path d="M-133 0H133L344 420H-344Z" fill="#050b13" opacity=".69"/>':''}
  <g stroke="#adb0ac" opacity=".17" stroke-width="1">
    ${[-490,-330,-180,180,330,490].map(x=>`<path d="M${x} 0L${x*3.6} 740"/>`).join('')}
  </g>
  <path d="M-509 -628L-502 -635L-500 0L-506 -4Z" fill="url(#edge)"/>
  <rect x="${-half-3}" y="${top-5}" width="${half*2+6}" height="${5-top}" fill="${ink}"/>
  ${light==='open'?stack(half,top):light==='fog'?'<rect x="-134" y="-313" width="268" height="313" fill="url(#ruling)" opacity=".07"/>':''}
  <g opacity="${stage?.83:1}">
  <path d="${cut}" fill="url(#leaf)"/>
  <path d="${cut}" fill="url(#sheetShade)"/>
  <path d="M-500 -634H500 M-499 -635V0 M499 -635V0" stroke="#f5f4eb" stroke-width="1.6" opacity=".73" fill="none"/>
  <path d="M-455 -560H455 M-455 -555H455 M-455 -326H455" fill="none" stroke="#272d33" stroke-width="1.25"/>
  <path d="M-499 -170L499 -166M-499 -168L499 -164M-200 -632L-196 -1" stroke="#6e7274" opacity=".112" stroke-width="1.8"/>
  <g fill="#20282e" font-family="Arial, sans-serif" font-size="20" letter-spacing=".4">
  <text x="-455" y="-580">${escape(head)}</text><text x="455" y="-580" text-anchor="end">${escape(folio)}</text></g>
  <g fill="#141c23" font-size="${size}" text-anchor="middle">${text}</g>
  <g fill="#1c2129" opacity=".56" font-size="11.5">${printLeft}${printRight}</g>
  <path d="M-${half} 0V${top}H${half}V0" stroke="${light==='open'?'#ffefd1':light==='fog'?'#b5c3cb':'#232d36'}" stroke-width="3.6" fill="none"/>
  </g>`
}

type Measure=(s:string,n:number)=>number
export function aerial(l:Layout,rules:Rule[],crowd:Crowd,measure:Measure) {
  const {w,h,narrow}=l, unit=Math.min(w,h), stops=stations(crowd)
  const [x0,y0]=overview(l,0),[x1,y1]=overview(l,1)
  const passage=`M${x0} ${y0}L${x1} ${y1}`
  const exit=unit*(narrow?.37:.44)
  const stream=`M${x1} ${y1} Q${x1+exit*.52} ${y1-unit*.06} ${x1+exit} ${y1-unit*.084}`
  const parts=[`<defs>
    <linearGradient id="aisle"><stop stop-color="#242f3b"/><stop offset=".48" stop-color="#75828b"/><stop offset="1" stop-color="#1c2732"/></linearGradient>
    <linearGradient id="overleaf"><stop stop-color="#c6cac8"/><stop offset=".12" stop-color="#e8e8e0"/><stop offset=".88" stop-color="#e9e9e4"/><stop offset="1" stop-color="#b6bfbe"/></linearGradient>
    <linearGradient id="thread"><stop stop-color="#f4d7a1"/><stop offset="1" stop-color="#797b74"/></linearGradient>
    <linearGradient id="footlight" x2="0" y2="1"><stop stop-color="#f3ecd8" stop-opacity=".88"/><stop offset=".68" stop-color="#a9b4bb" stop-opacity=".52"/><stop offset="1" stop-color="#9caeba" stop-opacity="0"/></linearGradient>
    <linearGradient id="leaf-fold" x1="0" x2="0" y2="1"><stop stop-color="#eeeae0"/><stop offset=".84" stop-color="#a2a8aa"/><stop offset="1" stop-color="#6e767d"/></linearGradient>
  </defs>
  <path d="${passage}" stroke="url(#aisle)" stroke-width="${unit*.22}" fill="none" opacity=".37"/>
  <path d="${passage}" stroke="#ead9ae" stroke-width="${unit*.014}" opacity=".43"/>
  <path d="${stream}" stroke="#b8b199" stroke-width="${unit*.047}" fill="none" opacity=".21"/>
  <path d="${stream}" stroke="url(#thread)" stroke-width="${unit*.026}" fill="none"/>`]
  const leaves:string[]=[]
  for (let i=rules.length-1;i>=0;i--) {
    const rule=rules[i], stop=stops[i]??{t:i/Math.max(1,rules.length),side:i%2===0?-1:1,count:0}
    const {t,side,count}=stop, [x,y]=overview(l,t)
    const stage=rule.kind==='stage'
    const k=unit/1000*(stage?.8:1)
    if (!count) {
      // Offset the page corners in depth and fold the two jambs back toward the vanishing point.
      const span=28+i%4*2
      parts.push(`<g transform="translate(${x} ${y}) scale(${k}) skewY(5)" opacity=".55">
        <path d="M-${span} 0v-5H${span}v5H8v-3H-8v3Z" fill="#b5bfc1"/>
        <path d="M-${span} 0H-8l-5 5H-${span+7}ZM8 0H${span}l5 5H13Z" fill="#101d28"/>
      </g>`)
      continue
    }
    const left=side<0, edge=x+side*unit*.015
    const end=narrow?x+side*unit*.177:w*(left?.554:.767)
    const tint=stage?'#abb6bd':'#e1e1d9'
    const high=unit*(stage?.017:.026)
    const plate=unit*.076
    parts.push(`<g>
      <path d="M${edge} ${y} H${end} l${side*unit*.033} ${plate} H${edge+side*unit*.01}Z" fill="url(#footlight)"/>
      <path d="M${edge} ${y} V${y-high} L${end} ${y-high*1.35} V${y}Z" fill="url(#leaf-fold)" opacity="${stage?.74:1}"/>
      <path d="M${edge} ${y-high}L${end} ${y-high*1.35}" stroke="${tint}" stroke-width="2"/>
      <path d="M${edge+side*5} ${y-high*.72}L${end} ${y-high*1.02} M${edge+side*5} ${y-high*.56} L${end} ${y-high*.81}" stroke="#35414a" opacity=".42" fill="none"/>
      <path d="M${edge} ${y}H${end}l${side*8} 5H${edge}Z" fill="#25303a"/>
      <path d="M${x-side*unit*.012} ${y}h${-side*unit*.035}v${-high*.8}h${side*unit*.059}v${high*.3}h${-side*unit*.024}Z" fill="${tint}"/>
    </g>`)
    const width=narrow?w*.21:w*.216
    const noteX=left?end-width:end
    const pad=width*.047
    const text=lineOf(rule)
    const page=pageOf(rule)
    const maximum=h*(narrow?.049:.129)
    let size=Math.min(h*.0187,width*.046)
    let rows=lines(text,width-2*pad,size,measure)
    while (!narrow&&size>9&&rows.length*size*1.07+size*1.96>maximum) {
      size-=.25;rows=lines(text,width-2*pad,size,measure)
    }
    const labelSize=narrow?Math.min(15,w*.036):size
    const height=narrow?labelSize*1.9:rows.length*size*1.07+size*1.96
    const noteY=y-height*.56
    leaves.push(`<g class="stop-leaf" transform="translate(${noteX} ${noteY})">
      <path d="M0 0H${width}V${height}H0Z" transform="translate(3 5)" fill="#050c12" opacity=".62"/>
      <path d="M0 0H${width}V${height}H0Z" fill="${stage?'#bdc7cc':'url(#overleaf)'}"/>
      <g font-size="${labelSize}" fill="#14202b" font-family="Arial, sans-serif">
        <text x="${pad}" y="${labelSize*1.27}">${narrow?'#'+(i+1):'Rule '+(i+1)+'    /    p. '+escape(String(page??'—'))+(stage?'    /    how ill':'')}</text>
        <text x="${width-pad}" y="${labelSize*1.27}" text-anchor="end" font-weight="600">${number(count)}${narrow?'':' stopped'}</text>
      </g>
      ${narrow?'':`<path d="M${pad} ${size*1.56}H${width-pad}" stroke="#738087" stroke-width=".8"/>
        <g font-size="${size}" fill="#101b25">${rows.map((line,j)=>`<text x="${pad}" y="${size*(2.56+j*1.07)}">${escape(line)}</text>`).join('')}</g>`}
    </g>`)
  }
  return parts.concat(leaves).join('')
}
