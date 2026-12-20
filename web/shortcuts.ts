// Pilot shortcuts. Nothing in this window invokes a gameplay command.
namespace Shortcuts {
  const ring="M20 12a8 8 0 1 1-16 0 8 8 0 1 1 16 0"
  const aim="M12 2v5m0 10v5M2 12h5m10 0h5"
  const brackets="M9 3H3v6m12-6h6v6M3 15v6h6m12-6v6h-6"
  const gauge="M4 19a10 10 0 1 1 16 0M12 6v2M5 10l2 1m12-1-2 1"
  const tank="M2 5h9v16H2zM4 9h5m-5 4h5"
  const lock="M7 11h10v10H7ZM9 11V8a3 3 0 1 1 6 0v3M12 15v2"
  const minus="M15 16h7",plus=minus+"M18.5 12.5v7"
  const beam="M3 21l4-7 3 3-7 4Zm6-6 7-7m-5 1 2-2m2 6 2-2"
  const cycleIcon="M2 8h19l-4-4M22 16H3l4 4"
  const art:Record<string,string>={
    Stability:"M2 6h20M12 3v6M3 17h5l4-5 4 5h5M9 21h6",
    "G-Safe":"M12 2 3 6v5q1 7 9 11 8-4 9-11V6Z M15 9a4 4 0 1 0 0 6v-3h-3",
    ESP:ring+aim+"M9 12l3-3 3 3-3 3z",
    Proximity:"M2 19h20M5 15l7-10 7 10-7-3ZM8 22h8",
    Gravity:"M12 2v13m-4-4 4 4 4-4M3 8a9 9 0 0 0 18 0M6 22h12",
    Wind:"M3 8h9a3 3 0 1 0-3-3m-7 7h17a3 3 0 1 0-3-3M4 16h8a3 3 0 1 1-3 3",
    IFCS:"M12 2l9 5v10l-9 5-9-5V7ZM7 15l5-8 5 8-5-2Z",
    "IFCS cmd":brackets+"M6 14l6-6 6 6-6-2ZM12 13v5",
    Decouple:"M8 5H5v14h3M16 5h3v14h-3M1 12h8l-3-3m3 3-3 3m17-3h-8l3-3m-3 3 3 3M14 4l-4 16",
    Throttle:"M3 20h18M6 17V7l-3 3m3-3 3 3m6 7V2m-3 3 3-3 3 3M12 11h6",
    "Reset G":"M3 6v6h6M3 12a9 9 0 1 1 2 6M15 9a4 4 0 1 0 0 6v-3h-3",
    Limiter:gauge+"M12 16l5-8M7 20h10",
    "Limit −":gauge+"M12 16l-3-6"+minus, "Limit +":gauge+"M12 16l2-6"+plus,
    "Adv. HUD":brackets+"M5 12h4l3 3 3-3h4M9 8h6M12 5v3",
    "Flight ready":"M3 18 12 3l9 15-9-4ZM9 20l2 2 5-5",
    VTOL:"M3 16h18M6 21V4L3 7m3-3 3 3M18 21V4l-3 3m3-3 3 3",
    "Cycle mode":cycleIcon,"NAV → SCM":cycleIcon+"M17 11h3","SCM → NAV":cycleIcon+"M4 13h3",
    Flight:"M12 2 3 21l9-5 9 5ZM12 2v14",
    Guns:"M2 20 9 3l3 1-5 17ZM22 20 15 3l-3 1 5 17ZM10 15h4",
    Quantum:"M12 2 3 12l9 10 9-10ZM8 12l4-5 4 5-4 5Z",
    Scan:ring+"M12 12 17 2M12 12 22 9M6 13a6 6 0 0 0 6 5",
    Jump:"M2 6h8m-9 6h7m-6 6h8M14 3l8 9-8 9-4-9Z",
    "Mode −":"M13 5l-7 7 7 7m6-14-7 7 7 7","Mode +":"M5 5l7 7-7 7m6-14 7 7-7 7",
    Ping:"M14 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0M7 7a7 7 0 0 0 0 10m10-10a7 7 0 0 1 0 10M4 4a11 11 0 0 0 0 16M20 4a11 11 0 0 1 0 16",
    "Scan beam":beam+"M11 3h10v10M5 7h3m9 12v-3",
    "Focus −":brackets+"M8 12h8","Focus +":brackets+"M8 12h8M12 8v8",
    Lights:"M12 5C-1 5-1 19 12 19ZM16 6h6m-6 4h6m-6 4h6m-6 4h6",
    "Door lock":lock+"M5 3H2v18h3M19 3h3v18h-3",
    "Port lock":lock+"M4 9H2v7h2M20 9h2v7h-2M6 2h12",
    Map:"M2 6l7-3 6 3 7-3v15l-7 3-6-3-7 3ZM9 3v15m6-12v15",
    mobiGlas:"M5 6h14v12H5zM8 3h8v3m-8 12v3h8v-3M9 9h6m-6 3h3",
    "Hail target":brackets+"M7 9q1 6 8 8l2-3-3-1-2 1-2-2 1-2-1-3Z",
    "Gimbal lock":lock+"M4 6a10 10 0 0 0 0 12M20 6a10 10 0 0 1 0 12",
    Stagger:"M3 4h10M11 9h10M3 14h10m-2 5h10M2 2v4m20 1v4M2 12v4m20 1v4",
    "Single PIP":aim+ring,"Lag PIP":"M3 12h8m-3-3 3 3-3 3m13-3a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
    "PIP fade":aim+"M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0M4 6l1-1m14 0 1 1M4 18l1 1m14 0 1-1",
    "PIP lines":aim+"M5 5l4 4m6 6 4 4M5 19l4-4m6-6 4-4",
    "UI scale":brackets+"M8 16l8-8M9 8h7v7",
    Transform:"M12 2 3 7v10l9 5 9-5V7ZM3 7l9 5 9-5m-9 5v10M8 5l9 5v10",
    Mining:"M3 7q8-7 18 3l-8-1-4-3ZM12 7l-7 14 3 1 7-13",
    Salvage:"M2 4h8v6H2zM14 4h8v6h-8zM6 10l4 8m8-8-4 8M9 22l3-7 3 7Z",
    Refuel:"M3 21h12m-10 0V3h9v18M5 10h9m0 3h3v4a2 2 0 1 0 4 0V7l-3-3m3 4h-3v3h3",
    "Emergency exit":"M11 3H3v18h8m-3-9h14l-5-5m5 5-5 5",
    Eject:"M12 2 3 13h18ZM4 17h16m-16 4h16",
    "Self-destruct":"M12 2 1 21h22ZM12 8v6m0 3v1",
    "Left mod":tank+"M22 12h-8l4-4m-4 4 4 4","Right mod":tank+"M14 12h8l-4-4m4 4-4 4",
    "Focus mod":tank+"M14 12h8m-4-4v8M21 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
    "Hull mod":tank+"M14 7l4-3 4 3v9l-4 4-4-4Z",
    Gimbal:ring+"M8 12h8m-4-4v8M3 18l-1-5 5 1m10-4 5 1-1-5",
    Recenter:aim+"M4 6a10 10 0 1 1-2 8M4 2v5h5",
    Axis:"M3 21 21 3m-6 0h6v6M9 21H3v-6M5 5l14 14",
    "Space −":"M2 3v18M22 3v18M5 12h5l-3-3m3 3-3 3m12-3h-5l3-3m-3 3 3 3",
    "Space +":"M2 3v18M22 3v18M10 12H5l3-3m-3 3 3 3m6-3h5l-3-3m3 3-3 3",
    "Tractor −":beam+minus,"Tractor +":beam+plus
  }
  export function symbol(label:string){
    return workKeys[label]?.[2]||icons[label]||art[label]
  }

