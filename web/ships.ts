// Manual stock target and the weapons of the occupied seat are independent.
namespace ShipGuide {
  export type Mount={key:string|null,selected:boolean,powered:boolean,ready:boolean}
  type Damage={physical:number|null,energy:number|null}
  type Part=[string,number,boolean]
  type Reading=number|null
  type Target=Damage&{
    key:string,name:string,role:string|null,shields:Reading,parts:Part[],stock:Record<string,number>
    nav:Reading,scm:Reading,boost:Reading,pitch:Reading,yaw:Reading,roll:Reading,scu:Reading,em:Reading,ir:Reading,csZ?:Reading
  }
  type Gun=Damage&{name:string|null,size:number|null,pellets:number|null}
  type Catalogue={ships:Target[],guns:Record<string,Gun>}
  const {element,btn}=LeftPanel
  let channel:Channel="LIVE",build="",epoch=0,loading:Promise<void>|undefined
  let data:Catalogue|undefined,target:Target|undefined,picture:string|undefined
  let showGuns=false,refreshing=false
  let candidates:Target[]|undefined
  let mounts:Mount[]=[],seat="",last="",query="",typing=false,parts=false,error=""
  const key=(name:string)=>name.normalize("NFD").toLowerCase().replace(/[\p{M}\s._'’/-]/gu,"")
  const fmt=(n:number|null)=>valid(n)?n.toLocaleString(Locale.tag(),{maximumFractionDigits:2}):"—"
  function signal(n:Reading|undefined,estimate:boolean){
    if(!valid(n))return "—"
    const text=n<1000?fmt(n):(n/1000).toLocaleString(Locale.tag(),{minimumFractionDigits:1,maximumFractionDigits:1})+"k"
    return (estimate?"≈":"")+text
  }
  const root=()=>get("ships")
  function find(value:string){
    const q=key(value)
    const ships=data?.ships??[]
    const direct=ships.filter(s=>!q||key(s.name).includes(q)||key(s.key).includes(q))
    return direct.length?direct:Vocabulary.ships(value,ships,false)
  }
  export function update(v:Snapshot,c:Channel,catalogue:string|null,live:boolean){
    const reset=c!==channel||build!==(catalogue??"")||refreshing&&!v.refreshing
    refreshing=!!v.refreshing
    if(reset){
      epoch++;channel=c;build=catalogue??""
      data=target=picture=loading=candidates=undefined
      query=error="";showGuns=parts=typing=false
    }
    // Rovers may send an occupied seat and live guns without any vehicle block.
    // This permits a comparison only. Never infer a loadout from the seat name.
    const actor=v.frame?.actor?.state
    const seatOnly=!v.frame?.vehicle?.state&&actor?.locomotion===3&&
      (!!actor.seat_class||actor.crew_role>0)
    const current=live&&v.channel===c&&(v.frame?.vehicle?.state||seatOnly)&&
      v.status==="Connected"&&(v.age==null||v.age<2000)
    const guns=current?v.frame?.weapons?.guns??[]:[]
    const role=current?(seatOnly?"Seat":turretBar(v)?"Gunner":v.role??""):""
    const sig=JSON.stringify([role,guns])
    if(!reset&&sig===last)return
    last=sig;seat=role;mounts=guns
    if(!root().hidden&&(reset||!parts&&!showGuns&&!typing))draw()
  }
  function load(){
    if(!build||data||loading||error)return loading
    const seq=epoch
    loading=invoke<Catalogue>("ship_stats",{channel,expected:build}).then(result=>{
      if(seq===epoch)data=result
    }).catch(()=>{
      if(seq===epoch)error="Rebuild the catalogue for ship data"
    }).finally(()=>{
      if(seq===epoch){loading=undefined;draw()}
    })
    return loading
  }
  function select(ship:Target){
    target=ship;showGuns=typing=parts=false;picture=undefined
    const seq=epoch
    draw()
    invoke<Model>("model",{channel,className:ship.key,expected:build,seatClass:null}).then(m=>{
      if(seq!==epoch||target!==ship||!m.image)return
      picture=m.image
      const img=root().querySelector<HTMLImageElement>(".sgVisual img")
      if(img){img.src=picture;img.hidden=false}
    }).catch(()=>{}) // A missing projection never blocks the stock figures.
  }
  function metric(label:string,value:string){
    const cell=element("div","sgCell")
    cell.append(element("small","",tr(label)),element("strong","",value))
    return cell
  }
  function deflectionScale(shot:Reading,threshold:Reading){
    const scale=element("div","sgScale")
    scale.setAttribute("aria-hidden","true")
    if(!valid(shot)||!valid(threshold)){
      scale.classList.add("unavailable")
      return scale
    }
    // Both positions share a linear scale. Keep room for the brighter tip.
    const limit=Math.max(threshold*1.5,shot*1.05,1)
    scale.style.setProperty("--shot",100*shot/limit+"%")
    scale.style.setProperty("--threshold",100*threshold/limit+"%")
    scale.append(element("i",""),element("b",""))
    return scale
  }
  function compare(t:Target){
    const groups=new Map<string,{mount:Mount,count:number}>()
    for(const mount of mounts){
      const id=JSON.stringify(mount),group=groups.get(id)
      if(group)group.count++
      else groups.set(id,{mount,count:1})
    }
    let alpha:number|null=0,ready=0
    const rows=[...groups.values()].map(({mount:m,count})=>{
      const id=m.key?.toLowerCase()??""
      const gun=data&&Object.hasOwn(data.guns,id)?data.guns[id]:undefined
      const energy=gun?.energy,physical=gun?.physical
      // Do not guess the effective penetration of mixed or special damage.
      const kind=valid(energy)&&energy>0&&physical===0?"energy":
        valid(physical)&&physical>0&&energy===0?"physical":null
      const value=kind?gun![kind]:null,threshold=kind?t[kind]:null
      const status=!m.selected?"Outside group":!m.powered?"Offline":!m.ready?"Not ready":"Ready"
      if(status==="Ready"){
        ready+=count
        if(alpha!==null&&valid(value)&&valid(gun?.pellets)&&gun.pellets>0)alpha+=value*count*gun.pellets
        else alpha=null
      }
      const result=!valid(value)||!valid(threshold)?"Unknown":Math.abs(value-threshold)<0.0001?
        "At threshold":value>threshold?"Above":"Below"
      const margin=valid(value)&&valid(threshold)?Math.round((value-threshold)*10000)/10000:null
      return {margin,name:gun?.name||m.key||tr("Unknown"),count,status,kind,value,threshold,result,pellets:gun?.pellets}
    })
    return {rows,alpha:ready?alpha:null,ready}
  }
  export async function navigate(value:string,spoken=false){
    const request=value.trim().replace(/^(?:(?:affiche[- ]moi|montre[- ]moi|show me)\s+)?(?:(?:les )?caract[ée]ristiques (?:du |de l['’]|de )|(?:the )?stats (?:for |of ))?(?:le |la |l['’]|the )?/i,"").trim()
    target=candidates=undefined;showGuns=typing=parts=false;query=request;error=""
    LeftPanel.show("ships")
    const seq=epoch
    await loading
    if(epoch!==seq||root().hidden||!data||query!==request||target||typing)return {shown:false}
    if(!query)return {shown:true,count:data.ships.length}
    const ranked=Vocabulary.ships(query,data.ships,spoken)
    const matches=ranked.length?ranked:spoken&&/\d/.test(query)?[]:find(query)
    // Keep an unrecognised transcription out of the search field. Show actual
    // catalogue choices, or restore the full picker when nothing is plausible.
    if(spoken)query=""
    if(matches.length!==1){
      candidates=matches.length?matches:undefined
      draw()
      return {shown:matches.length>0,count:matches.length,choices:matches.slice(0,6).map(s=>s.name)}
    }
    const chosen=matches[0]
    select(chosen)
    const {name,shields,energy,physical}=chosen
    const {rows,alpha}=compare(chosen)
    return {shown:true,name,stockShields:shields,vitalHP:total(chosen,true),hullHP:total(chosen,false),
      stockGuns:chosen.stock,scu:chosen.scu,scm:chosen.scm,nav:chosen.nav,boost:chosen.boost,
      pitch:chosen.pitch,yaw:chosen.yaw,roll:chosen.roll,em:chosen.em,ir:chosen.ir,
      csZ:chosen.csZ??null,signatureBasis:"EM and IR are stock SCM estimates. CS Z is the catalogue radar cross section.",
      fullArmor:{energy,physical},readyVolley:alpha,perProjectile:rows.slice(0,12)}
  }
  function total(t:Target,vital:boolean){
    if(!t.parts.length||vital&&!t.parts.some(p=>p[2]))return null
    return t.parts.filter(p=>!vital||p[2]).reduce((a,p)=>a+p[1],0)
  }
  function search(el:HTMLElement){
    const bar=element("div",typing?"mineTyping":"mineSearch")
    const label=tr("Search ships")
    if(typing){
      bar.append(btn("‹","",()=>{typing=false;draw()},tr("Cancel search")),
        element("span","",query||label))
    }else{
      const field=btn("","mineInput",()=>{candidates=undefined;typing=true;draw()},label)
      field.innerHTML=svg("M16 16l5 5M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0")
      field.append(element("span","",query||label))
      bar.append(field)
    }
    if(query||typing||candidates)bar.append(btn("×","mineClear",()=>{query="";candidates=undefined;draw()},tr("Clear text")))
    const results=candidates??find(query)
    const list=element("div","sgRows")
    const menu=PanelScroll.list("Ships",query,list,results,s=>{
      const b=btn("","sgShip",()=>select(s),s.name)
      const group=compare(s).rows.filter(r=>r.status==="Ready")
      const best=group.filter(r=>valid(r.margin)).sort((a,b)=>b.margin!-a.margin!)[0]
      if(!best){b.append(element("span","",s.name),element("small","",s.role??""),element("i","","›"));return b}
      const label=best.result==="Above"?"Passes":group.some(g=>!valid(g.margin))?"Unknown":
        best.result==="Below"?"Deflected":"At threshold"
      b.append(element("span","",s.name),element("small","",tr(best.kind==="energy"?"Energy":"Physical")+"  "+fmt(best.threshold)),
        element("b",label==="Passes"?"above":"below",tr(label)),element("i","","›"))
      return b
    },61)
    if(!results.length)list.append(element("p","",tr("Ship not found")))
    el.append(bar,element("div","sgCaption",tr("Stock configuration")+"  ·  "+amount(results.length)),menu)
    if(typing)el.append(LeftPanel.keys(query,s=>{query=s;draw()}))
  }
  function details(el:HTMLElement,t:Target){
    const bar=element("div","sgHeader")
    bar.append(LeftPanel.link(tr("Back"),"back",()=>{
      if(showGuns)showGuns=false
      else if(parts)parts=false
      else target=undefined
      draw()
    }),element("strong","",t.name))
    if(!parts&&!showGuns&&t.parts.length)bar.append(LeftPanel.link(tr("Parts"),"objectives",()=>{parts=true;draw()}))
    el.append(bar)
    if(showGuns){
      el.append(element("div","sgCaption",tr("Stock guns")),
        PanelScroll.list("Stock guns",t.key,element("div","sgRows"),Object.entries(t.stock),
          ([name,count])=>element("div","sgPart",count+" × "+name)))
      return
    }
    if(parts){
      el.append(element("div","sgCaption",tr("Part durability")+"  ·  "+t.parts.length),
        PanelScroll.list("Parts",t.key,element("div","sgRows"),t.parts,([name,hp,vital])=>{
          const row=element("div","sgPart"+(vital?" vital":""))
          row.append(element("span","",name.replace(/^geo_/i,"").replace(/_mesh\b/gi,"").replace(/_/g," ")),
            element("small","",vital?tr("Vital"):""),element("strong","",fmt(hp)+" HP"))
          return row
        },54))
      return
    }
    const specs=element("div","sgSpecs")
    const visual=element("div","sgVisual"),img=element("img","")
    img.alt=t.name;img.hidden=!picture
    if(picture)img.src=picture
    visual.append(img,element("small","",tr("Stock")))
    const values=element("div","sgValues")
    values.append(metric("Vital HP",fmt(total(t,true))),metric("Hull HP",fmt(total(t,false))),metric("Shield HP",fmt(t.shields)))
    const armor=element("div","sgArmor")
    armor.append(element("strong","",tr("Deflection")+"\n"+tr("100% armor")),metric("Energy",fmt(t.energy)),metric("Physical",fmt(t.physical)))
    specs.append(visual,values,armor)
    const {rows}=compare(t)
    const flight=element("div","sgFlight")
    for(const [label,n,u] of [["Cargo",t.scu," SCU"],["NAV",t.nav,""],["SCM",t.scm,""],["Boost",t.boost,""],["Pitch",t.pitch,"°"],["Yaw",t.yaw,"°"],["Roll",t.roll,"°"]] as const){
      const metricLabel=label==="NAV"||label==="SCM"||label==="Boost"?tr(label)+" m/s":u==="°"?tr(label)+" · °/s":label
      flight.append(metric(metricLabel,fmt(n)+(n&&label==="Cargo"?u:"")))
    }
    const guns=Object.entries(t.stock).map(([k,n])=>n+"× "+k.replace(/ (Cannon|Repeater)$/,"")).join(" · ")||"—"
    const stock=btn("","sgStock sgLoadout",()=>{showGuns=true;draw()},tr("Stock guns")+" · "+guns)
    stock.disabled=!Object.keys(t.stock).length
    stock.append(element("small","",tr("Stock guns")),element("span","",guns))
    const sig=element("div","sgStock sgSig")
    sig.append(element("small","",tr("Signatures")+" · SCM"),
      element("span","","EM "+signal(t.em,true)+"   ·   IR "+signal(t.ir,true)+"   ·   CS Z "+signal(t.csZ,false)))
    el.append(specs)
    const lower=element("div","sgLower"),col=element("div","sgLeft"),right=element("div","sgRight")
    col.append(flight,sig,stock)
    const caption=element("div","sgCaption",tr("Deflection check"))
    const glyph=element("i","")
    glyph.innerHTML=svg("M12 2 3 6v5q1 7 9 11 8-4 9-11V6Z M6 13l6-5 5 5m-6 0 1-5 5 1")
    caption.prepend(glyph)
    right.append(caption)
    lower.append(col);if(rows.length)lower.append(right);else lower.classList.add('sgSolo');el.append(lower)
    if(rows.length){
      right.append(PanelScroll.list("Weapons",t.key+"/"+seat,element("div","sgRows"),rows,r=>{
        const row=element("div","sgGun"+(r.status==="Ready"?"":" inactive"))
        const name=element("div","")
        name.append(element("strong","",r.name.replace(/ Repeater$/,"")),element("small","",tr(seat==="Seat"?"Current seat weapons":"Your current ship’s weapons")+
          (r.pellets&&r.pellets>1?" · "+r.pellets+" × "+fmt(r.value):"")))
        const indicator=metric(r.result==="Above"?"Passes":r.result==="Below"?"Deflected":r.result,(r.margin!==null&&r.margin>0?"+":"")+fmt(r.margin))
        const tone=r.result==="Above"?"above":r.result==="Below"?"below":"neutral"
        row.dataset.tone=tone
        indicator.classList.add("sgVerdict",tone)
        if((indicator.lastElementChild?.textContent?.length??0)>7)indicator.classList.add("wideMargin")
        const sign=element("i","")
        sign.innerHTML=svg(tone==="above"?"M12 3v18M2 12h20m-5-5 5 5-5 5":
          tone==="below"?"M19 3v18M2 19l14-7L5 5m1 6L5 5l6-1":"M12 3v18M2 12h6m8 0h6")
        indicator.prepend(sign)
        const stats=element("div","sgCompare")
        stats.append(metric(r.kind==="physical"?"Physical / shot":r.kind?"Energy / shot":"Per shot",fmt(r.value)),
          metric("Threshold",fmt(r.threshold)))
        row.append(name,stats,deflectionScale(r.value,r.threshold),indicator)
        if(r.status!=="Ready")row.append(element("small","sgState",tr(r.status)))
        return row
      }))
    }
    if(rows.length)el.append(element("p","sgHint",tr("Per projectile vs intact armor. Excludes shields, range and weak points.")))
  }
  export function draw(){
    const el=root()
    if(el.hidden)return
    el.replaceChildren()
    if(!data){
      load()
      el.append(element("div","sgEmpty",tr(!build?"Catalogue unavailable":error||"Reading ships…")))
    }else if(target)details(el,target)
    else search(el)
  }
}
