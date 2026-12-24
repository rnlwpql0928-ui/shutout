import {clamp, ease, overview, stations, type Frame, type Layout, type Walker} from './story.ts'
import type {Crowd} from './engine.ts'
import type {Light} from './paper.ts'

// Both stages share every precision declaration, including integers on ANGLE.
const header=`#version 300 es
precision highp int;
precision highp float;
precision highp sampler2D;
uniform highp int shadow;
`
const vertex=header+`
layout(location=0) in vec4 rect;
layout(location=1) in vec4 info;
uniform vec2 viewport;
uniform vec4 lamp;
uniform float elevation;
out highp vec2 uv;
out highp vec4 color;
out highp vec3 edgeLight;
void main(){
  vec2 v=vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
  vec2 p=vec2((v.x-.5)*rect.z,(v.y-1.)*rect.w);
  float mark=floor(info.x+.5);
  float sprite=mod(mark,64.);
  float red=floor(mark/64.)/31.;
  float you=step(1.5,info.z);
  float ink=info.z-you*2.;
  vec2 floorPoint=(rect.xy-lamp.xy)/lamp.z;
  float spill=(1.-smoothstep(.075,.24+.5*max(0.,floorPoint.y),abs(floorPoint.x)))
              *(1.-smoothstep(.03,.45,floorPoint.y));
  float warm=spill*step(1.5,lamp.w)*(1.-elevation);
  float dark=1.-step(.5,lamp.w);
  edgeLight=mix(vec3(.44,.46,.48),vec3(.96,.98,1.),dark);
  edgeLight=mix(edgeLight,vec3(1.,.84,.55),warm);
  edgeLight*=mix(1.,.45,elevation);
  if(shadow==1) {
    p=vec2(p.x-p.y*info.w, -p.y*mix(.76+warm*.62,.42,elevation));
    color=vec4(.013,.022,.036,info.y*(.32+.27*warm));
  } else {
    vec3 body=mix(vec3(.024,.045,.069),vec3(.49,.54,.57),ink);
    body*=1.-.52*dark*(1.-elevation);
    body+=vec3(.32,.21,.095)*warm*(1.-v.y);
    // Red is for whoever is turned away, blue is for the visitor.
    vec3 shut=vec3(1.,.40,.30)*(1.-.44*v.y);
    body=mix(body,shut,red*(1.-you));
    color=vec4(mix(body,mix(vec3(.30,.70,1.),vec3(1.,.335,.232),red),you),info.y);
  }
  vec2 tile=vec2(mod(sprite,8.),floor(sprite/8.));
  uv=(tile+v)/vec2(8.,8.);
  gl_Position=vec4((rect.xy+p)/viewport*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
}`
const fragment=header+`
uniform highp sampler2D atlas;
in highp vec2 uv;
in highp vec4 color;
in highp vec3 edgeLight;
layout(location=0) out highp vec4 pixel;
void main(){
  vec4 sampleInk=texture(atlas,uv);
  vec3 lit=color.rgb;
  if(shadow==0) lit+=sampleInk.r*edgeLight;
  pixel=vec4(lit,color.a*sampleInk.a);
}`