  type Choice={label:string,group:string,hold:number}
  const modes=["normal","station","mining","salvage","refueling"] as const
  type Mode=typeof modes[number]
  const titles={normal:"Normal",station:"Station",mining:"Mining",salvage:"Salvage",refueling:"Refueling"}
  type Rows=Record<Mode,string[]>
  type Editor={rows:Rows,defaults:Rows,actions:Choice[]}
  const sections=["Ship systems","Station","Flight assists","Modes & scanning","Mining tools","Salvage tools","Emergency"]
  let ed:Editor|undefined,mode:Mode="normal",active=false,locked=false
  let selected="",filter="",term="",lang=""
  const row=()=>ed!.rows[mode]
  const opt=(key:string)=>ed!.actions.find(a=>a.label===key)!
  const caption=(k:string)=>tr(workKeys[k]?.[0]??k)
  const hint=(k:string)=>["Left","Right","Fracture","Disintegrate"].includes(k)?tr(workKeys[k][1]):caption(k)
  const search=(s:string)=>s.toLowerCase().normalize("NFD").replace(/\p{M}/gu,"").replace(/[\s.−-]/g,"")
  function message(msg:string){set("shortcutHint",tr(msg))}
  function drawSlotBar(){
    const bar=get("shortcutSlots")
    bar.replaceChildren(...row().map((name,i)=>tile(opt(name),i)))
    get("shortcutModes").querySelectorAll("button").forEach((el,i)=>{
      el.classList.toggle("selected",mode===modes[i])
      el.setAttribute("aria-selected",String(mode===modes[i]))
    })
    button("shortcutReset").disabled=locked||row().every((key,i)=>ed!.defaults[mode][i]===key)
  }
  function tile(a:Choice,i?:number){
    const b=document.createElement("button")
    const k=a.label,n=i??row().indexOf(k)
    b.type="button";b.className="shortcutTile"
    b.dataset.key=k
    if(i!==undefined)b.dataset.slot=String(i)
    b.dataset.category=a.group
    b.innerHTML="<i>"+svg(symbol(k))+"</i>"
    const label=document.createElement("span")
    label.textContent=i===undefined?hint(k):caption(k)
    b.append(label)
    const hold=a.hold?" · "+tr("Hold")+" "+a.hold/1000+"s":""
    b.title=hint(k)+hold
    b.setAttribute("aria-label",(i===undefined?"":(i+1)+" · ")+b.title)
    if(a.hold>=2000)b.classList.add("sensitive")
    if(n>=0){
      const badge=document.createElement("small")
      badge.textContent=String(n+1);b.append(badge);b.classList.add("assigned")
    }
    b.setAttribute("aria-pressed",String(k===selected))
    b.onclick=e=>{
      if(locked||e.detail&&suppress)return
      if(selected===k){select("");return}
      if(selected){
        if(i!==undefined){assign(selected,i);return}
        const pos=row().indexOf(selected)
        if(pos!==-1){assign(k,pos);return}
      }
      select(k)
    }
    return b
  }
  function library(reset=false){
    const list=get("shortcutList")
    const scroll=reset?0:list.scrollTop
    list.replaceChildren()
    const needle=search(term)
    let count=0
    const order=mode==="mining"?"Mining tools":mode==="salvage"?"Salvage tools":mode==="station"?"Station":"Ship systems"
    for(const g of [order,...sections.filter(s=>s!==order)]){
      if(filter&&filter!==g)continue
      const entries=ed!.actions.filter(a=>a.group===g&&(!needle||search(a.label+" "+tr(a.label)+" "+caption(a.label)+" "+hint(a.label)).includes(needle)))
      if(!entries.length)continue
      const name=document.createElement("h3")
      name.textContent=tr(g)
      const group=document.createElement("div")
      group.className="shortcutGroup"
      group.append(...entries.map(a=>tile(a)))
      list.append(name,group)
      count+=entries.length
    }
    if(!count)list.textContent=tr("No matching action")
    list.scrollTop=scroll
    set("shortcutCount",String(count))
  }
  function select(key:string){
    selected=key
    for(const b of document.querySelectorAll<HTMLButtonElement>("#shortcutPage .shortcutTile"))
      b.setAttribute("aria-pressed",String(b.dataset.key===key))
    if(!key)message("Drag an action onto a slot, or tap both to assign.")
    else{
      const meta=opt(key)
      const hold=meta.hold?" · "+tr(meta.hold===1000?"Hold 1s to turn off":"Hold for 2 seconds and release"):""
      set("shortcutHint",hint(key)+hold+" · "+tr(row().includes(key)?"Choose an action or another slot":"Choose a slot"))
    }
  }
  function assign(key:string,index:number){
    if(locked||!ed||!opt(key)||index<0||index>=7)return
    const list=row(),prev=list.indexOf(key)
    if(prev>=0)list[prev]=list[index]
    list[index]=key
    selected=""
    drawSlotBar();library()
    set("shortcutHint",tr("Slot")+" "+(index+1)+" · "+hint(key)+"   /   "+tr(prev>=0?"Swapped":"Assigned"))
  }
  type Move={button:HTMLButtonElement,key:string,id:number,x:number,y:number,ghost?:HTMLElement,over?:HTMLElement}
  let drag:Move|undefined,suppress=false
  function cancel(){
    if(!drag)return
    const d=drag
    drag=undefined
    d.ghost?.remove()
    d.over?.classList.remove("dropHere")
    d.button.classList.remove("dragFrom")
    if(d.button.hasPointerCapture(d.id))d.button.releasePointerCapture(d.id)
  }
  function start(e:PointerEvent){
    const b=(e.target as Element).closest<HTMLButtonElement>(".shortcutTile")
    if(!b||locked||e.button!==0||!e.isPrimary||drag)return
    suppress=false
    b.setPointerCapture(e.pointerId)
    drag={button:b,key:b.dataset.key!,id:e.pointerId,x:e.clientX,y:e.clientY}
  }
  function move(e:PointerEvent){
    if(!drag||drag.id!==e.pointerId)return
    if(!drag.ghost){
      if(Math.hypot(e.clientX-drag.x,e.clientY-drag.y)<6)return
      const ghost=document.createElement("div")
      ghost.className="shortcutGhost"
      ghost.innerHTML=svg(symbol(drag.key))
      ghost.append(caption(drag.key))
      document.body.append(ghost)
      drag.ghost=ghost
      drag.button.classList.add("dragFrom")
      suppress=true
    }
    drag.ghost.style.transform="translate("+(e.clientX-53)+"px,"+(e.clientY-63)+"px)"
    const over=document.elementFromPoint(e.clientX,e.clientY)?.closest<HTMLElement>("[data-slot]")??undefined
    if(over!==drag.over){
      drag.over?.classList.remove("dropHere")
      drag.over=over
      over?.classList.add("dropHere")
    }
  }
  function finish(e:PointerEvent){
    if(!drag||drag.id!==e.pointerId)return
    const d=drag
    const dest=d.ghost?document.elementFromPoint(e.clientX,e.clientY)?.closest<HTMLElement>("[data-slot]"):null
    cancel()
    if(dest&&dest!==d.button)assign(d.key,Number(dest.dataset.slot))
    if(d.ghost)setTimeout(()=>{suppress=false},0)
  }
  function change(m:Mode){
    cancel()
    mode=m;filter="";term="";selected=""
    get("shortcutPage").dataset.mode=mode
    ;(get("shortcutSearch") as HTMLInputElement).value=""
    ;(get("shortcutGroup") as HTMLSelectElement).value=""
    drawSlotBar();library(true);select("")
  }
  async function save(){
    if(locked||!ed)return
    cancel()
    locked=true
    const pane=get("shortcutPage")
    pane.inert=true
    try{
      await invoke("save_shortcuts",{rows:ed.rows})
      close()
    }catch{message("Could not save shortcuts")}
    finally{pane.inert=false;locked=false}
  }
  function close(){
    cancel();ed=undefined;active=false
    get("shortcutPage").hidden=true
    get("shortcutPage").replaceChildren()
    Maintenance.paint()
    button("openShortcuts").focus()
  }
  function paint(){
    if(!ed)return
    lang=Locale.language
    const page=get("shortcutPage")
    page.innerHTML='<div id="shortcutModes" role="tablist"></div>'+
      '<div id="shortcutSlots"></div><div id="shortcutHint" role="status"></div>'+
      '<div class="shortcutFilters"><select id="shortcutGroup"></select><input id="shortcutSearch" type="search" autocomplete="off"><b id="shortcutCount"></b></div>'+
      '<div id="shortcutList"></div><div class="shortcutFooter"><button id="shortcutBack"></button><button id="shortcutReset"></button><button class="selected" id="shortcutSave"></button></div>'
    for(const m of modes){
      const b=document.createElement("button")
      b.type="button";b.textContent=tr(titles[m]);b.setAttribute("role","tab")
      b.onclick=()=>change(m)
      get("shortcutModes").append(b)
    }
    const group=get("shortcutGroup") as HTMLSelectElement
    group.setAttribute("aria-label",tr("Action group"))
    for(const name of ["",...sections])group.add(new Option(tr(name||"All actions"),name))
    const input=get("shortcutSearch") as HTMLInputElement
    input.placeholder=tr("Find an action")
    input.setAttribute("aria-label",input.placeholder)
    group.onchange=()=>{filter=group.value;library(true)}
    input.oninput=()=>{term=input.value;library(true)}
    set("shortcutBack",tr("Cancel"));button("shortcutBack").onclick=close
    set("shortcutReset",tr("Reset mode"));button("shortcutReset").onclick=()=>{
      ed!.rows[mode]=[...ed!.defaults[mode]]
      change(mode);message("Defaults restored for this mode")
    }
    set("shortcutSave",tr("Save changes"));button("shortcutSave").onclick=()=>void save()
    change(mode)
  }
  export function showing(){
    if(!active)return false
    get("preferences").hidden=true;get("catalogues").hidden=true
    set("settingsTitle",tr("Pilot shortcuts"))
    get("shortcutPage").hidden=false
    if(lang!==Locale.language)paint()
    return true
  }
  export function mount(){
    const page=get("shortcutPage")
    page.onpointerdown=start;page.onpointermove=move;page.onpointerup=finish
    page.onpointercancel=cancel;page.onlostpointercapture=cancel
    window.addEventListener("blur",cancel)
    page.onkeydown=e=>{if(e.key==="Escape"){cancel();select("")}}
    const open=button("openShortcuts")
    open.onclick=async()=>{
      open.disabled=true
      try{
        const data=await invoke<Editor>("shortcut_editor")
        if(get("preferences").hidden||open.hidden)return
        ed=data;active=true;mode="normal";lang=""
        get("root").scrollTop=0
        showing()
      }catch{active=false;set("prefError",tr("Shortcuts unavailable"));Maintenance.paint()}
      finally{open.disabled=false}
    }
  }
}
