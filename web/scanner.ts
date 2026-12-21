namespace Notifications {
  const {element:E,btn:B}=LeftPanel
  type Box=[number,number,number,number]
  type Topic="enabled"|"refinery"|"wallet"|"errors"
  type Pref=Record<Topic,boolean>&{detached:boolean,pos:[number,number],signal:Record<string,Box>}
  type Reading={at:number,size:[number,number],image?:string,passes:{text:string}[][]}
  type Alert={topic:Topic,title:string,detail:string,signature?:number}
  const key="mining.scans.v1"
  function read<T>(name:string,fallback:T):T{
    try{return JSON.parse(localStorage.getItem(name)||"null")??fallback}catch{return fallback}
  }
  function save(name:string,v:unknown){
    try{localStorage.setItem(name,JSON.stringify(v));return true}catch{return false}
  }
  const preferences=():Pref=>({enabled:false,refinery:true,wallet:false,errors:false,detached:false,
    pos:[0.98,0.06],signal:{},...read<Partial<Pref>>(key,{})})
  let prefs=preferences()
  let ch:Channel="LIVE",nextEvent=0,checking=false,lastError="",epoch=0,ship="",lastRead=0,reading=false
  let candidate=0,gaps=0,lastSeen=0,lastRefresh=0,timeout=0
  let current:Alert|undefined,revision=0
  const queue:Alert[]=[]
  function clear(){
    revision++
    clearTimeout(timeout)
    document.getElementById("scanNotice")?.remove()
    if(current&&prefs.detached)void invoke("dismiss_alert",{}).catch(()=>{})
    current=undefined
  }
  function advance(){
    if(current)return
    while(queue.length){
      const next=queue.shift()!
      if(prefs[next.topic]){void show(next);return}
    }
  }
  async function show(item:Alert){
    const {title,detail,signature}=item
    const token=++revision
    current=item
    let detached=false
    if(prefs.detached){
      try{
        await invoke("show_alert",{title,detail,signature:signature??null,pos:prefs.pos})
        detached=true
      }catch{ /* Fall back to the dashboard if the game has lost focus. */ }
    }
    if(token!==revision)return
    if(!detached){
      const node=document.getElementById("scanNotice")??E("div","")
      node.id="scanNotice";node.classList.toggle("ore",!!signature);node.setAttribute("role","status")
      node.replaceChildren(E("strong","",title))
      if(signature)node.append(E("small","","RS "+signature))
      if(detail)node.append(E("span","",detail))
      root.append(node)
    }
    if(!signature)timeout=window.setTimeout(()=>{if(token===revision){clear();advance()}},5000)
  }
  function enqueue(topic:Exclude<Topic,"enabled">,title:string,detail:string){
    if(!prefs[topic])return
    queue.push({topic,title,detail})
    advance()
  }
  function releaseRock(){
    candidate=gaps=lastSeen=0
    if(current?.signature){clear();advance()}
  }
  function rock(signature:number,title:string,detail:string){
    lastSeen=Date.now();gaps=0
    if(current?.signature===signature){
      if(prefs.detached&&lastSeen-lastRefresh>=1000){
        lastRefresh=lastSeen
        void invoke("show_alert",{title,detail,signature,pos:prefs.pos}).catch(()=>{})
      }
      return
    }
    // A preempted alert resumes at the head of the queue after the scan.
    if(current&&!current.signature)queue.unshift(current)
    clear()
    lastRefresh=lastSeen
    void show({topic:"enabled",title,detail,signature})
  }
  window.addEventListener("storage",e=>{
    if(e.key!==key)return
    const previous=prefs,next=preferences()
    const changed=previous.detached!==next.detached||String(previous.pos)!==String(next.pos)
    if(current&&(!next[current.topic]||changed)){
      if(next[current.topic]&&!current.signature)queue.unshift(current)
      clear()
    }
    prefs=next
    for(let i=queue.length-1;i>=0;i--)if(!prefs[queue[i].topic])queue.splice(i,1)
    if(previous.enabled!==next.enabled||JSON.stringify(previous.signal)!==JSON.stringify(next.signal)){
      epoch++;lastRead=0;releaseRock()
    }
    advance()
    if(document.getElementById("rfPrefs"))paint()
  })
  async function events(channel:Channel){
    checking=true
    try{
      const events=await invoke<[string,string,number][]>("refinery_events",{channel})
      if(!events?.length||ch!==channel)return
      const k="mining.done."+channel
      const seen=read<string[]>(k,[])
      let changed=false
      for(const [stamp,station,count] of events.slice().reverse()){
        const id=stamp+"/"+station
        if(seen.includes(id))continue
        seen.push(id);changed=true
        const delay=Date.now()-Date.parse(stamp)
        if(delay>=-5000&&delay<30000){
          enqueue("refinery",count>1?count+" "+tr("Refinery orders completed"):tr("Refinery order completed"),station)
        }
      }
      if(changed)save(k,seen.slice(-100))
    }catch{ /* first journal index may still be opening */ }
    finally{checking=false}
  }
  function digits(passes:Reading["passes"]){
    const choices=new Set<number>()
    let votes=0
    for(const lines of passes){
      let found=false
      for(const {text} of lines){
        // The game groups the last three digits. A detached leading glyph
        // before an already complete five-digit RS cannot be part of it.
        const label=text.trim().replace(/^\d\s+(?=\d{2}[.,\s]\d{3}$)/,"")
        const match=label.match(/^[^\d]{0,3}(\d{1,2}\s*[.,]?\s*\d{3})[^\w\d%]{0,2}$/)
        if(!match)continue
        choices.add(Number(match[1].replace(/\D/g,"")))
        found=true
      }
      if(found)votes++
    }
    // Two contrast passes can confirm one frame. Duplicate lines within a
    // pass never count as separate votes. Reject competing numbers.
    return {value:choices.size===1?[...choices][0]:0,confirmed:votes>=2}
  }
  async function signal(channel:Channel,token:number){
    reading=true
    try{
      const frame=await invoke<Reading>("scan_game",{channel,kind:"signal",areas:prefs.signal})
      if(token!==epoch||!prefs.enabled||Date.now()-frame.at>1000)return
      const {value,confirmed}=digits(frame.passes),ore=value?Mining.identify(value):undefined
      // Repeated OCR agreement cannot resolve an unknown or ambiguous ore.
      if(!ore){
        candidate=0
        if(++gaps>=3)releaseRock()
        return
      }
      if(confirmed||value===candidate){
        rock(value,ore.name+" ×"+ore.rocks+(ore.estimated?"?":""),ore.others.join("  ·  "))
      }
      candidate=value
    }catch(e){
      if(token!==epoch||String(e)==="Game focus required"||String(e)==="Scan busy")return
      if(lastError!==String(e)){lastError=String(e);enqueue("errors",tr("Automatic rock scan"),tr(lastError))}
      lastRead=Date.now()+3000
    }finally{reading=false}
  }
  let balance:number|undefined,owner="",fault=""
  const failures=new Set(["Check passphrase","Unsupported game version","Telemetry unavailable","Signal lost","Stream ended"])
  export function tick(v:Snapshot,c:Channel){
    if(ch!==c||v.demo_mode||!v.channel){
      if(ch!==c||current||queue.length){queue.length=0;clear();epoch++}
      ch=c;nextEvent=0;balance=undefined;fault=""
    }
    const now=Date.now(),f=v.frame,model=f?.vehicle?.state?.class_name??""
    const live=v.channel===c&&!v.demo_mode
    if(live&&!checking&&now>=nextEvent){
      nextEvent=now+2000;void events(c)
    }
    const account=[c,v.session,v.outfit_epoch].join("/")
    const value=f?.actor?.state?.uec_balance
    if(live&&f?.game?.state===3&&value!=null&&Number.isSafeInteger(value)&&value>=0){
      if(balance!=null&&owner===account&&value!==balance){
        const delta=value-balance
        enqueue("wallet",tr("Wallet"),(delta>0?"+":"−")+amount(Math.abs(delta))+" aUEC")
      }
      owner=account;balance=value
    }else balance=undefined
    if(live&&failures.has(v.status)&&!fault){
      fault=v.status
      enqueue("errors",tr("Game telemetry"),tr(fault))
    }else if(v.status==="Connected")fault=""
    const active=prefs.enabled&&v.focus&&live&&f?.game?.state===3&&
      !f.game.menu_open&&f.actor?.state?.locomotion===3&&Mining.isMiner(model)?[c,v.session,model].join("/"):""
    if(active!==ship){ship=active;epoch++;lastRead=0;lastError="";releaseRock()}
    if(current?.signature&&now-lastSeen>1250)releaseRock()
    if(ship&&v.ready&&!reading&&now-lastRead>=140){lastRead=now;void signal(ch,epoch)}
  }

  let size=[0,0],attempt=0
  const clamp=(n:number,lo=0,hi=1)=>Math.max(lo,Math.min(hi,n))
  const res=()=>size.join("x")
  function area():Box{
    const r=size[1]/size[0]
    return prefs.signal[res()]??[0.5-.09*r,.30,.18*r,.18]
  }
  function paint(){
    for(const k of ["enabled","refinery","wallet","errors","detached"] as const){
      const b=button("rf"+k)
      b.setAttribute("aria-checked",String(prefs[k]))
      b.querySelector("b")!.textContent=tr(prefs[k]?"ON":"OFF")
    }
    const [x,y]=prefs.pos
    Object.assign(get("alertMarker").style,{left:x*100+"%",top:y*100+"%",transform:"translate("+(-x*100)+"%,"+(-y*100)+"%)"})
    const box=get("scanRect")
    box.hidden=!size[0]
    if(size[0]){
      const [x,y,w,h]=area()
      Object.assign(box.style,{left:x*100+"%",top:y*100+"%",width:w*100+"%",height:h*100+"%"})
      set("rfSize",res()+"  ·  "+Math.round(w*size[0])+" × "+Math.round(h*size[1])+" px")
    }
  }
  function persist(){
    if(!save(key,prefs)){prefs=preferences();set(get("rfPrefs").hidden?"alertHint":"rfHint",tr("Cannot save settings"))}
    paint()
  }
  function drag(node:HTMLElement,start:(e:PointerEvent)=>((x:number,y:number)=>void)|undefined){
    node.onpointerdown=e=>{
      if(!e.isPrimary||e.button!==0)return
      const move=start(e)
      if(!move)return
      e.preventDefault();node.setPointerCapture(e.pointerId)
      const r=node.getBoundingClientRect()
      node.onpointermove=p=>{
        if(e.pointerId!==p.pointerId)return
        move(clamp((p.clientX-r.left)/r.width),clamp((p.clientY-r.top)/r.height))
        paint()
      }
      node.onpointerup=node.onpointercancel=node.onlostpointercapture=()=>{
        node.onpointermove=node.onpointerup=node.onpointercancel=node.onlostpointercapture=null
        persist()
      }
    }
  }
  export function showing(){
    return ["rfPrefs","alertPrefs"].some(id=>document.getElementById(id)?.hidden===false)
  }
  export function settings(){
    const page=E("section",""),menu=E("section","")
    page.id="rfPrefs";page.hidden=true
    menu.id="alertPrefs";menu.hidden=true
    const open=B("Notifications","",()=>{get("preferences").hidden=true;menu.hidden=false;paint()})
    open.id="openNotifications";get("preferences").querySelector("h3")!.append(open)
    const setting=(k:Topic|"detached",label:string,hint:string)=>
      '<button class="pref" id="rf'+k+'" role="switch" aria-label="'+label+'" aria-checked="false">'+
      '<span>'+label+'<small>'+hint+'</small></span><b></b></button>'
    menu.innerHTML='<h3><span>Notifications</span><button id="alertBack">Back</button></h3>'+
      setting("enabled","Automatic rock scan","Show the ore while you aim at a signature.")+
      setting("refinery","Refining completed","Show the station when an order is ready.")+
      setting("wallet","Gains","Show both credits and debits in aUEC.")+
      setting("errors","Important errors","Telemetry and rock scanner problems.")+
      '<h3><span>Rock signature</span><button id="openScans">Scan area</button></h3>'+
      setting("detached","Detach alerts","Show notifications over the game.")+
      '<div id="alertArea"><b id="alertMarker">Drag alert</b></div>'+
      '<span id="alertHint" role="status"></span>'
    page.innerHTML='<h3><span>Rock signature</span><button id="rfBack">Back</button></h3>'+
      '<p>Automatic OCR runs only in a mining ship with Star Citizen in front. No automatic screenshots are saved.</p>'+
      '<p>Switch to the game within 4 seconds. Drag the frame or resize its corner. Only the area is remembered per resolution.</p>'+
      '<button id="rfPreview">Preview in 4 s</button> <button id="rfDefault">Reset</button> <span id="rfSize"></span><span id="rfHint" role="status"></span>'+
      '<div id="rfPreviewBox" hidden><img id="rfImage" draggable="false" alt=""><div id="scanRect"><i></i></div></div>'
    root.append(menu,page)
    get("alertBack").onclick=()=>{menu.hidden=true;get("preferences").hidden=false}
    get("openScans").onclick=()=>{menu.hidden=true;page.hidden=false;paint()}
    const capture=button("rfPreview"),pic=get("rfImage") as HTMLImageElement
    get("rfBack").onclick=()=>{
      attempt++;page.hidden=true;menu.hidden=false
      pic.removeAttribute("src");get("rfPreviewBox").hidden=true
      size=[0,0];set("rfSize","");set("rfHint","");capture.disabled=false
    }
    for(const k of ["enabled","refinery","wallet","errors","detached"] as const)get("rf"+k).onclick=()=>{prefs[k]=!prefs[k];persist()}
    get("rfDefault").onclick=()=>{
      if(size[0])delete prefs.signal[res()]
      else prefs.signal={}
      persist()
    }
    capture.onclick=async()=>{
      const token=++attempt;capture.disabled=true
      try{
        for(let i=4;i>0;i--){
          if(token!==attempt)return
          set("rfHint"," "+i+" s");await new Promise(r=>setTimeout(r,1000))
        }
        if(token!==attempt)return
        const {channel}=await invoke<Snapshot>("snapshot")
        if(!channel)throw "Game focus required"
        const frame=await invoke<Reading>("scan_game",{channel,kind:"preview",areas:{}})
        if(token!==attempt)return
        pic.src=frame.image||"";size=frame.size
        get("rfPreviewBox").hidden=false;set("rfHint","");paint()
      }catch(e){if(token===attempt)set("rfHint"," "+tr(String(e)))}
      finally{if(token===attempt)capture.disabled=false}
    }
    drag(get("alertArea"),e=>{
      const r=get("alertArea").getBoundingClientRect(),m=get("alertMarker").getBoundingClientRect()
      const dx=e.target===get("alertMarker")?e.clientX-m.left:m.width/2
      const dy=e.target===get("alertMarker")?e.clientY-m.top:m.height/2
      return (x,y)=>prefs.pos=[clamp((x*r.width-dx)/(r.width-m.width)),clamp((y*r.height-dy)/(r.height-m.height))]
    })
    drag(get("rfPreviewBox"),e=>{
      if(!size[0])return
      const r=get("rfPreviewBox").getBoundingClientRect(),[x,y,w,h]=area()
      const dx=(e.clientX-r.left)/r.width-x,dy=(e.clientY-r.top)/r.height-y
      if(e.target===get("scanRect").firstElementChild){
        return (a,b)=>prefs.signal[res()]=[x,y,clamp(w+a-x-dx,22/size[0],Math.min(.33,1-x)),clamp(h+b-y-dy,14/size[1],Math.min(.33,1-y))]
      }
      const hit=e.target===get("scanRect")
      return (a,b)=>prefs.signal[res()]=[clamp(a-(hit?dx:w/2),0,1-w),clamp(b-(hit?dy:h/2),0,1-h),w,h]
    })
    paint()
  }
  export function language(){if(document.getElementById("rfPrefs"))paint()}
}