// Eight poses in each row. The narrower profile and planted feet face back down the aisle.
export function figures() {
  const image=document.createElement('canvas')
  image.width=8*96; image.height=8*192
  const pen=image.getContext('2d')!
  pen.lineCap='round'
  pen.lineJoin='round'
  for (let family=0;family<8;family++) for (let frame=0;frame<8;frame++) {
    pen.save()
    pen.translate(frame*96+48,family*192+6)
    const turned=!!(family&4), older=!!(family&2), broad=!!(family&1)
    const phase=frame*Math.PI/4, stride=Math.sin(phase)
    const lean=older?5:0, sway=Math.cos(phase)*2
    const shoulders=(broad?22:19)*(turned?.72:1)
    const hips=turned?14:18
    function stroke(x:number,y:number,mx:number,my:number,toX:number,toY:number,width:number,colour='#030303') {
      pen.strokeStyle=colour;pen.lineWidth=width
      pen.beginPath();pen.moveTo(x,y);pen.quadraticCurveTo(mx,my,toX,toY);pen.stroke()
    }
    const step=turned?0:stride
    for (const s of [-1,1]) {
      const leg=hips*.52*s, swing=step*s
      const heel=leg+s*(turned?3:1)+swing*(turned?1:6)
      const ankle=165-Math.max(0,swing)*13
      stroke(leg,86,leg*1.25,114,leg+swing*4,126,18)
      stroke(leg+swing*4,121,heel,144,heel,ankle,13.4)
      stroke(heel,ankle,heel+1,ankle+5,heel+(turned?-9:s*4),ankle+6,10)
      stroke(leg+s*6,105,heel+s*6,148,heel+s*5,ankle,1.15,'#777')
    }
    pen.translate(sway*.5,Math.abs(step)*2)
    stroke(0,29,-lean,37,-lean,50,14)
    for (const s of [-1,1]) {
      const x=shoulders*s, swing=-step*s
      const elbow=x+s*6+swing*4, hand=elbow-s*3+swing*6
      stroke(x-lean,47,x+s*4,60,elbow,75,12)
      stroke(elbow,75,hand+s*2,85,hand,101+swing*7,9)
      stroke(x-lean+s*4.8,47,x+s*9,63,elbow+s*4.5,76,1.5,'#9a9a9a')
    }
    pen.fillStyle='#020202'
    pen.beginPath()
    pen.moveTo(-shoulders-lean,42)
    pen.quadraticCurveTo(-lean,28,shoulders-lean,42)
    pen.bezierCurveTo(shoulders+4,58,hips-3,67,hips+3,94)
    pen.quadraticCurveTo(0,100,-hips-3,94)
    pen.bezierCurveTo(-hips,74,-shoulders-6,61,-shoulders-lean,42)
    pen.fill()
    pen.lineWidth=2;pen.strokeStyle='#959595'
    pen.beginPath();pen.moveTo(-shoulders-lean,43);pen.quadraticCurveTo(-lean,28,shoulders-lean,43);pen.stroke()
    const head=-lean-(turned?5:0)
    pen.beginPath(); pen.ellipse(head,17,turned?12:13,16,-.09,0,Math.PI*2);pen.fill()
    if (turned) {pen.beginPath();pen.moveTo(head-10,15);pen.lineTo(head-16,21);pen.lineTo(head-9,23);pen.fill()}
    pen.beginPath();pen.ellipse(head,17,12,15,-.09,Math.PI*1.07,Math.PI*1.89);pen.stroke()
    pen.restore()
  }
  return image
}

