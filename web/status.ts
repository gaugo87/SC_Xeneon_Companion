// The ship is viewed from above, nose up. Project each track away from the
// flight axis as it passes aft. All coordinates stay local to the scan panel.
namespace QuantumWake {
  const motion=matchMedia("(prefers-reduced-motion: reduce)")
  let canvas:HTMLCanvasElement,ctx:CanvasRenderingContext2D|null
  let traveling=false,eta:number|undefined,frame=0,last=0,speed=0
  const layers=[
    {count:80,rate:.58,length:4,width:1,color:"#4388f4"},
    {count:45,rate:1.13,length:22,width:1.15,color:"#228dff"},
    {count:13,rate:1.72,length:52,width:1.4,color:"#39d7ff"},
    {count:6,rate:2.08,length:76,width:1.15,color:"#868eff"}
  ]
  type Particle={tail:CanvasGradient,rate:number,width:number,length:number,
    side:number,lane:number,phase:number,light:number}
  const particles:Particle[]=[]
  function scatter(p:Particle){
    p.lane=.155+Math.random()*.325
    p.light=.50+Math.random()*.5
  }
  function seed(){
    for(const layer of layers){
      // A unit-length gradient is stretched along each particle's velocity.
      const tail=ctx!.createLinearGradient(0,-1,0,0)
      tail.addColorStop(0,layer.color+"00")
      tail.addColorStop(.68,layer.color+"94")
      tail.addColorStop(.94,layer.color)
      tail.addColorStop(1,"#eaffff")
      for(let i=0;i<layer.count;i++){
        const depth=.72+Math.random()*.55
        const p={tail,rate:layer.rate*depth,length:layer.length*depth,width:layer.width*depth,
          side:i%2?1:-1,lane:0,phase:(i+Math.random())/layer.count,light:0}
        scatter(p)
        particles.push(p)
      }
    }
  }
  function paint(now:number){
    const g=ctx!
    const dt=Math.max(0,Math.min(.06,(now-last)/1000))
    last=now
    // Ramp up on entry and coast down for the last two seconds if ETA is known.
    const target=valid(eta)&&eta>=0 ? .22+.78*Math.min(1,eta/2) : 1
    speed+=(target-speed)*(1-Math.exp(-dt*5))
    const {width:w,height:h}=canvas
    g.clearRect(0,0,w,h)
    for(const p of particles){
      p.phase+=p.rate*speed*dt
      if(p.phase>=1){p.phase-=1;scatter(p)}
      const t=p.phase
      const y=t*(.71+.29*t)
      const dx=p.lane*p.side*w
      const x=w*.5+dx*(.67+.62*y)
      const fade=Math.min(1,y*8,(1-y)*6,(w*.5-Math.abs(x-w*.5))/(w*.085))
      if(fade<=0)continue
      const length=2+p.length*speed*(.6+.7*t)
      const width=p.width*(.8+.4*t)
      const alpha=p.light*fade*(.46+.54*speed)
      g.setTransform(width,0,dx*.62*length/h,length,x,y*h)
      g.fillStyle=p.tail
      if(p.length>28){
        g.globalAlpha=alpha*.14
        g.fillRect(-2,-1,4,1)
      }
      g.globalAlpha=alpha
      g.fillRect(-.5,-1,1,1)
      if(p.length<8||p.length>28){
        // Keep the tip a pinprick even as the trail stretches behind it.
        g.fillStyle=p.length<8?"#8cccff":"#cefbff"
        g.fillRect(-.57,-width/length,1.14,width/length)
      }
    }
    g.resetTransform()
    frame=requestAnimationFrame(paint)
  }
  function sync(){
    const play=traveling&&!motion.matches&&!document.hidden
    if(play===!!frame)return
    if(!play){
      cancelAnimationFrame(frame)
      frame=0;canvas.hidden=true
      return
    }
    canvas=get("qtWake") as HTMLCanvasElement
    ctx=canvas.getContext("2d")
    if(!ctx)return
    if(!particles.length)seed()
    canvas.hidden=false
    speed=.15
    last=performance.now()
    paint(last)
  }
  export function update(jump:boolean,seconds?:number){
    eta=seconds
    traveling=jump
    sync()
  }
  motion.addEventListener("change",sync)
  document.addEventListener("visibilitychange",sync)
}

