/// <reference path="i18n.ts" />
/// <reference path="left.ts" />
/// <reference path="vocabulary.ts" />
/// <reference path="uex.ts" />
/// <reference path="voice.ts" />
/// <reference path="objectives.ts" />
/// <reference path="missions.ts" />
/// <reference path="journal.ts" />
/// <reference path="scroll.ts" />
/// <reference path="outfit.ts" />
/// <reference path="dials.ts" />
/// <reference path="shields.ts" />
/// <reference path="status.ts" />
/// <reference path="maintenance.ts" />
/// <reference path="shortcuts.ts" />
/// <reference path="mining.ts" />
/// <reference path="scanner.ts" />
/// <reference path="crafting.ts" />
/// <reference path="blueprints.ts" />
/// <reference path="ships.ts" />
type Channel = "LIVE" | "PTU"
type Gauge = {current:number, max:number}
type Ship = {
  signals?:Record<string,number>,quantum?:{state:number,target?:string,eta?:number,remaining?:number},class_name:string, manufacturer:string, lights_enabled:boolean, health:number,
  power?:{life_support:boolean}, shields?:{level:number,faces?:number[]},master_mode?:{mode:number},
  flight?:{instruments?:{speed:number, hydrogen_fuel:number, quantum_fuel:number, boost?:{reserves:number},
    radar_altitude:number, vertical_speed_indicator:number, g_meter?:Gauge, heading:number}}
}
type Frame = {
  vehicle?:{state?:Ship}, weapons?:{countermeasures:{kind:number,amount:number}[],guns?:ShipGuide.Mount[]},
  actor?:{
    vitals?:{health:Gauge,oxygen:Gauge,thirst:Gauge,hunger:Gauge,body_temperature:Gauge,heart_rate:number,gravity:number,pressure:number},
    state?:{locomotion:number,seat_class?:string,crew_role:number,operator_mode?:number,uec_balance:number,crime?:number,location?:{jurisdiction?:string,hierarchy:{id?:string,display_name:string}[],armistice_zone:boolean}},
    environment?:{external_temperature:number,breathable_atmosphere:boolean,ambient_radiation_rate?:number}
  },
  game?:{state:number,menu_open:boolean}
}
type Snapshot = {
  injuries?:number[]
  outfit_epoch?:number,shortcut_revision?:number,brief_revision?:number
  language?:Locale.Code,qwerty?:boolean
  demo_mode?:boolean,accepted_seq?:number|null
  contract?:Missions.Tracked|null
  controls?:Control[],role?:string,refreshing?:boolean,
  channel?:Channel, hotfix?:boolean, game_build?:string, status:string, frame?:Frame, age?:number, ready:boolean,
  focus:boolean, saved:boolean[], builds:(string|null)[], session:number
}
type Model = {seat_visuals?:{name:string,image:string}[],build:string,name:string,role:string,image?:string,flares?:number,noise?:number,
  ships:number,visuals:number,contracts:number,recipes:number}
interface Window {
  __TAURI__: {core:{invoke<T=void>(name:string, args?:Record<string,unknown>):Promise<T>},
    window:{getCurrentWindow():{label:string}}}
  companionNavigate:(id:number)=>void
  cancelPanelPress:()=>void
  panelTap:(id:number,down:boolean,x:number,y:number)=>void
  panelMove:(id:number,x:number,y:number)=>void
  panelWheel:(delta:number,x:number,y:number)=>void
}
const invoke=window.__TAURI__.core.invoke
const root=document.querySelector<HTMLElement>("#root")!
const get=(id:string)=>document.getElementById(id)!
const button=(id:string)=>get(id) as HTMLButtonElement
const set=(id:string,value:string)=>{
  const el=get(id)
  if(el.textContent!==value)el.textContent=value
}
const channels:Channel[]=["LIVE","PTU"]
const valid=(value:unknown):value is number=>typeof value==="number"&&Number.isFinite(value)
const num=(n?:number,digits=0)=>valid(n)?n.toFixed(digits):"—"
const amount=(n?:number)=>valid(n)?n.toLocaleString(Locale.tag()):"—"
const pct=(g?:Gauge)=>g&&g.max>0?g.current/g.max:undefined
const svg=(d:string,v=24)=>'<svg viewBox="0 0 '+v+' '+v+'" aria-hidden="true"><path d="'+d+'"/></svg>'
const logo='<svg class="logo" viewBox="0 0 110 30"><path d="M0 0 34 6 53 20 53 29 44 20 24 15 42 17 33 11 19 10ZM110 0 76 6 57 20 57 29 66 20 86 15 68 17 77 11 91 10Z"/></svg>'
const gear=svg("M9 2h6l1 3 2 1 3-.5 2 5-2 2v1l2 2-3 5-3-1-2 1-1 2H9l-1-3-2-1-3 1-2-5 2-2v-2l-2-2 3-5 3 1 1-1Z M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0")

const arrow=svg("M5 12h14M13 6l6 6-6 6")
const gauges=(start:number)=>[0,1,2,3].map(i=>{
  const id=start+i
  return '<div class="gauge" id="g'+id+'"><div><span id="l'+id+'"></span><strong id="n'+id+'"></strong><small id="u'+id+'"></small></div><div class="track"></div><div class="emblem" aria-hidden="true"></div></div>'
}).join("")
const metrics=(n:number,prefix:string)=>Array.from({length:n},(_,i)=>
  '<div><label>'+(prefix==="i"?'<i id="icon'+i+'"></i>':'')+'<span id="'+prefix+'l'+i+'"></span></label><strong id="'+prefix+'v'+i+'"></strong><small id="'+prefix+'u'+i+'"></small>'+(prefix==="i"?'<div class="tape" id="tape'+i+'"></div>':'')+'</div>').join("")
