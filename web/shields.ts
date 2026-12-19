// Orthographic ship view with four curved panels on a shallow 3D shell.
// SDK order: front, rear, port, starboard. A bubble uses the same value all around.
namespace ShieldField {
  const tau=Math.PI*2
  const clamp=(n:number)=>Math.max(0,Math.min(1,n))
  const motion=matchMedia("(prefers-reduced-motion: reduce)")
  type Face={from:number,to:number,start:number,duration:number}
  let key="",faces:Face[]=[],raf=0,stamp=0,simulation=false
  let canvas:HTMLCanvasElement,ctx:CanvasRenderingContext2D
  let mesh:Panel[]=[]
  type Panel={lo:number,hi:number,source:number,outer:Path2D,base:Path2D}
  // Project a superellipsoid with the crest closer to the viewer. The tapered
  // ends keep each quadrant legible even when all emitters have the same charge.
  function point(a:number,t:number):[number,number]{
    const curve=(u:number)=>Math.sign(u)*Math.abs(u)**.78
    const lat=(1-t)*.65,z=88*Math.sin(lat)
    const r=Math.cos(lat)*880/(880-z)
    return [191*r*curve(Math.sin(a)),-145*r*curve(Math.cos(a))+.063*z]
  }
  function arc(path:Path2D,lo:number,hi:number,t:number,move:boolean){
    const steps=34
    for(let i=0;i<=steps;i++){
      const a=lo+(hi-lo)*i/steps
      const [x,y]=point(a,t)
      if(!i&&move)path.moveTo(x,y)
      else path.lineTo(x,y)
    }
  }
  function strip(lo:number,hi:number,inside:number,outside:number){
    const p=new Path2D()
    arc(p,lo,hi,inside,true)
    arc(p,hi,lo,outside,false)
    p.closePath()
    return p
  }
  function panels(count:number){
    const parts:Panel[]=[]
    function add(a:number,b:number,source:number){
      const outer=new Path2D()
      arc(outer,a,b,1,true)
      parts.push({lo:a,hi:b,source,outer,base:strip(a,b,0,1)})
    }
    for(const [a,side] of [[0,0],[tau/2,1],[-tau/4,2],[tau/4,3]]){
      const start=a-tau/8+.047,end=a+tau/8-.047
      if(count===2&&side>=2){
        add(start,a-.012,side===2?1:0)
        add(a+.012,end,side===2?0:1)
      }else add(start,end,count===1?0:side)
    }
    return parts
  }
  function tint(level:number){
    const t=clamp(level/.88)
    return [255-174*t*t,61+138*t,77+178*t].map(Math.round).join(",")
  }
  function drawPanel(p:Panel,level:number,loss:number,charge:number){
    const mid=(p.lo+p.hi)/2
    const span=(p.hi-p.lo)/2*(.22+.78*level)
    const lo=mid-span,hi=mid+span
    const tone=tint(level),base=p.base
    const paint=(rgb:string,alpha:number)=>"rgba("+rgb+","+clamp(alpha)+")"
    const bright=[255-89*level,164+77*level,154+101*level].map(Math.round).join(",")
    ctx.fillStyle="rgba(33,81,114,.07)";ctx.fill(base)
    ctx.lineWidth=.85;ctx.strokeStyle="rgba(97,168,207,.26)";ctx.stroke(base)
    if(level>0){
      const depth=level**.76
      const powered=strip(lo,hi,0,depth)
      const color=ctx.createLinearGradient(...point(mid,0),...point(mid,1))
      color.addColorStop(0,paint(tone,.40-level*.18))
      color.addColorStop(.43,paint(tone,.58-level*.13))
      color.addColorStop(.84,paint(tone,.19+level*.08))
      color.addColorStop(1,paint(bright,.48))
      ctx.fillStyle=color;ctx.fill(powered)
      // A thin advancing edge indicates the current level. No numbers on the ship.
      const crest=new Path2D()
      arc(crest,lo,hi,depth,true)
      ctx.lineWidth=1.35;ctx.strokeStyle=paint(tone,.44+level*.34);ctx.stroke(crest)
      ctx.strokeStyle=paint(bright,.18+.14*level);ctx.lineWidth=1;ctx.stroke(powered)
      if(charge>0){
        ctx.fillStyle=paint(bright,charge*.52)
        ctx.fill(strip(lo,hi,Math.max(0,depth-.14),depth))
        ctx.strokeStyle=paint(bright,charge*.95);ctx.lineWidth=2;ctx.stroke(crest)
      }
    }
    ctx.lineWidth=1;ctx.strokeStyle=paint(tone,.1+.23*level);ctx.stroke(p.outer)
    if(loss>0){
      ctx.fillStyle=paint("255,78,65",loss*.42);ctx.fill(base)
      ctx.strokeStyle=paint("255,111,99",loss);ctx.stroke(p.outer)
    }
  }
  const progress=(f:Face,now:number)=>f.duration?clamp((now-f.start)/f.duration):1
  function value(f:Face,now:number){
    const t=progress(f,now)
    return f.from+(f.to-f.from)*(simulation?t*t*(3-2*t):1-(1-t)**2)
  }
  function paint(now:number){
    raf=0
    if(!faces.length)return
    if(now-stamp<30){raf=requestAnimationFrame(paint);return}
    stamp=now
    ctx.clearRect(-258,-155,516,310)
    let moving=false
    for(const p of mesh){
      const f=faces[p.source],pct=value(f,now)
      const t=motion.matches?1:progress(f,now)
      const loss=f.to<f.from?(1-t)**1.65:0
      const gain=f.to>f.from?Math.sin(t*Math.PI):0
      drawPanel(p,motion.matches?f.to:pct,loss,gain)
      moving||=t<1
    }
    canvas.dataset.state=moving?"moving":"steady"
    if(moving)raf=requestAnimationFrame(paint)
  }
  export function update(ship:string,data:Ship["shields"],demo:boolean){
    if(!canvas){
      canvas=get("shieldField") as HTMLCanvasElement
      const c=canvas.getContext("2d")
      if(!c)return
      ctx=c;ctx.setTransform(2,0,0,2,516,310)
    }
    if(!ctx)return
    const raw=data?.faces
    const usable=raw&&[1,2,4].includes(raw.length)&&raw.every(valid)
    const levels=usable?raw.map(clamp):valid(data?.level)?[clamp(data.level)]:[]
    if(!ship||!levels.length){
      if(raf)cancelAnimationFrame(raf)
      raf=0;faces=[];key="";canvas.hidden=true;canvas.dataset.state="idle"
      return
    }
    const next=ship+"/"+levels.length+"/"+demo
    const reset=key!==next
    if(!reset&&faces.every((s,i)=>s.to===levels[i]))return
    const now=performance.now()
    simulation=demo
    if(reset){
      key=next;mesh=panels(levels.length);canvas.hidden=false
      canvas.dataset.faces=String(levels.length)
    }
    faces=levels.map((to,i)=>{
      const old=reset?undefined:faces[i]
      if(old&&old.to===to)return old
      const from=old?value(old,now):demo?0:to
      const duration=motion.matches||from===to?0:demo?(to>from?1750:1100):to>from?260:185
      return {from,to,duration,start:now}
    })
    if(!raf)raf=requestAnimationFrame(paint)
  }
}