export class SceneFailure extends Error {}
// The sprite number and how red the figure is travel in one value: 64 sprites, 32 shades.
const marked=(sprite:number,red:number)=>sprite+64*Math.round(clamp(red)*31)
export function createInk(canvas:HTMLCanvasElement,gl:WebGL2RenderingContext,group:Walker[],crowd?:Crowd) {
  const stops=crowd?stations(crowd):[]
  const program=gl.createProgram()!
  for (const [type,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]] as const) {
    const shader=gl.createShader(type)!
    gl.shaderSource(shader,src); gl.compileShader(shader)
    const compiled=gl.getShaderParameter(shader,gl.COMPILE_STATUS)
    const log=compiled?'':gl.getShaderInfoLog(shader)
    gl.attachShader(program,shader);gl.deleteShader(shader)
    if (!compiled) {
      gl.deleteProgram(program)
      throw new SceneFailure('Your graphics driver could not compile the scene.',{cause:log})
    }
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program,gl.LINK_STATUS)) {
    const log=gl.getProgramInfoLog(program)
    gl.deleteProgram(program)
    throw new SceneFailure('Your graphics driver could not link the scene’s shaders.',{cause:log})
  }
  gl.useProgram(program)
  const texture=gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D,texture)
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,figures())
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR)
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE)
  gl.generateMipmap(gl.TEXTURE_2D)
  const view=gl.getUniformLocation(program,'viewport'),shadow=gl.getUniformLocation(program,'shadow')
  const lamp=gl.getUniformLocation(program,'lamp'),elevation=gl.getUniformLocation(program,'elevation')
  const memory=new Float32Array((group.length+1)*8)
  const buffer=gl.createBuffer()!
  gl.bindBuffer(gl.ARRAY_BUFFER,buffer)
  gl.bufferData(gl.ARRAY_BUFFER,memory.byteLength,gl.DYNAMIC_DRAW)
  for (let i=0;i<2;i++) {
    gl.enableVertexAttribArray(i)
    gl.vertexAttribPointer(i,4,gl.FLOAT,false,32,16*i)
    gl.vertexAttribDivisor(i,1)
  }
  gl.enable(gl.BLEND)
  gl.blendFuncSeparate(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA,gl.ONE,gl.ONE_MINUS_SRC_ALPHA)
  const slots=group.map((person,i)=>({person,i,x:0,y:0,size:0,alpha:0,tile:0,ink:0,stretch:0,red:0}))
  const share=crowd?.shut_who??0
  const order=[...slots]
  let first=true
  function resize(l:Layout) {
    const dpr=Math.min(devicePixelRatio,2,Math.sqrt(4200000/(l.w*l.h)))
    canvas.width=Math.round(l.w*dpr); canvas.height=Math.round(l.h*dpr)
    gl.viewport(0,0,canvas.width,canvas.height);gl.uniform2f(view,l.w,l.h)
  }
  function draw(l:Layout,f:Frame,light:Light,scale:number,rise:number,stop:number,steps:number,
    you:{age?:number,male?:number,weight_kg?:number,pregnant?:number},reveal=1) {
    const w=l.width*scale, base=l.base, t=f.time
    gl.uniform4f(lamp,l.x,base,w,light==='open'?2:light==='fog'?1:0)
    gl.uniform1f(elevation,rise)
    const unit=Math.min(l.w,l.h)
    const personStop=stop>=0 && f.index>=stop
    const leftBehind=personStop && f.index>stop && rise<1
    const turn=personStop ? f.index>stop?1:ease(f.phase*2.1) : 0
    const youX=l.x+w*(-.052-.173*turn)
    const youY=base+w*((l.narrow?.236:.145)-.106*turn)
    const youH=w*((l.narrow?.063:.038)-.012*turn)
    // The opening: first the colour runs through the crowd, then the crowd parts. It closes up again as the walk begins.
    const early=f.step===0?1-ease((f.phase-.42)/.4):0
    const part=share>0&&share<1?early*ease((reveal-.34)/.66):0, seam=(share-.5)*part
    const from=overview(l,0),to=overview(l,1)
    const farX=to[0]-from[0],farY=to[1]-from[1]
    for (const s of slots) {
      const a=s.person, d=(a.depth+10-t*.048)%1, persp=1/(1-.817*d*d)
      const terminated=a.stop>=0 && f.index>=a.stop
      const still=terminated ? f.index>a.stop ? 1:ease((f.phase-.04)*1.8) : 0
      const spread=(f.step===0?.385:.189)+Math.max(0,persp-1.38)*.68
      const gapWidth=(.008+.027*clamp(persp-1.26))*(1+1.3*part)
      const lane=a.lane+(a.side-a.lane)*part
      let dx=lane*spread+Math.sign(lane-seam)*gapWidth*ease(Math.abs(lane-seam)*55)
      let dy=-.078+.16*(persp-1)+dx*l.skew+.019*a.seed
      // At the threshold an adult is about 1/30 of the height of a sheet.
      let size=.015+.013*(persp-1)
      const side=a.rank%2?1:-1
      let red=a.out?early*ease(reveal*3.2-d*1.1):0
      let alpha=ease((d-.27)*4.6)*ease((1-d)*30)
      if (dy<0) {
        dx=Math.sign(dx)*Math.min(Math.abs(dx),f.step===0?.224:.118)
        if (light==='fog') {
          // A sparse second plane of larger shadows, seen through the tracing paper.
          if (a.seed>.956) {
            size*=2.3
            dy-=.085*(1-ease(d/.70))
            alpha*=.62
          } else alpha*=.075
        }
      }
      if (dy<0 && light==='shut') alpha=0
      if (terminated) {
        const row=Math.floor(a.rank/58)
        const destX=side*(.153+((a.rank>>1)%29)*.0104+a.seed*.009+row*.002)
        const destY=.004+row*.007+a.seed*.009+destX*l.skew
        dx+=(destX-dx)*still
        dy+=(destY-dy)*still
        size+=(.022+row*.00038-size)*still
        const past=f.index-a.stop
        if (a.who) red=still
        alpha+=(1-alpha)*still
        if (past>0) alpha*=1-ease((past-1+f.phase)*1.3)
      }
      let x=l.x+w*dx, y=base+w*dy
      const close=Math.abs(x-youX)/youH
      if (close<.49 && y>youY-youH*.4 && y<youY+youH*.79) {
        const gap=ease(1-close/.49)
        x+=(x>youX?1:-1)*gap*youH*.26
        alpha*=1-gap*.81
      }
      if (!l.narrow) alpha*=ease((x/l.w-.28)*6)
      let h=w*size
      if (rise>0) {
        const passed=a.stop<0
        const anchor=stops[a.stop],pos=passed?1:anchor?.t??(a.stop+.5)/steps
        const u=(a.rank+.5)/a.total
        const direction=anchor?.side??side
        const limit=direction<0?.554:.767
        const length=l.narrow?.177:Math.abs(l.w*limit-from[0]-farX*pos)/unit
        const density=Math.min(1,Math.sqrt(a.total/500))
        const spread=Math.min(length-.036,.026+density*.195)
        const lateral=(a.rank*.618033989+a.seed*.012)%1
        const depth=(a.rank*.414213562+a.seed*.016)%1
        const bend=unit*((l.narrow?.37:.44)*u)
        const off=passed?bend:direction*unit*(.023+spread*lateral*(1-.15*depth))
        const vertical=passed?-.084*u-.036*u*(1-u)+(a.seed-.5)*(.024-.019*u):
          .009+depth*(.013+.035*density)*(.45+.55*Math.sin(lateral*2.96+.16))+.005*lateral
        const ax=from[0]+farX*pos+off
        const ay=from[1]+farY*pos+unit*vertical
        x+=(ax-x)*rise; y+=(ay-y)*rise; h+=(unit*(passed?.008-.004*u:.0105-.003*density)-h)*rise
        alpha+=(1-alpha)*rise
      }
      s.x=x; s.y=y
      s.size=h*(a.age!=null && a.age>=65?.966:1)
      s.stretch=.50*(a.weight?1+Math.max(-.1,Math.min(.22,(a.weight-88)*.0034)):1)*(a.pregnant?1.09:1)
      s.ink=(dy<0 && light==='fog'?.33:.016+.19*a.seed+.13*(1-clamp(d*1.35)))*(1-rise)+rise*(.02+.08*a.seed)
      s.alpha=alpha
      s.red=red
      s.tile=(a.male===1?8:0)+(a.age!=null && a.age>=65?16:0)+(still>.65?32:0)+
        (still>.65||rise>.8?0:Math.floor((a.seed*8+t*9)%8))
    }
    order.sort((a,b)=>a.y-b.y||a.i-b.i)
    let n=0
    for (const s of order) {
      if (s.alpha<.01||s.y<0||s.y-s.size>l.h||s.x < -s.size || s.x>l.w+s.size) continue
      memory[n++]=s.x; memory[n++]=s.y; memory[n++]=s.size*s.stretch;memory[n++]=s.size
      memory[n++]=marked(s.tile,s.red);memory[n++]=s.alpha;memory[n++]=s.ink;memory[n++]=(s.x-l.x)/w*1.44
    }
    const pos=stop<0?1:stops[stop]?.t??(stop+.5)/steps
    const x=youX*(1-rise)+(from[0]+farX*pos+unit*(stop<0?0:(stops[stop]?.side??-1)*.027))*rise
    const y=youY*(1-rise)+(from[1]+farY*pos+unit*.006)*rise
    const h=youH*(1-rise)+unit*.03*rise
    const weight=you.weight_kg??88
    const stretch=.51*(1+Math.max(-.10,Math.min(.22,(weight-88)*.0034)))*(you.pregnant?1.09:1)
    const tile=(you.male===1?8:0)+((you.age??0)>=65?16:0)+(turn>.6?32:Math.floor(t*9)%8)
    memory.set([x,y,h*stretch,h,marked(tile,turn),leftBehind?rise:1,2,-.34],n)
    gl.bufferSubData(gl.ARRAY_BUFFER,0,memory,0,n+8)
    gl.clear(gl.COLOR_BUFFER_BIT)
    for (const pass of [1,0]) {
      gl.uniform1i(shadow,pass)
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP,0,4,n/8+1)
    }
    if (first) {
      first=false
      if (gl.isContextLost()||gl.getError()!==gl.NO_ERROR)
        throw new SceneFailure('The graphics system could not draw the first frame.')
    }
    // Where the names of the two halves go: over the middle of each, a little way up the road.
    const near=.80, wide=(.385+.68*Math.max(0,1/(1-.817*near*near)-1.38))
    const over=(lane:number,side:number):[number,number]=>[l.x+w*(lane*wide+side*.05),base+w*((l.narrow?.135:.15)+lane*wide*l.skew)]
    return {x,y,h,halves:{out:over(-.5+share/2,-1),rest:over(share/2,1)}}
  }
  // Free the shaders, texture and vertex buffer when the crowd is rebuilt for another trial.
  function dispose() {
    gl.useProgram(null)
    gl.bindBuffer(gl.ARRAY_BUFFER,null)
    gl.deleteBuffer(buffer)
    gl.deleteTexture(texture)
    gl.deleteProgram(program)
    slots.length=0
    order.length=0
  }
  return {draw,resize,dispose}
}