const row=(text:string,id:string)=>'<div class="row"><span>'+text+'</span><b id="'+id+'">—</b></div>'
const head=(text:string)=>'<h3>'+text+'</h3>'
const section=(text:string,id:string)=>'<div class="title">'+text+'<small id="'+id+'"></small></div>'
const choices=(ids:string[],names:string[])=>'<div class="choices">'+ids.map((id,i)=>'<button id="'+id+'">'+names[i]+'</button>').join("")+'</div>'
const classes=["CRUS_Starfighter_Inferno","MISC_Prospector","DRAK_Corsair","RSI_Hermes"]
let preview:Channel="LIVE", shipIndex=0, walking=false
let view:Snapshot|undefined, model:Model|undefined, modelKey="", message="", modelError="",busy=false
let expires=0
function notice(s:string){message=s;expires=performance.now()+3600}
let lowBoost=false
const previewStock:(number|undefined)[]=[]
function demo():Frame{
  const gauge=(current:number,max=100)=>({current,max})
  const charge=simulated.get("Shields")===false?0:.96
  return {
    actor:{state:{locomotion:walking?1:3,crew_role:walking?0:1,uec_balance:1284500,
      crime:walking?2:0,location:{jurisdiction:"UEE",hierarchy:[{display_name:"Stanton"}],armistice_zone:walking}},
      vitals:{health:gauge(98),oxygen:gauge(100),hunger:gauge(74),thirst:gauge(82),heart_rate:76,
        body_temperature:gauge(36.5),gravity:1,pressure:1},
      environment:{external_temperature:21,breathable_atmosphere:true,ambient_radiation_rate:0}},
    vehicle:walking?undefined:{state:{class_name:classes[shipIndex],manufacturer:["Crusader","MISC","Drake","RSI"][shipIndex],
      signals:shipIndex===2?{radar:3,cooling:4,missile:5}:undefined,
      quantum:shipIndex===1?{state:4,target:"Hurston",eta:102-Math.floor(performance.now()/1000)%103}:undefined,
      health:1,lights_enabled:false,shields:{level:charge,faces:Array([2,1,4,4][shipIndex]).fill(charge)},power:{life_support:true},master_mode:{mode:shipIndex===1?1:2},
      flight:{instruments:{speed:124,hydrogen_fuel:.82,quantum_fuel:.64,radar_altitude:850,
        vertical_speed_indicator:8,heading:48,g_meter:gauge(1.3,4.2),boost:{reserves:lowBoost ? .14 : .78}}}}},
    weapons:{countermeasures:[{kind:1,amount:previewStock[0]??model?.flares!},{kind:2,amount:previewStock[1]??model?.noise!}]}
  }
}
function demoActive(s:Snapshot){return s.demo_mode===true&&!s.channel&&!s.frame&&s.status==="Game closed"}
type Control={group:string,label:string,state:string,lit:boolean,confirm_ms:number,action:string|null}
type Press={el:HTMLButtonElement, at:number,session?:number,focus?:boolean,command?:Control,
  confirmation?:Promise<number|null>, preview:boolean, pointer:number}