namespace FlightStatus {
  const lamps=[
    ["shields","Shields","M12 2l9 4v5c0 5-5 9-9 11-4-2-9-6-9-11V6Z"],
    ["weapons","Weapons","M3 21l6-6m0 0-3-3L17 2l5 5-10 11Z"],
    ["radar","Radar","M12 2v5m0 10v5M2 12h5m10 0h5M19 12a7 7 0 1 1-14 0 7 7 0 1 1 14 0M12 11v2"],
    ["cooling","Cooling","M14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M11 10C3 2 20 0 15 6l-2 4M14 12c12-1 4 14 1 6l-2-4M10 13C5 23-3 9 5 11l5 1"],
    ["power","Power","M12 2v10M7 5a9 9 0 1 0 10 0"],
    ["thrusters","Thrusters","M4 13l8-8 8 8M4 20l8-8 8 8"],
    ["drive","Drive","M12 2l9 10-9 10-9-10ZM7 12h10"]
  ]
  const parts=["Head","Torso","Left arm","Right arm","Left leg","Right leg"]
  const side=[0,1,1,0,1,0]
  const xy=[[50,10],[50,29],[64,43],[36,43],[57,76],[43,76]]
  const grade=["","Severe","Moderate","Minor"]
  let last="", lastBody=""
  export function mount(){
    get("image").insertAdjacentHTML("beforebegin",'<div id="shipPulse" aria-hidden="true"><i></i><i></i><b></b></div>')
    get("name").insertAdjacentHTML("afterend",'<div id="threat" hidden role="alert">'+
      svg("M12 2L1 22h22ZM12 8v7m0 2v2")+'<span></span></div><div id="law" hidden><span id="jurisdiction"></span><span id="crime" role="img" hidden></span></div>')
    get("image").insertAdjacentHTML("beforebegin",'<canvas id="qtWake" width="480" height="240" aria-hidden="true" hidden></canvas>')
    get("image").insertAdjacentHTML("afterend",'<div id="transit" hidden><div id="orbit"><i></i></div><span id="qtTarget"></span>'+
      '<div class="countdown"><small>QT »</small><b id="qtTime"></b></div></div>'+
      '<div id="warnings" role="status" hidden></div><div id="injuries" hidden></div>')
  }
  function time(value?:number){
    if(!valid(value)||value<0)return "—"
    const s=Math.ceil(value)
    const two=(n:number)=>String(n).padStart(2,"0")
    return (s>=3600?Math.floor(s/3600)+":":"")+two(Math.floor(s/60)%60)+":"+two(s%60)
  }
  function warning(n?:number):n is number{return valid(n)&&n>=3&&n<=6}
  let radarHigh=false,fade=0
  function pulse(s?:Ship["signals"]){
    const node=get("shipPulse"),missile=warning(s?.missile),radar=warning(s?.radar)
    node.classList.toggle("incoming",missile)
    if(missile||!s){
      clearTimeout(fade);node.classList.remove("echo")
    }else if(radar&&!radarHigh){
      clearTimeout(fade)
      node.classList.remove("echo")
      void node.offsetWidth
      node.classList.add("echo")
      fade=window.setTimeout(()=>node.classList.remove("echo"),1500)
    }
    node.querySelector("b")!.textContent=tr("Radar alert")
    radarHigh=radar
  }
  function signals(s?:Ship["signals"]){
    const tag=Locale.language+JSON.stringify(s)
    if(last===tag)return
    last=tag
    pulse(s)
    const threat=get("threat"),warningBox=get("warnings")
    const missile=s?.missile
    threat.hidden=!warning(missile)
    // Only the flashing major state uses the incoming indication. A RADR
    // lamp does not identify a lock source or confirm a component failure.
    threat.classList.toggle("danger",missile===5||missile===6)
    threat.querySelector("span")!.textContent=tr(missile===5?"Missile incoming":"Missile alert")
    warningBox.replaceChildren()
    const counts=[0,0]
    for(const [key,label,icon] of lamps){
      const code=s?.[key]
      if(!warning(code))continue
      const el=document.createElement("div")
      const col=key==="shields"||key==="radar"?0:key==="weapons"?1:counts[1]<=counts[0]?1:0
      el.dataset.signal=key
      el.className="lamp"+(code>=5?" major":"")+(key!=="radar"&&(code===3||code===5)?" flashing":"")
      el.title=tr(key==="radar"?"Radar warning · possible lock":"System warning")+" · "+tr(label)
      el.setAttribute("aria-label",el.title)
      el.innerHTML=svg(icon)
      if(key!=="radar")el.append(tr(label))
      el.style.gridColumn=String(col+1);el.style.gridRow=String(4-counts[col]++)
      warningBox.append(el)
    }
    warningBox.hidden=!warningBox.childElementCount
  }
  function injuryMap(tiers?:number[],imageVisible=false){
    const panel=get("injuries")
    const tag=Locale.language+String(imageVisible)+JSON.stringify(tiers)
    if(tag===lastBody)return
    lastBody=tag
    panel.replaceChildren()
    panel.classList.toggle("labelsOnly",!imageVisible)
    for(const [i,name] of parts.entries()){
      const tier=tiers?.[i]
      if(!tier||!grade[tier])continue
      const label=document.createElement("div")
      label.className="injury tier"+tier+(side[i]?" right":"")
      label.style.setProperty("--ax",xy[i][0]+"%")
      label.style.setProperty("--ay",xy[i][1]+"%")
      const caption=tr(name)+" · T"+tier+" · "+tr(grade[tier])
      label.setAttribute("aria-label",caption)
      label.title=tr("Last injury reported in Game.log")
      const title=document.createElement("b")
      title.textContent=tr(name)
      label.append(title,"T"+tier+" · "+tr(grade[tier]))
      panel.append(label)
    }
    panel.hidden=!panel.childElementCount
  }
  let lastCrime=""
  function crimeBadge(level:number|undefined){
    const badge=get("crime")
    const known=valid(level)&&Number.isInteger(level)&&level>=0&&level<=5
    const key=Locale.language+"/"+(known?level:"unknown")
    if(lastCrime===key)return
    lastCrime=key
    badge.replaceChildren()
    badge.hidden=!known
    badge.removeAttribute("aria-label");badge.removeAttribute("title")
    delete badge.dataset.level
    if(!known)return
    badge.dataset.level=String(level)
    badge.className=level===0?"clear":level<3?"wanted":"wanted high"
    badge.title=tr("CrimeStat level {n}").replace("{n}",String(level))
    badge.setAttribute("aria-label",badge.title)
    const ns="http://www.w3.org/2000/svg"
    const icon=document.createElementNS(ns,"svg")
    icon.setAttribute("aria-hidden","true")
    icon.setAttribute("viewBox","0 0 44 52")
    function line(d:string,width:number,opacity=1){
      const path=document.createElementNS(ns,"path")
      path.setAttribute("d",d)
      path.setAttribute("stroke-width",String(width))
      path.setAttribute("opacity",String(opacity))
      icon.append(path)
      return path
    }
    line("M8 5H36L42 11V29L22 48 2 29V11Z",2).setAttribute("fill","currentColor")
    line("M3 16H7V27L13 33M41 16H37V27L31 33",1.45,.55)
    for(let i=0;i<5;i++)line("M"+(10+i*5.2)+" 10h2.6",2.8,!level||i<level?1:.22)
    if(level===0)line("M12.5 24 19 30.5 32 16.5",3.8)
    else{
      const number=document.createElementNS(ns,"text")
      number.setAttribute("x","22");number.setAttribute("y","32")
      number.setAttribute("text-anchor","middle")
      number.setAttribute("font-size","26");number.setAttribute("font-weight","570")
      number.setAttribute("letter-spacing","0")
      number.setAttribute("fill","currentColor");number.setAttribute("stroke","none")
      number.textContent=String(level)
      icon.append(number)
    }
    badge.append(icon)
  }
  export function update(f:Frame|undefined,ship:Ship|undefined,foot:boolean,tiers?:number[]){
    const a=f?.actor?.state,q=ship?.quantum
    const j=a?.location?.jurisdiction
    get("law").hidden=!j&&!valid(a?.crime)
    set("jurisdiction",j||"")
    get("jurisdiction").title=j||""
    crimeBadge(a?.crime)
    const jumping=q?.state===4
    QuantumWake.update(jumping,q?.eta)
    get("transit").hidden=!jumping
    root.classList.toggle("jumping",jumping)
    set("qtTarget",jumping?q?.target||tr("Quantum travel"):"")
    set("qtTime",jumping?time(q.eta):"")
    signals(ship?.signals)
    injuryMap(foot?tiers:undefined,!get("image").hidden)
  }
}
