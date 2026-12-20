// Halo arcs follow the SDK face order: front, rear, port, starboard.
namespace ShieldField {
  const tau=Math.PI*2
  const clamp=(n:number)=>Math.max(0,Math.min(1,n))
  const motion=matchMedia("(prefers-reduced-motion: reduce)")
  type Face={from:number,to:number,start:number,duration:number}
  let key="",faces:Face[]=[],raf=0,stamp=0,simulation=false
  let canvas:HTMLCanvasElement,ctx:CanvasRenderingContext2D
  let mesh:Panel[]=[]
  type Panel={mid:number,half:number,source:number,outer:Path2D,inner:Path2D,ticks:Path2D}
  const curve=(x:number)=>Math.sign(x)*Math.abs(x)**.89
  function point(angle:number,radius=1):[number,number]{
    return [199*curve(Math.sin(angle))*radius,-141*curve(Math.cos(angle))*radius]
  }
  function arc(mid:number,span:number,radius:number,taper=false){
    const path=new Path2D()
    const steps=Math.max(8,2*Math.ceil(46*span))
    for(let i=0;i<=steps;i++){
      const u=2*i/steps-1
      const r=taper ? .93+.07*Math.abs(u)**1.85 : radius
      const [x,y]=point(mid+span*u,r)
      if(i)path.lineTo(x,y)
      else path.moveTo(x,y)
    }
    return path
  }
  function panels(count:number){
    const parts:Panel[]=[]
    function add(lo:number,hi:number,source:number){
      const mid=(lo+hi)/2,half=(hi-lo)/2
      const ticks=new Path2D()
      const n=half<.4?4:8
      for(let i=0;i<=n;i++){
        const angle=lo+(hi-lo)*i/n
        ticks.moveTo(...point(angle,.995))
        ticks.lineTo(...point(angle,1.021))
      }
      parts.push({mid,half,source,ticks,outer:arc(mid,half,1),inner:arc(mid,half,.958)})
    }
    for(const [a,side] of [[0,0],[tau/2,1],[-tau/4,2],[tau/4,3]]){
      const start=a-tau/8+.045,end=a+tau/8-.045
      if(count===2&&side>=2){
        // The side halves belong to the same emitter as the adjacent nose or tail.
        add(start,a-.012,side===2?1:0)
        add(a+.012,end,side===2?0:1)
      }else add(start,end,count===1?0:side)
    }
    return parts
  }
  const palette:[number,number[]][]=[
    [0,[253,79,80]],[.22,[255,102,90]],[.48,[255,180,89]],
    [.6,[255,213,122]],[.79,[92,205,255]],[1,[82,232,255]]
  ]
  function tint(level:number){
    const i=Math.max(1,palette.findIndex(([stop])=>level<=stop))
    const [lo,a]=palette[i-1],[hi,b]=palette[i]
    const rgb=a.map((v,j)=>Math.round(v+(b[j]-v)*(level-lo)/(hi-lo)))
    return (alpha:number,white=0)=>{
      const color=white?rgb.map(v=>Math.round(v+(255-v)*white)):rgb
      return "rgba("+color.join(",")+","+alpha+")"
    }
  }
  function line(path:Path2D,color:string,width:number,blur=0){
    ctx.strokeStyle=color;ctx.lineWidth=width
    if(blur){ctx.shadowColor=color;ctx.shadowBlur=blur}
    ctx.stroke(path)
    if(blur)ctx.shadowBlur=0
  }
  function drawPanel(p:Panel,level:number){
    const guide="rgba(99,165,208,.32)"
    line(p.outer,guide,1)
    line(p.inner,"#3161837d",.7)
    line(p.ticks,guide,1.1)
    if(level<=0)return
    // Draw the same geometry for charging and loss. Only the current level
    // determines the tint and length, so repeated updates cannot restart a flash.
    const {mid,half}=p,span=half*(.025+.975*level),color=tint(level)
    const outer=arc(mid,span,1),inner=arc(mid,span,1,true)
    const band=new Path2D(outer)
    band.addPath(inner)
    const wash=ctx.createLinearGradient(...point(mid,.79),...point(mid,1.02))
    wash.addColorStop(0,color(0))
    wash.addColorStop(.8,color(.07))
    wash.addColorStop(1,color(.44))
    ctx.fillStyle=wash;ctx.fill(band,"evenodd")
    line(outer,color(.9),1.9,14)
    line(arc(mid,span,.997),color(.95,.55),.8)
    line(inner,color(.65),.9)
    const tips=new Path2D()
    for(const a of [mid-span,mid+span]){
      const [x,y]=point(a)
      tips.moveTo(x+2.1,y)
      tips.arc(x,y,2.1,0,tau)
    }
    ctx.fillStyle=color(.99,.52);ctx.shadowColor=ctx.fillStyle;ctx.shadowBlur=8
    ctx.fill(tips);ctx.shadowBlur=0
    const [x,y]=point(mid,.91)
    ctx.beginPath();ctx.moveTo(x-3.1,y);ctx.lineTo(x,y-3.1);ctx.lineTo(x+3.1,y);ctx.lineTo(x,y+3.1)
    ctx.fillStyle=color(.85,.2);ctx.fill()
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
      const f=faces[p.source]
      drawPanel(p,motion.matches?f.to:value(f,now))
      moving||=!motion.matches&&progress(f,now)<1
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