const previews:Control[][]=[[],[]]
const simulated=new Map<string,boolean>()
const bindings=new WeakMap<HTMLButtonElement,Control>()
let press:Press|undefined
let layoutKey=""
let warningUntil=0
let pending:{session:number,label:string,state:string,until:number}|undefined
function notifyControl(text:string,warning=false){
  notice(text)
  warningUntil=warning?expires:0
  set("feedback",text)
}
const icons:Record<string,string>={
  Gear:"M3 3h18M5 6h14M10 6v6m4-6v6M12 12a5 5 0 1 1-5 5 5 5 0 0 1 5-5M14 17a2 2 0 1 1-2-2 2 2 0 0 1 2 2",
  Doors:"M2 3h20v18H2zM12 3v18M8 9l-3 3 3 3m8-6 3 3-3 3",
  Shields:"M12 2l9 4v5c0 5-5 9-9 11-4-2-9-6-9-11V6Z M12 6l5 2v3c0 3-2 5-5 7-3-2-5-4-5-7V8Z",
  Weapons:"M3 21l6-6m0 0-3-3L17 2l5 5-10 11Z M4 10l10 10M13 11l5-5",
  "Light amp":"M1 12q11-15 22 0-11 15-22 0ZM16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0M12 1v3M4 3l2 2m14-2-2 2",
  Power:"M12 1v10M7 4a9 9 0 1 0 10 0",
  Engines:"M7 3h10l2 5v8l3 2H2l3-2V8zM5 8h14M6 20v2m6-2v3m6-3v2",
  ATC:"M10 10a2 2 0 1 0 4 0 2 2 0 1 0-4 0M12 12l-4 10m4-10 4 10m-9-8a7 7 0 0 1 0-8m10 0a7 7 0 0 1 0 8M4 3a11 11 0 0 0 0 14M20 3a11 11 0 0 1 0 14",
  "Cargo ATC":"M2 6l10-5 10 5v12l-10 5-10-5zM2 6l10 5 10-5M12 11v12M7 4l10 5v5",
  Docking:"M2 3h4v18H2m20-18h-4v18h4M1 12h9l-3-3m3 3-3 3m16-3h-9l3-3m-3 3 3 3"
}
// These are action labels only. The SDK does not identify a selected head or module.
const cartridge="M8 3h8v4l2 3v10l-2 2H8l-2-2V10l2-3zM8 7h8M6 18h12"
const workKeys:Record<string,[string,string,string]>={
  "Laser type":["Laser type","Switch","M3 5l3-3 7 7-4 4zM11 11l9 9m-6 0h-3m9-6v-3m-5 5-2-1m3 0-1-2M6 8l3-3"],
  Module:["Module","Activate","M7 6h10v12H7zM10 9h4v6h-4zM9 3v3m6-3v3M9 18v3m6-3v3M4 9h3m-3 6h3m10-6h3m-3 6h3"],
  "Consum. 1":["Consum. 1","Use",cartridge+"M12 11v4"],
  "Consum. 2":["Consum. 2","Use",cartridge+"M10 11v4m4-4v4"],
  "Consum. 3":["Consum. 3","Use",cartridge+"M9 11v4m3-4v4m3-4v4"],
  Jettison:["Jettison","Hold","M3 6h18M6 9v7m12-7v7M12 9v13m-4-4 4 4 4-4M7 3h10"],
  Left:["HD L","Left head","M11 3H4v18h7M9 12h12m-7-5-5 5 5 5"],
  Right:["HD R","Right head","M13 3h7v18h-7M3 12h12m-5-5 5 5-5 5"],
  Fracture:["FRA","Fracture","M10 2 3 6v11l6 4m5 1 7-5V7l-6-4m-1-2-5 11h6L9 23"],
  Disintegrate:["DIS","Disintegrate","M12 3 3 7v10l9 5V12L3 7m9 5 5-3m-1-5h1m4 2h1m-2 6h1m-5 3h1m3 4h1m-5 2h1"],
  "All heads":["All heads","HD L + R","M7 3H3v18h4m10-18h4v18h-4M6 12h12m-8-4-4 4 4 4m4-8 4 4-4 4"]
}
function buildControls(items:Control[]){
  const key=items.map(c=>c.group+"."+c.label).join("|")
  if(key===layoutKey)return
  layoutKey=key
  if(press?.command)endPress()
  expires=0;warningUntil=0
  const grid=get("command"),quick=get("quick")
  grid.replaceChildren()
  quick.replaceChildren()
  let group="",target:HTMLElement=grid
  for(const c of items){
    if(c.group!==group){
      group=c.group
      if(group==="Quick"){target=quick}
      else{
        const section=document.createElement("section")
        section.className=group==="Emergency"?"emergency":group==="Personal"||group==="Seat controls"?"personal":""
        if(group==="Gestures")section.classList.add("gestures")
        if(group==="Flight assists")section.classList.add("assists")
        if(group==="Modes & scanning")section.classList.add("scanning")
        if(group==="Ship systems"||group==="Systems & weapons")section.classList.add("systems")
        if(group==="Salvage tools")section.classList.add("systems","salvageTools")
        if(group==="Tracking & comms")section.classList.add("tracking")
        const title=document.createElement("h3")
        title.textContent=tr(group)
        if(group==="Emergency"){
          const note=document.createElement("small")
          note.textContent=tr("Hold 2s · release")
          title.append(note)
        }
        target=document.createElement("div")
        section.append(title,target)
        grid.append(section)
      }
    }
    const el=document.createElement("button")
    el.type="button";el.className="control"
    el.id="ctl-"+c.label.toLowerCase().replace(/ −/,"-down").replace(/ \+/,"-up").replace(/[^a-z0-9]+/g,"-")
    const work=target===quick?workKeys[c.label]:undefined
    if(work)el.classList.add("workKey")
    if(target===quick){
      el.innerHTML=svg(Shortcuts.symbol(c.label))
      if(["Self-destruct","Emergency exit","Eject","Jettison"].includes(c.label))el.classList.add("sensitive")
      el.classList.toggle("longKey",tr(work?.[0]??c.label).length>10)
      el.classList.toggle("extraLong",tr(work?.[0]??c.label).length>12)
    }
    const caption=document.createElement("span")
    caption.textContent=tr(work?.[0]??c.label);el.append(caption)
    if(target===quick)el.append(document.createElement("small"))
    target.append(el)
  }
  quick.classList.toggle("six",quick.childElementCount===6)
  quick.classList.toggle("five",quick.childElementCount===5)
  grid.classList.toggle("empty",!grid.childElementCount)
  for(const section of grid.querySelectorAll("section")){
    const count=section.querySelectorAll("button").length
    section.classList.toggle("wide",count>18||section.classList.contains("tracking"))
  }
  // Reflow the side panel if displaced quick keys add another row.
  const groups=Array.from(grid.querySelectorAll("section"))
  if(quick.childElementCount===7&&groups.length){
    const rows=groups.reduce((n,g)=>n+Math.ceil(g.querySelectorAll("button").length/
      (g.classList.contains("emergency")?3:g.classList.contains("wide")?7:6)),0)
    grid.classList.toggle("compact",rows>9||groups.length>4)
    grid.style.setProperty("--key-height",Math.min(49,Math.floor((562-18*groups.length)/Math.max(1,rows))-4)+"rem")
  }else grid.classList.remove("compact")
}
function turretBar(v:Snapshot){
  return (v.role==="Crew"||v.role==="Gunner")&&v.controls?.some(c=>c.group==="Quick"&&c.label==="Gimbal lock")
}
function displayRole(v:Snapshot){
  if(turretBar(v))return tr("Gunner")
  // The ATLS reports the same driver seat with either no role or Crew.
  // This is a display label only, never a reason to grant pilot controls.
  const a=v.frame?.actor?.state
  if(a?.locomotion===3&&/_Seat_Driver$/i.test(a.seat_class??"")&&
     model?.seat_visuals?.length)return tr("Driver")
  return tr(v.role||"Standby")
}
function renderControls(v:Snapshot,off:boolean){
  const items=off?previews[Number(walking)]:v.frame?(v.controls??[]):[]
  buildControls(items)
  const op=!off&&items.some(c=>c.group==="Quick")?v.frame?.actor?.state?.operator_mode:undefined
  const industry=op===7?"mining":op===11?"salvage":op===9&&v.role==="Pilot"?"refueling":!off&&turretBar(v)?"turret":""
  if(!industry)delete root.dataset.industry
  else if(root.dataset.industry!==industry)root.dataset.industry=industry
  set("controlsTitle",tr(industry==="mining"?"Mining mode":industry==="salvage"?"Salvage mode":industry==="refueling"?"Refueling mode":industry==="turret"?"Turret mode":"Controls"))
  if(pending){
    const c=items.find(c=>c.label===pending?.label)
    if(off||v.session!==pending.session||!v.frame){
      pending=undefined
      expires=0;warningUntil=0
    }else if(!c||(c.state!=="ON"&&c.state!=="OFF")){
      notifyControl(tr(pending.label)+tr(" · Status unavailable"),true)
      pending=undefined
    }else if(c.state!==pending.state){
      notifyControl(tr(c.label)+" · "+tr(c.state)+tr(" confirmed"))
      pending=undefined
    }else if(performance.now()>=pending.until){
      notifyControl(tr(c.label)+tr(" · No change reported (")+tr(c.state)+")",true)
      pending=undefined
    }
  }
  const buttons=document.querySelectorAll<HTMLButtonElement>(".control")
  get("quick").hidden=!items.some(c=>c.group==="Quick")
  root.classList.toggle("quick",!get("quick").hidden)
  items.forEach((source,i)=>{
    const el=buttons[i]
    const c={...source}
    if(off&&simulated.has(c.label)){
      c.lit=simulated.get(c.label)!
      c.state=c.label==="Gear"?(c.lit?"DEPLOYED":"RETRACTED"):c.label==="Doors"?(c.lit?"OPEN":"CLOSED"):c.lit?"ON":"OFF"
      if(c.label==="Power"||c.label==="Engines")c.confirm_ms=c.lit?source.confirm_ms:0
    }
    bindings.set(el,c)
    el.disabled=!c.action||busy||(!off&&!v.ready)
    el.classList.toggle("selected",c.lit)
    el.classList.toggle("guard",c.confirm_ms>0)
    el.style.setProperty("--hold-duration",c.confirm_ms+"ms")
    el.classList.toggle("lit",c.lit)
    el.setAttribute("aria-label",tr(c.label)+" "+tr(c.state)+(c.confirm_ms?tr(" · hold ")+c.confirm_ms/1000+"s":""))
    const subtitle=el.querySelector("small")
    if(subtitle){
      const work=workKeys[c.label]
      const text=!c.action?"—":work?tr(work[1]):c.state?tr(c.state):c.confirm_ms?tr("Hold"):c.lit?tr("ON"):""
      subtitle.textContent=text+(c.action&&c.confirm_ms?(work||!c.state?" ":" · ")+c.confirm_ms/1000+"s":"")
      el.classList.toggle("singleLine",!subtitle.textContent)
      if(work)el.setAttribute("aria-label",tr(work[0])+" · "+subtitle.textContent)
    }
  })
  const holding=press?.command?.confirm_ms&&press.el.isConnected
  const hint=off?tr("Simulation · No action sent"):!v.frame?tr("Awaiting telemetry"):
    v.frame.game?.menu_open?tr("Close the in-game menu"):v.refreshing?tr("Checking available controls…"):!items.length?tr("No controls available for this seat"):
    !v.ready?tr("Please wait"):(v.focus?tr("Controls ready · "):tr("Background")+" · ")+items.filter(c=>c.action).length+tr(" available")
  set("feedback",holding?tr("Hold ")+tr(press!.command!.label)+tr(" for ")+press!.command!.confirm_ms/1000+tr("s, then release"):performance.now()<expires?message:hint)
  get("feedback").classList.toggle("warning",!!holding||performance.now()<warningUntil)
  set("device",off?"SIM":displayRole(v))
}
function intent(c:Control,v:Snapshot){
  return {label:c.label,session:v.session,focus:v.focus,action:c.action,state:c.state}
}
function endPress(){
  press?.el.classList.remove("pressing","holding")
  press=undefined
}
async function fire(first:Press){
  const c=first.command!
  const label=c.label
  const elapsed=performance.now()-first.at
  if(!view||busy||!c.action)return
  if(elapsed<c.confirm_ms){
    notifyControl(tr(label)+tr(" · Hold ")+c.confirm_ms/1000+tr("s to confirm"),true);render();return
  }
  if(elapsed>(c.confirm_ms?6500:1600)){notifyControl(tr("Press cancelled"),true);render();return}
  if(first.preview){
    if(!demoActive(view))return
    if(c.state&&c.group!=="Emergency")simulated.set(label,!c.lit)
    notifyControl(tr(label)+tr(" · Preview only"));render();return
  }
  if(!view.ready||first.session!==view.session||first.focus!==view.focus||demoActive(view))return
  const key=intent(c,view)
  pending=undefined
  busy=true;notifyControl(tr(label)+tr(" · Sending…"));render()
  try{
    const token=c.confirm_ms?await first.confirmation:null
    if(c.confirm_ms&&token==null){notifyControl(tr("Hold cancelled"),true);return}
    await invoke("perform",{key,token})
    if(c.state==="ON"||c.state==="OFF"){
      pending={session:key.session,label,state:c.state,until:performance.now()+1700}
      notifyControl(tr(label)+tr(" · Waiting for telemetry"))
    }else notifyControl(tr(label)+tr(" · Request accepted"))
  }catch(e){notifyControl(tr(String(e)),true)}
  finally{busy=false;render()}
}
function setupTouch(){
  window.cancelPanelPress=()=>{endPress();PanelScroll.cancel();Crafting.cancel()}
  window.panelMove=(id,x,y)=>{
    if(Crafting.move(id,x*innerWidth))return
    if(PanelScroll.move(id,x*innerWidth,y*innerHeight))endPress()
  }
  window.panelWheel=(delta,x,y)=>PanelScroll.wheel(document.elementFromPoint(x*innerWidth,y*innerHeight),delta)
  window.panelTap=(id,down,x,y)=>{
    const target=document.elementFromPoint(x*innerWidth,y*innerHeight)
    const el=target?.closest("button")
    if(Voice.touch(id,down,el??null))return
    if(down){
      // Consume the dismissing touch before a command or a hold can start.
      if(LeftPanel.dismissOutside(target))return
      if(press&&performance.now()-press.at<7100){window.cancelPanelPress();return}
      endPress()
      if(Crafting.begin(target,id,x*innerWidth))return
      if(PanelScroll.begin(target,id,x*innerWidth,y*innerHeight))return
      if(!el||el.disabled)return
      const command=bindings.get(el)
      const preview=!!view&&demoActive(view)
      press={el,command,at:performance.now(),pointer:id,session:view?.session,focus:view?.focus,preview}
      el.classList.add("pressing")
      if(command?.confirm_ms){
        el.classList.add("holding")
        if(view?.ready&&!preview){
          press.confirmation=invoke<number>("begin_hold",{key:intent(command,view)}).catch(()=>null)
        }
        if(view)renderControls(view,preview)
      }
      return
    }
    if(Crafting.move(id,x*innerWidth,true))return
    if(PanelScroll.finish(id,x*innerWidth,y*innerHeight)){endPress();return}
    const first=press;endPress()
    if(!first||id!==first.pointer||el!==first.el||el.disabled||first.session!==view?.session)return
    if(first.command){
      const current=bindings.get(el)
      if(!current||current.action!==first.command.action||current.state!==first.command.state||current.confirm_ms!==first.command.confirm_ms)return
      void fire(first)
    }else if(performance.now()-first.at<1800)el.click()
  }
}

function panel(){
  root.innerHTML='<header>'+logo+'SC XENEON COMPANION<div id="location"></div><div id="status"></div><button id="settings" aria-label="Toggle connection panel" aria-controls="connectionPanel">'+gear+'</button><button id="exit" aria-label="Hide to tray">'+svg("M5 5l14 14M5 19 19 5")+'</button></header>'+
  '<div class="layout"><aside class="left"><nav class="title mineTabs"><div id="tabStrip"><button id="tabJournal">Journal</button><button id="tabMissions">Contracts</button><button id="tabPlans">Blueprints</button><button id="tabMine">Mining</button><button id="tabUEX">UEX</button><button id="tabShips">Ships</button></div><button id="growPanel" aria-label="Expand panel"></button></nav><div id="market" hidden></div><div id="ships" hidden></div>'+
    '<div id="mine"></div><div id="plans" hidden></div><div id="missions" hidden></div><div id="journal" hidden></div><div id="connectionPanel" hidden>'+head("Game telemetry")+
    row("Star Citizen","detected")+row("Passphrase","saved")+row("Telemetry stream","stream")+
    '<button id="configure">Advanced settings'+arrow+'</button>'+
    head("Local catalogues")+choices(["live","ptu"],["LIVE","PTU"])+
    '<div class="stats">'+metrics(3,"s")+'</div><div id="source"></div>'+
    '<div id="preview">'+head("Offline preview")+choices(["flight","walk"],["Ship","On foot"])+
    '<div class="cycle"><button id="prev" aria-label="Previous ship">‹</button><b id="cycleName"></b><button id="next" aria-label="Next ship">›</button></div></div>'+
    '<div id="online">'+head("Session")+row("Game focus","focus")+row("Last frame","age")+row("Game build","gameBuild")+'<button id="retry">Reconnect'+arrow+'</button></div></div></aside>'+
  '<article><div class="identity"><span id="maker"></span><h1 id="name"></h1><b id="mode"></b><button id="seatVisual" hidden></button><span id="context"></span></div>'+
    '<div class="stage"><div class="gauges">'+gauges(0)+'</div><div class="scan">'+
      Dials.hullFilter+'<div class="reticle"></div><img id="image" alt=""><canvas id="shieldField" hidden width="1032" height="620" aria-hidden="true"></canvas><span id="missing"></span><small id="outfitStamp" hidden></small></div>'+
      '<div class="gauges">'+gauges(4)+'</div></div>'+
    '<div id="quick" hidden></div><div class="instruments">'+metrics(6,"i")+'<button id="voiceTalk" aria-label="Voice assistant" hidden></button></div><div class="pilot">'+metrics(7,"p")+'</div></article>'+
  '<aside class="right"><div class="title"><span id="controlsTitle"></span><small id="device"></small></div>'+
    '<div id="command"></div><div id="feedback"></div></aside></div>'
  FlightStatus.mount()
  const boostTest=LeftPanel.btn("","simStock",()=>{
    if(!view||!demoActive(view)||walking)return
    lowBoost=!lowBoost
    notifyControl(tr("Boost · Preview only"))
    render()
  },tr("Preview boost warning"))
  boostTest.id="tryBoost";boostTest.hidden=true;get("g2").append(boostTest)
  for(const [i,name] of ["Decoys","Noise"].entries()){
    const test=LeftPanel.btn("","simStock",()=>{
      if(!view||!demoActive(view)||walking)return
      const total=i?model?.noise:model?.flares
      if(!valid(total)||!total)return
      const current=previewStock[i]??total
      previewStock[i]=current>0?current-1:total
      notifyControl(tr(name)+tr(" · Preview only"))
      render()
    },tr("Preview ")+tr(name))
    test.id="try"+i;test.hidden=true
    get("g"+(6+i)).append(test)
  }
  get("seatVisual").onclick=()=>{
    const count=model?.seat_visuals?.length??0
    if(count>1){seatVisualIndex=(seatVisualIndex+1)%count;render()}
  }
  get("configure").onclick=()=>void invoke("settings",{channel:view?.channel??preview}).catch(e=>notice(tr(String(e))))
  get("exit").onclick=()=>void invoke("close_panel")
  get("retry").onclick=()=>void invoke("reconnect")
  get("walk").onclick=()=>{walking=true;render()}
  get("flight").onclick=()=>{walking=false;render()}
  const cycle=(step:number)=>{shipIndex=(shipIndex+classes.length+step)%classes.length;simulated.clear();render()}
  get("prev").onclick=()=>cycle(-1)
  get("next").onclick=()=>cycle(1)
  channels.forEach((c,i)=>get(["live","ptu"][i]).onclick=()=>{preview=c;render()})
  Locale.bind(root)
  LeftPanel.mount()
  window.companionNavigate=async id=>{
    let result:Record<string,unknown>={shown:false}
    try{
      const opt=await invoke<Market.Navigation & {name:string,expand:boolean}>("navigation_request",{id})
      if(!opt)return
      const {name,query}=opt
      if(opt.op&&opt.op!=="show"){
        if(opt.op!=="inputs")window.cancelPanelPress()
        result=LeftPanel.interact(opt.op,name);return
      }
      window.cancelPanelPress()
      let info={}
      switch(name){
        case "journal": Journal.navigate(query);break
        case "settings": LeftPanel.show("connectionPanel");break
        case "contracts":case "brief":case "accepted":case "objectives":case "reputation":case "rewards":
          Missions.navigate(name,query);break
        case "mining":info=await Mining.navigate(query,opt.system);break
        case "blueprints":Blueprints.navigate(query);break
        case "ships":info=await ShipGuide.navigate(query);break
        case "new_blueprints":info=await Blueprints.filtered("New",query);break
        case "uex":case "routes":case "prices":case "equipment":Market.navigate(name,opt);break
        default:return
      }
      if(opt.expand&&name!=="settings")LeftPanel.expand(true)
      if(!get("market").hidden)Market.draw()
      result={shown:true,view:name,...info}
    }finally{await invoke("navigation_result",{id,result})}
  }
  setupTouch()
  Voice.mount()
  reloadPreviews()
  Maintenance.watch()
  poll()
}
let shortcutRevision=0
function reloadPreviews(){
  const rev=shortcutRevision
  for(const foot of [false,true]){
    invoke<Control[]>("preview_controls",{walking:foot}).then(list=>{if(rev===shortcutRevision){previews[Number(foot)]=list;render()}}).catch(()=>notice(tr("Preview unavailable")))
  }
}
function metric(prefix:string,i:number,label:string,v:string,u=""){
  if(prefix==="i")get("iv"+i).parentElement!.classList.toggle("tight",v.length>(label==="Wallet"?11:6))
  set(prefix+"l"+i,tr(label));set(prefix+"v"+i,v);set(prefix+"u"+i,v==="—"?"":u)
}
function gauge(i:number,label:string,value?:number,max?:number,flag?:string){
  const count=max!==undefined
  const fraction=count?(valid(max)&&max>0&&valid(value)?value/max:undefined):value
  set("l"+i,tr(label))
  const reading=!valid(value)?"—":label==="Boost"?Dials.boostPercent(value):num(count?value:value*100)
  set("n"+i,flag??reading)
  set("u"+i,!valid(value)?"":count?(valid(max)?" / "+max:""):"%")
  Dials.level(i,fraction,max,value)
}
function statusGauge(i:3|6|7,label:string,active:boolean|undefined,yes:string,no:string){
  gauge(i,label,undefined,undefined,typeof active==="boolean"?tr(active?yes:no):"—")
  get("g"+i).classList.toggle("negative",active===false)
}
// A class prefix alone cannot distinguish Mirai from MISC, or a replica
// from its original manufacturer. Prefer the brand in the matched catalogue.
const shipBrands:Record<string,string>={
  AEGS:"Aegis",ANVL:"Anvil",ARGO:"Argo",BANU:"Banu",CNOU:"C.O.",CRUS:"Crusader",
  DRAK:"Drake",ESPR:"Esperia",GAMA:"Gatac",GLSN:"Grey's",GRIN:"Greycat",KRIG:"Kruger",
  MISC:"MISC",MRAI:"Mirai",ORIG:"Origin",RSI:"RSI",TMBL:"Tumbril",VNCL:"Vanduul",XIAN:"Aopoa",XNAA:"Aopoa"
}
const catalogueBrands=new Map(Object.values(shipBrands).map(brand=>[brand.toLowerCase(),brand]))
function shipIdentity(className:string,manufacturer:string,title:string){
  const first=title.split(/\s+/,1)[0].toLowerCase()
  const brand=catalogueBrands.get(first)
  const code=className.split("_",1)[0].toUpperCase()
  const short=brand||shipBrands[code]||(/^Musashi\b/i.test(manufacturer)?"MISC":
    /^Roberts Space Industries\b/i.test(manufacturer)?"RSI":catalogueBrands.get(manufacturer.split(/\s+/,1)[0].toLowerCase())||manufacturer)
  const name=brand?title.slice(first.length).trim():title
  return {maker:short,name:name.replace(/^Ares Star Fighter (Inferno|Ion)\b/i,"Ares $1")||title}
}
let shownImage:string|undefined
let seatVisualIndex=0
function chooseModel(channel:Channel,name:string,expected:string|null,build:string|null,seatClass:string,session:number){
  const key=[channel,name,expected,build,seatClass,seatClass?session:""].join("|")
  if(modelKey===key)return
  seatVisualIndex=0
  modelKey=key;previewStock.length=0;lowBoost=false;model=undefined;modelError="";expires=0
  const img=get("image") as HTMLImageElement
  img.hidden=true;shownImage=undefined;img.removeAttribute("src")
  invoke<Model>("model",{channel,className:name,expected,seatClass:seatClass||null}).then(m=>{
    if(modelKey===key){model=m;render()}
  }).catch(e=>{if(modelKey===key){modelError=String(e);render()}})
}
function render(){
  const v=view
  if(!v)return
  const off=demoActive(v)
  if(!off&&root.classList.contains("sim")){simulated.clear();walking=false;lowBoost=false;previewStock.length=0;expires=0}
  const c=v.channel??preview,idx=channels.indexOf(c)
  const f=off?demo():v.frame
  const p=f?.actor, a=p?.state, t=p?.vitals, e=p?.environment
  const onFoot=a?.locomotion===1||a?.locomotion===2
  const ship=onFoot?undefined:f?.vehicle?.state
  const inst=ship?.flight?.instruments

  const current=ship?.class_name??""
  const build=v.builds[idx]
  const matched=off||!!(v.game_build&&build===v.game_build)
  // A seat is only a visual hint. Never use it to enable controls, supply
  // vehicle telemetry or replace the last known ship in the market.
  const seatClass=!current&&a?.locomotion===3?a.seat_class??"":""
  chooseModel(c,current,v.channel?(v.game_build??"unknown"):null,build,seatClass,v.session)
  const choices=matched&&seatClass?model?.seat_visuals:undefined
  const seatVisual=choices?.[seatVisualIndex]
  const personalDials=onFoot||(!ship&&!!seatVisual)
  root.classList.toggle("personalDials",personalDials)
  root.classList.toggle("fromSeat",!!seatVisual)
  const status=off?"Simulation":tr(v.status)
  root.classList.toggle("sim",off)
  root.classList.toggle("foot",onFoot)
  root.classList.toggle("connected",!!v.frame)
  const place=get("location")
  const path=a?.location?.hierarchy?.map(x=>x.display_name).filter(Boolean)??[]
  const fullName=path.join("  /  ")
  if(place.title!==fullName){
    place.title=fullName
    const here=document.createElement("span"),parents=document.createElement("span")
    here.textContent=path.pop()??""
    parents.textContent=path.length?path.join("  /  ")+"  /  ":""
    place.replaceChildren(parents,here)
  }
  const gameMode=v.channel==="LIVE"&&v.hotfix?"HOTFIX":c
  set("status",(v.channel||off?gameMode+"  /  ":"")+status)
  Mining.update(v,c,build)
  Notifications.tick(v,c)
  Market.trackPlace(v)
  Market.track(!off&&!!v.frame&&v.channel==="LIVE"&&v.role==="Pilot"?current:"",v.builds[0])
  Blueprints.update(v,c,build)
  ShipGuide.update(v,c,build,matched&&!off&&!onFoot)
  ObjectiveText.update(v,c,build)
  Journal.update(v,c,build)
  Missions.update(v,c,build,off)
  set("detected",v.channel?tr("Running · ")+gameMode:v.status==="Game closed"?tr("Closed"):tr("Waiting"))
  set("saved",c+" · "+(v.saved[idx]?tr("Saved"):tr("Not configured")))
  set("stream",off?tr("Offline"):tr(v.status))
  channels.forEach((ch,i)=>{
    const el=button(ch.toLowerCase())
    el.disabled=!!v.channel||v.status!=="Game closed"
    el.classList.toggle("selected",c===ch)
    set(el.id,ch+"   /   "+(v.builds[i]??"—"))
  })
  metric("s",0,"Visuals",amount(model?.visuals))
  metric("s",1,"Contracts",amount(model?.contracts))
  metric("s",2,"Recipes",amount(model?.recipes))
  const problem=!build?Maintenance.catalogueMessage(c,true):
    v.channel&&v.game_build&&v.game_build!==build||modelError==="Build mismatch"?Maintenance.catalogueMessage(c,false):""
  set("source",problem|| (modelError?tr(modelError):model?c+"  /  "+amount(model.ships)+tr(" vehicle records"):tr("Reading catalogue…")))
  get("source").classList.toggle("alert",!!problem||!!modelError)
  const identity=ship?shipIdentity(current,ship.manufacturer||"",model?.name||current):undefined
  set("maker",identity?.maker||(onFoot?tr("Pilot"):""))
  const title=seatVisual?.name||identity?.name||(onFoot?tr("Vitals"):v.role==="Crew"||v.role==="Gunner"?tr("Seat controls"):tr("Awaiting telemetry"))
  set("name",title)
  get("name").classList.toggle("vehicleTitle",!!identity)
  get("name").classList.toggle("longModel",!!identity&&title.length>28)
  const cycleVisual=!!choices&&choices.length>1
  const selector=button("seatVisual")
  selector.hidden=!cycleVisual
  if(cycleVisual){
    set("seatVisual",tr("Model")+" "+(seatVisualIndex+1)+"/"+choices.length+" ›")
    selector.title=tr("Shared seat · Change displayed model")
  }
  set("mode",seatVisual?tr("From seat"):ship?["","NAV","SCM","STL"][ship.master_mode?.mode??0]||"":onFoot&&a?.location?.armistice_zone?tr("Armistice"):"")
  set("context",off?(walking?tr("On foot"):tr("Pilot")):displayRole(v))
  const outfit=OutfitPanel.update(onFoot,c,matched&&(off||v.channel)?build:null,v.outfit_epoch??0,off,!!ship||!!seatClass)
  const visual=outfit||seatVisual?.image||(!seatClass?model?.image:undefined)
  const image=get("image") as HTMLImageElement
  if(visual&&shownImage!==visual){shownImage=visual;image.src=visual}
  image.hidden=!(matched&&visual&&(ship||seatVisual||onFoot))
  Dials.hull(!image.hidden&&ship&&!onFoot?ship.health:undefined)
  set("missing",!matched&&v.channel?problem||tr("Catalogue unavailable"):(!ship&&!seatClass&&!onFoot)?tr("No active vehicle"):visual?"":tr(modelError)||(!model?"":tr("No visual available")))
  const shipKey=ship&&current?[c,off?"preview":v.session,current,build].join("/"):""
  FlightStatus.update(f,ship,onFoot,off?[0,0,0,2,1,0]:v.injuries)
  ShieldField.update(image.hidden||ship?.quantum?.state===4?"":shipKey,ship?.shields,off)
  const stock=(kind:number)=>ship?f?.weapons?.countermeasures?.find(x=>x.kind===kind)?.amount:undefined
  for(let i=0;i<2;i++)get("try"+i).hidden=!off||!ship||!valid(stock(i+1))
  Dials.countermeasures(shipKey,stock(1),stock(2))
  get("tryBoost").hidden=!off||!ship
  Dials.boost(shipKey,inst?.boost?.reserves)
  Dials.configure(personalDials)
  const pulse=Dials.pulseReading(t?.heart_rate)
  const oxygen=Dials.reserveReading(1,pct(t?.oxygen))
  const water=Dials.reserveReading(2,pct(t?.thirst))
  const food=Dials.reserveReading(3,pct(t?.hunger))
  const body=Dials.bodyReading(t?.body_temperature?.current)
  if(personalDials){
    gauge(0,"Health",pct(t?.health));gauge(1,"Oxygen",pct(t?.oxygen),undefined,oxygen)
    gauge(2,"Hydration",pct(t?.thirst),undefined,water);gauge(3,"Nutrition",pct(t?.hunger),undefined,food)
    gauge(4,"Heart rate",undefined,undefined,pulse==="—"?pulse:pulse+" bpm")
    gauge(5,"Body temp",undefined,undefined,body==="—"?body:body+" °C")
    statusGauge(6,"Atmosphere",e?.breathable_atmosphere,"Breathable","Unbreathable")
    statusGauge(7,"Location",a?.location?.armistice_zone,"Armistice zone","Outside armistice zone")
    Dials.vitals(t?.heart_rate,t?.body_temperature?.current)
    Dials.conditions(t?.gravity,t?.pressure)
    metric("i",0,"Ambient",Dials.ambient(e?.external_temperature),"°C")
    metric("i",1,"Gravity",num(t?.gravity,2),"G")
    metric("i",2,"Pressure",num(t?.pressure,2),"atm")
    metric("i",3,"Radiation",Dials.radiation(e?.ambient_radiation_rate))
    metric("i",4,"Wallet",amount(a?.uec_balance),"aUEC")
    metric("i",5,"","")
  }else{
    gauge(0,"Hull",ship?.health);gauge(1,"Shields",ship?.shields?.level);gauge(2,"Boost",inst?.boost?.reserves)
    statusGauge(3,"Life support",ship?.power?.life_support,"ON","OFF")
    gauge(4,"Hydrogen",inst?.hydrogen_fuel);gauge(5,"Quantum",inst?.quantum_fuel)
    gauge(6,"Decoys",stock(1),off?(model?.flares??NaN):NaN)
    gauge(7,"Noise",stock(2),off?(model?.noise??NaN):NaN)
    const alt=valid(inst?.radar_altitude)&&Math.abs(inst.radar_altitude)<1e7?inst.radar_altitude:undefined
    const heading=valid(inst?.heading)?(inst.heading%360+360)%360:undefined
    // Keep the tape centered while the whole-m/s readout rounds to zero.
    const vertical=inst?.vertical_speed_indicator
    const climb=valid(vertical)&&Math.abs(vertical)<0.5?0:vertical
    Dials.flight([inst?.speed,alt,climb,heading,inst?.g_meter?.current,inst?.g_meter?.max])
    metric("i",0,"Speed",num(inst?.speed),"m/s")
    metric("i",1,"Radar alt",num(alt),"m")
    metric("i",2,"Vert speed",num(climb),"m/s")
    metric("i",3,"Heading",valid(heading)?String(Math.round(heading)%360).padStart(3,"0"):"—","°")
    metric("i",4,"G-force",num(inst?.g_meter?.current,1),"G");metric("i",5,"Peak G",num(inst?.g_meter?.max,1),"G")
  }
  metric("p",0,"Health",num((pct(t?.health)??NaN)*100),"%")
  metric("p",1,"O₂",oxygen,"%")
  metric("p",2,"Water",water,"%")
  metric("p",3,"Food",food,"%")
  Dials.pilotHealth(pct(t?.health))
  metric("p",4,"Pulse",pulse,"bpm")
  metric("p",5,"Temp",body,"°C")
  metric("p",6,"Wallet",amount(a?.uec_balance),"aUEC")
  renderControls(v,off)
  set("focus",v.channel?(v.focus?tr("Active"):tr("Background")):"—")
  set("age",valid(v.age)?v.age+" ms":"—")
  get("preview").hidden=!off
  get("online").hidden=off
  set("gameBuild",v.game_build??"—")
  get("flight").classList.toggle("selected",!walking)
  get("walk").classList.toggle("selected",walking)
  button("prev").disabled=button("next").disabled=walking
  set("cycleName",walking?tr("Player"):["Ares Inferno","Prospector","Corsair","Hermes"][shipIndex])
}
async function poll(){
  try{
    view=await invoke<Snapshot>("snapshot")
    if(view.shortcut_revision!==undefined&&view.shortcut_revision!==shortcutRevision){
      shortcutRevision=view.shortcut_revision;window.cancelPanelPress();reloadPreviews()
    }
    LeftPanel.setKeyboardLayout(!!view.qwerty)
    if(Locale.apply(view.language)){
      window.cancelPanelPress()
      layoutKey="";expires=0
      Journal.languageChanged()
      Voice.relabel()
      OutfitPanel.paint()
      Maintenance.indicators()
      LeftPanel.relabel()
    }
    if(view.channel)preview=view.channel
    if(press&&(performance.now()-press.at>6500||press.session!==view.session||(!demoActive(view)&&press.command&&(!view.ready||press.focus!==view.focus))))endPress()
    if(!view.builds[0]&&view.builds[1])preview="PTU"
    render()
  }catch{
    view={status:"Connection lost",ready:false,focus:false,session:-1,saved:[false,false],builds:[null,null]}
    render()
  }finally{setTimeout(poll,view?.frame?150:500)}
}
async function settings(){
  document.body.className="settings"
  document.title="SC Xeneon Companion  /  Advanced settings"
  const option=(id:string,label:string,hint:string)=>
    '<button class="pref" id="'+id+'" role="switch" aria-label="'+label+'" aria-checked="false" disabled>'+
    '<span>'+label+'<small>'+hint+'</small></span><b>…</b></button>'
  root.innerHTML='<div class="settingsHeadline"><h2 id="settingsTitle">Advanced settings</h2><select aria-label="Application language" id="language"><option lang="en" value="en">English</option><option lang="fr" value="fr">Français</option><option lang="de" value="de">Deutsch</option><option lang="es" value="es">Español</option><option lang="zh-CN" value="zh-CN">简体中文</option></select></div>'+Maintenance.markup+Voice.markup+
    '<section id="shortcutPage" hidden></section><div id="preferences"><h3>Application<button id="openVoice">AI</button><button id="openShortcuts">Shortcuts</button><button id="openUpdates">Updates</button></h3>'+
    option("startup","Start with Windows","Launch the companion when you sign in.")+
    option("follow_game","Hide when Star Citizen exits","Opens with the game and stays visible if reopened manually.")+
    option("auto_open_contracts","Open new contracts","Show each contract when you accept it in LIVE.")+
    option("demo_mode","Demo mode","Simulate the dashboard only when the game is closed.")+
    '<div class="preferencePairs">'+
      '<div id="renderMode" role="group" aria-labelledby="renderTitle" aria-describedby="renderHint">'+
        '<span id="renderTitle">Rendering</span><button id="renderSoftware" disabled>Software</button><button id="renderHardware" disabled>Hardware</button></div>'+
      '<div id="keyboardLayout" role="group" aria-labelledby="keyboardTitle">'+
        '<span id="keyboardTitle">Touch keyboard</span><button id="layoutAzerty" disabled>AZERTY</button><button id="layoutQwerty" disabled>QWERTY</button></div>'+
      '<small id="renderHint">Hardware rendering may lag when cockpit MFDs are visible.</small>'+
      '<small id="renderRestart" role="status" hidden>Quit and reopen the companion to apply.</small>'+
      '<small id="renderError" role="alert" hidden>Cannot save rendering mode</small></div>'+
    '<div id="prefError" role="status"></div><h3>Game telemetry</h3>'+choices(["live","ptu"],channels)+
    '<div class="credentialLabel"><label for="key">Telemetry passphrase</label><div id="credentialState"></div></div>'+
    '<input type="password" id="key" autocomplete="off" spellcheck="false" maxlength="128" placeholder="Enter a new passphrase">'+
    '<p>Saved separately for LIVE and PTU in Windows Credential Manager.</p>'+
    '<div class="choices"><button id="save" class="selected">Save &amp; test</button><button id="delete">Forget</button><button id="done">Done</button></div><div id="result" role="status"></div></div>'
  const layoutButtons=[button("layoutAzerty"),button("layoutQwerty")]
  function showLayout(qwerty:boolean){
    layoutButtons.forEach((b,i)=>{
      const selected=qwerty===(i===1)
      b.classList.toggle("selected",selected)
      b.setAttribute("aria-pressed",String(selected))
      b.disabled=false
    })
  }
  layoutButtons.forEach((b,i)=>b.onclick=async()=>{
    if(b.getAttribute("aria-pressed")==="true")return
    layoutButtons.forEach(el=>el.disabled=true)
    set("prefError","")
    try{showLayout(await invoke<boolean>("keyboard_layout",{qwerty:i===1}))}
    catch{
      set("prefError",tr("Cannot save keyboard layout"))
      layoutButtons.forEach(el=>el.disabled=false)
    }
  })
  const renderButtons=[button("renderSoftware"),button("renderHardware")]
  async function renderMode(software:boolean|null){
    renderButtons.forEach(b=>b.disabled=true)
    try{
      const data=await invoke<{software:boolean,active:boolean}>("rendering",{software})
      renderButtons.forEach((b,i)=>{
        const selected=data.software===(i===0)
        b.classList.toggle("selected",selected)
        b.setAttribute("aria-pressed",String(selected))
      })
      get("renderRestart").hidden=data.active===data.software
      get("renderError").hidden=true
    }catch{get("renderError").hidden=false}
    finally{renderButtons.forEach(b=>b.disabled=false)}
  }
  renderButtons.forEach((b,i)=>b.onclick=()=>void renderMode(i===0))
  void renderMode(null)
  for(const name of ["startup","follow_game","auto_open_contracts","demo_mode"]){
    const control=button(name)
    const indicator=control.querySelector("b")!
    let state:boolean|undefined
    const change=async(enabled:boolean|null)=>{
      control.disabled=true
      if(enabled!==null)set("prefError","")
      try{
        state=await invoke<boolean>(name,{enabled})
        control.setAttribute("aria-checked",String(state))
        indicator.textContent=tr(state?"ON":"OFF")
      }catch(error){
        if(state===undefined)indicator.textContent=tr("Retry")
        set("prefError",typeof error==="string"?tr(error):tr("Settings unavailable"))
      }finally{control.disabled=false}
    }
    control.onclick=()=>void change(state===undefined?null:!state)
    void change(null)
  }
  Notifications.settings()
  Locale.bind(root)
  const lang=get("language") as HTMLSelectElement
  function displayLanguage(code:Locale.Code){
    Locale.apply(code);lang.value=code;Maintenance.paint();Notifications.language()
    document.title=tr("SC Xeneon Companion  /  Advanced settings")
    for(const node of document.querySelectorAll<HTMLButtonElement>(".pref[aria-checked]")){
      const value=node.querySelector("b")!
      if(value.textContent!=="…")value.textContent=tr(node.getAttribute("aria-checked")==="true"?"ON":"OFF")
    }
  }
  lang.onchange=async()=>{
    lang.disabled=true
    try{
      displayLanguage(await invoke<Locale.Code>("language",{code:lang.value}))
      set("result","");set("prefError","");await update()
    }catch{lang.value=Locale.language;set("prefError",tr("Language unavailable"))}
    finally{lang.disabled=false}
  }
  const field=get("key") as HTMLInputElement
  let selected:Channel="PTU"
  let testing:Channel|undefined
  async function update(){
    const s=await invoke<Snapshot>("snapshot")
    const idx=channels.indexOf(selected)
    channels.forEach((c,i)=>get(c.toLowerCase()).classList.toggle("selected",i===idx))
    button("delete").disabled=!s.saved[idx]
    if(testing===selected&&s.channel===selected&&s.status!=="Checking connection"){
      set("result",s.frame?tr("Connection confirmed"):tr("Saved · ")+tr(s.status))
      if(s.frame)testing=undefined
    }
    set("credentialState",(s.saved[idx]?tr("Saved"):tr("Not configured"))+"  /  "+(s.channel&&s.channel!==selected?tr("Other channel running"):tr(s.status)))
  }
  channels.forEach(c=>get(c.toLowerCase()).onclick=()=>{
    selected=c;testing=undefined;field.value="";set("result","");void update()
  })
  async function storeKey(remove:boolean){
    if(remove&&!confirm(tr("Forget the ")+selected+tr(" passphrase on this PC?")))return
    if(!remove&&!field.value.trim()){set("result",tr("Enter a passphrase first"));return}
    testing=undefined
    const pending=invoke("credential",{channel:selected,secret:remove?null:field.value.trim()})
    field.value=""
    try{
      await pending
      const s=await invoke<Snapshot>("snapshot")
      if(!remove)testing=selected
      set("result",remove?tr("Removed"):s.channel===selected?tr("Saved · Checking connection…"):tr("Saved · Waiting for ")+selected)
      await update()
    }catch{set("result",tr("Could not update the Windows credential."))}
  }
  get("save").onclick=()=>void storeKey(false)
  get("delete").onclick=()=>void storeKey(true)
  Voice.settings()
  Shortcuts.mount()
  Maintenance.mount()
  const s=await invoke<Snapshot>("snapshot")
  showLayout(!!s.qwerty)
  displayLanguage(s.language??"en")
  selected=s.channel??(location.hash.startsWith("#LIVE")?"LIVE":s.builds[1]?"PTU":"LIVE")
  await update()
  setInterval(update,1000)
}
if(window.__TAURI__.window.getCurrentWindow().label==="settings")void settings()
else panel()
