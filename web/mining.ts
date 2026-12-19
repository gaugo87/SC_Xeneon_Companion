// Current location comes from the live hierarchy. A local log can suggest a past stop.
// Its keys are ordinary panel buttons: no WebView focus and no game input.
namespace Mining {
  type Deposit={provider:string,mode:string,name:string,base:number,rocks:number,rs:number}
  type Site={provider:string,record:string,name:string,system:string,relation:string}
  type Index={build:string,deposits:Deposit[],sites:Site[]}
  type Area={name:string,system:string,links:Site[]}
  type Entry={name:string,mode:string,rows:Deposit[],hits:Deposit[]}
  type Loc={id?:string,display_name:string}
  const modes:Record<string,string>={SpaceShip_Mineables:"Ship",GroundVehicle_Mineables:"ROC",FPS_Mineables:"Hand"}
  const clean=(s:string)=>s.toLowerCase().normalize("NFD").replace(/[^a-z0-9]/g,"")
  const oreName=(s:string)=>s.replace(/^Raw /,"").replace(/ \((Raw|Ore|R)\)$/,"")
  const recordId=(s:string)=>s.replace(/^StarMapObject\./i,"").toLowerCase()
  const byName=(a:Area,b:Area)=>a.name.localeCompare(b.name,undefined,{numeric:true})
  const rsText=(n:number)=>String(n)
  let data:Index|undefined, areas:Area[]=[], key="",error="",request=0
  let query="", mode="", area:Area|undefined, choosing=false, focusOre:Entry|undefined
  // Permanent catalogue scope is separate from the temporary Near me picker.
  const systems=["Nyx","Pyro","Stanton"]
  let siteSystem=""
  let searchSites:Area[]|undefined, filterRS=0, picker:"ore"|"place"|undefined, draft="", hint="", system=""
  type PlaceHint={name:string,system:string,observed:string,moved:boolean,site?:string|null}
  let localChannel:Channel="PTU",lookup=0,loggedSite:Area|undefined,loggedSystem=""
  function forgetStop(){
    lookup++;loggedSite=undefined;loggedSystem=""
  }
  let hierarchy:Loc[]=[],session=-1,travel=false,target="",lastJump=""
  const {element,btn,toggle}=LeftPanel
  export function hasMaterial(name:string){
    return !!data?.deposits.some(row=>clean(oreName(row.name))===clean(name))
  }
  export function findMaterial(name:string){
    if(!hasMaterial(name))return
    reset();query=name
    LeftPanel.show("mine")
  }
  function collect(sites:Site[]){
    const groups=new Map<string,Area>()
    for(const s of sites){
      const id=s.name+"|"+s.system
      let g=groups.get(id)
      if(!g){g={name:s.name,system:s.system,links:[]};groups.set(id,g)}
      g.links.push(s)
    }
    return [...groups.values()].sort(byName)
  }
  async function waitForCatalogue(){
    for(let i=0;!data&&!error&&i<35;i++)await new Promise(r=>setTimeout(r,80))
  }
  export async function spokenName(value:string){
    await waitForCatalogue()
    const names=new Set(data?.deposits.map(r=>oreName(r.name)))
    const name=oreName(value)
    if(["or","lor","mineraidor"].includes(clean(name))&&names.has("Gold"))return {value:"Gold"} as Vocabulary.Match
    return Vocabulary.match(name,names,true)
  }
  function canonicalSystem(value:string){
    const s=clean(value)
    if(["","all","tous","touslessystemes","allsystems"].includes(s))return ""
    return systems.find(name=>clean(name)===s)
  }
  export function currentSearch(){
    if(get("mine").hidden||!data||picker||choosing)return
    return {view:"mining",mineral:focusOre?.name||query,system:siteSystem||area?.system||"All",rs:filterRS||undefined}
  }
  function report(){
    const scope=currentSearch()
    if(!scope||get("mine").dataset.system!==siteSystem)return {shown:false}
    if(!focusOre){
      const matches=rowsByOre(query).length
      return {shown:true,system:scope.system,matches,empty:!matches}
    }
    const {relevant}=sitesFor(focusOre)
    return {shown:true,mineral:focusOre.name,system:scope.system,count:relevant.length,
      empty:!relevant.length,sites:relevant.slice(0,3).map(a=>a.name),
      signatures:signatures(focusOre.rows).map(({rocks,rs})=>({rocks,rs}))}
  }
  export function filterSystem(value:string){
    const next=canonicalSystem(value),scope=currentSearch()
    if(next===undefined||!scope)return {shown:false}
    const unchanged=!area&&next===siteSystem
    area=undefined;siteSystem=next
    // Rebuild from the complete index, including when leaving an empty system.
    if(focusOre){
      const old=focusOre
      focusOre=rowsByOre("").find(e=>e.mode===old.mode&&e.name===old.name)??{...old,rows:[],hits:[]}
    }
    PanelScroll.forget("Minerals","Mining sites")
    draw()
    return {...report(),unchanged}
  }
  export async function navigate(value:string,requestedSystem=""){
    await waitForCatalogue()
    const next=canonicalSystem(requestedSystem)
    if(next===undefined)return {shown:false}
    if(requestedSystem&&currentSearch()&&(!value||clean(oreName(value))===clean(focusOre?.name||query)))return filterSystem(requestedSystem)
    reset();query=oreName(value);siteSystem=next
    LeftPanel.show("mine")
    if(!value||!data)return report()
    const results=rowsByOre(query)
    const entry=results.find(e=>clean(e.name)===clean(query))||(results.length===1?results[0]:undefined)
    if(entry)openOre(entry)
    return report()
  }
  function reset(){
    forgetStop()
    PanelScroll.forget("Minerals","Mining sites","Areas","Ore choices","Ore suggestions")
    query="";mode="";area=undefined;choosing=false;focusOre=undefined;picker=undefined
    filterRS=0;searchSites=undefined;hint="";system="";siteSystem=""
  }
  function position(v:Snapshot){
    const next=v.frame?.actor?.state?.location?.hierarchy??[]
    if(session!==v.session||JSON.stringify(hierarchy)!==JSON.stringify(next)){
      const refresh=picker==="place"&&!!hint
      forgetStop()
      if(refresh){
        hint=tr("Location changed · Tap Near me again");system="";draw()
      }
    }
    hierarchy=next
    const q=v.frame?.vehicle?.state?.quantum
    if(!v.frame||session!==v.session){lastJump="";target="";travel=false;session=v.session}
    if(q?.state===4){
      if(!travel){target="";lastJump=""}
      travel=true
      if(q.target)target=q.target
    }else if(travel){
      // A reported cooldown only gives a hint. It cannot prove arrival.
      lastJump=q?.state===5?target:"";travel=false
    }
  }
  export function update(v:Snapshot,ch:Channel,build:string|null){
    localChannel=ch;position(v)
    const mismatch=!!v.channel&&(!v.game_build||v.game_build!==build)
    const next=ch+"/"+build+"/"+mismatch
    if(next===key)return
    key=next
    const id=++request
    reset();data=undefined;areas=[]
    error=!build?Maintenance.catalogueMessage(ch,true):mismatch?(v.game_build?Maintenance.catalogueMessage(ch,false):tr("Catalogue unavailable")):""
    draw()
    if(!build||mismatch)return
    invoke<Index>("mining",{channel:ch,expected:build}).then(result=>{
      if(id!==request)return
      if(result.build!==build||!result.deposits.length)throw Error()
      data=result;areas=collect(result.sites);draw();Blueprints.refreshResources()
    }).catch(()=>{
      if(id!==request)return
      error=tr("Mining catalogue unavailable");draw()
    })
  }
  function rowsByOre(text:string){
    const filter=clean(text),rs=/^\d+$/.test(filter)?Number(filter):null
    const providers=area?new Set(area.links.map(s=>s.provider)):siteSystem?
      new Set(data?.sites.filter(s=>s.system===siteSystem).map(s=>s.provider)):null
    const groups=new Map<string,Entry>()
    for(const r of data?.deposits??[]){
      if((mode&&r.mode!==mode)||(providers&&!providers.has(r.provider)))continue
      const name=oreName(r.name),id=r.mode+"/"+r.name
      if(rs==null&&!clean(name).includes(filter)&&!clean(r.name).startsWith(filter))continue
      let e=groups.get(id)
      if(!e){e={name,mode:r.mode,rows:[],hits:[]};groups.set(id,e)}
      e.rows.push(r)
      if(rs==null||r.rs===rs)e.hits.push(r)
    }
    return [...groups.values()].filter(e=>e.hits.length)
      .sort((a,b)=>a.name.localeCompare(b.name)||a.mode.localeCompare(b.mode))
  }
  function signatures(rows:Deposit[]){
    return [...new Map(rows.map(d=>[d.rocks+"/"+d.rs,d])).values()].sort((a,b)=>a.base-b.base||a.rocks-b.rocks)
  }
  function openOre(entry:Entry){
    focusOre=entry;picker=undefined;choosing=false;PanelScroll.forget("Mining sites")
    filterRS=/^\d+$/.test(clean(query))?Number(clean(query)):0
    draw()
  }
  function locate(a:Area){
    reset();area=a;draw()
  }
  function selectLocation(near=false,sites?:Area[]){
    forgetStop();searchSites=sites
    draft="";system="";hint="";PanelScroll.forget("Areas")
    if(near){
      system=areas.find(a=>a.system&&hierarchy.some(h=>clean(h.display_name??"")===clean(a.system)||
        clean(recordId(h.id??""))===clean(a.system)+"star"))?.system??""
      const local=areas.filter(a=>!system||system===a.system)
      for(const loc of [...hierarchy].reverse()){
        if(system&&clean(loc.display_name??"")===clean(system))continue
        const id=recordId(loc.id??"")
        const byId=id?local.filter(a=>a.links.some(s=>recordId(s.record)===id)):[]
        const hits=byId.length?byId:local.filter(a=>clean(a.name)===clean(loc.display_name??""))
        if(hits.length===1&&new Set(hits[0].links.map(l=>l.record)).size===1){locate(hits[0]);return}
      }
      hint=system?system+tr(" only · Choose an area"):tr("Location unknown · Choose an area")
      // No automatic choice or change of filters when only a log entry is available.
      const id=lookup
      if(data)invoke<PlaceHint|null>("last_place",{channel:localChannel,expected:data.build}).then(place=>{
        if(!place||id!==lookup||picker!=="place"||draft||!hint||(system&&place.system!==system))return
        const options=place.site&&!place.moved?areas.filter(a=>a.system===place.system&&
          a.links.some(s=>s.record===place.site)):[]
        loggedSite=options.length===1&&new Set(options[0].links.map(l=>l.record)).size===1?options[0]:undefined
        loggedSystem=place.system
        hint=tr("Last stop · ")+place.name+" · "+place.observed.slice(11,16)+" UTC"+(place.moved?tr(" · Left area"):"")
        draw()
      }).catch(()=>{})
    }
    picker="place";draw()
  }
  function nearLabel(a:Area,rows?:Deposit[]){
    const linked=rows?new Set(rows.map(r=>r.provider)):undefined
    const links=a.links.filter(l=>!linked||linked.has(l.provider))
    const kind=links.some(s=>s.relation==="surface")?"Surface":links.some(s=>s.relation==="container")?"Local":"Nearby"
    return [a.system,tr(kind),new Set(links.map(l=>l.record)).size>1?tr("Grouped"):""].filter(Boolean).join(" · ")
  }
  function locationRow(a:Area,rows?:Deposit[]){
    const b=btn("","minePlace",()=>locate(a),a.name)
    b.append(element("span","",a.name),element("small","",nearLabel(a,rows)),element("i","","›"))
    return b
  }
  // Ship deposits have one row per base RS, with columns aligned to rock count.
  // Larger hand/ROC clusters use compact cells with their individual multipliers.
  function matrix(e:Entry){
    const sig=signatures(e.rows)
    const ship=sig.every(d=>d.rocks<=6)
    const cells:(Deposit|undefined)[]=[]
    if(ship){
      for(const base of new Set(sig.map(d=>d.base))){
        for(let i=1;i<=6;i++)cells.push(sig.find(d=>d.base===base&&d.rocks===i))
      }
    }else cells.push(...sig)
    const lines=Math.ceil(cells.length/(ship?6:5))
    return {ship,cells,lines}
  }
  function summary(e:Entry){
    const b=btn("","mineOre",()=>openOre(e),e.name+" · "+tr(modes[e.mode]))
    const match=/^\d+$/.test(clean(query))?Number(clean(query)):0
    const {ship,cells,lines}=matrix(e)
    const top=element("div","mineOreHead")
    top.append(element("strong","",e.name),element("small","",tr(modes[e.mode]??e.mode)))
    top.append(element("em","",tr("View sites")),element("i","","›"))
    const grid=element("div","mineRsLine"+(ship?" shipTable":""))
    for(const r of cells){
      if(!r){grid.append(element("span","muted","–"));continue}
      const cell=element("span",r.rs===match?"hit":"")
      cell.append(element("small","","×"+r.rocks+" "),rsText(r.rs));grid.append(cell)
    }
    b.style.height=44+lines*28+"rem"
    b.append(top,grid);return b
  }
  function labelKey(text:string){
    return JSON.stringify([text,mode,area?.name,area?.system,siteSystem])
  }
  function browse(el:HTMLElement){
    const search=element("div","mineSearch")
    const input=btn("","mineInput",()=>{picker="ore";draft=query;draw()},tr("Search ore or RS"))
    input.innerHTML=svg("M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0M16 16l6 6")
    input.append(element("span",query?"":"muted",query||tr("Ore name or RS")))
    search.append(input)
    if(query)search.append(btn("×","mineClear",()=>{query="";draw()},tr("Clear search")))
    search.append(btn(tr("Near me"),"mineNearby",()=>selectLocation(true)))
    const filters=element("div","mineFilters")
    if(siteSystem)filters.append(btn(siteSystem+" ×","mineArea selected",()=>filterSystem("All"),tr("All systems")))
    else filters.append(btn((area?.name??tr("All areas"))+"  ⌄","mineArea",()=>selectLocation(),tr("Choose area")))
    for(const k of ["",...Object.keys(modes)])filters.append(btn(tr(modes[k]??"All"),mode===k?"selected":"",()=>{mode=k;draw()}))
    const found=rowsByOre(query)
    const list=element("div","mineList")
    const heading=element("div","mineCaption")
    heading.append(element("strong","",found.length+" "+tr(found.length===1?"POSSIBLE ORE":"POSSIBLE ORES")),
      element("span","",area?nearLabel(area):tr("RS by rock count")))
    el.append(search,filters,heading)
    if(!found.length){
      list.append(element("p","",tr("No matching ore or listed cluster size.")),btn(tr("Clear filters"),"",()=>{reset();draw()}))
    }
    el.append(PanelScroll.list("Minerals",labelKey(query),list,found,summary),
      element("div","mineNote",tr("Catalogue estimates · No live rock scan")))
  }
  function sitesFor(e:Entry){
    const rows=e.rows.filter(r=>!filterRS||r.rs===filterRS)
    const providers=new Set(rows.map(r=>r.provider))
    const relevant=areas.filter(a=>(!area||a===area)&&(!siteSystem||a.system===siteSystem)&&a.links.some(l=>providers.has(l.provider)))
    const score=(a:Area)=>a.links.some(l=>providers.has(l.provider)&&l.relation==="surface")?0:
      a.links.some(l=>providers.has(l.provider)&&l.relation==="nearby")?1:2
    relevant.sort((a,b)=>score(a)-score(b)||byName(a,b))
    return {rows,relevant}
  }
  function details(el:HTMLElement,e:Entry){
    const header=element("div","mineReturn")
    const pick=toggle(e.name,"oreSelect",choosing,()=>{choosing=!choosing;draw()},tr("Choose mineral"))
    header.append(LeftPanel.link(tr("Back"),"back",()=>{focusOre=undefined;choosing=false;draw()},tr("‹  Back")),pick,element("small","",tr(modes[e.mode])),LeftPanel.link("UEX","site",()=>Market.fromMining(e.name)))
    if(choosing){
      const entries=rowsByOre("")
      el.append(header,PanelScroll.list("Ore choices",labelKey(""),element("div","mineList"),entries,item=>{
        const b=summary(item);b.onclick=()=>{query="";openOre(item)};return b
      }))
      return
    }
    const caption=element("div","mineCaption")
    caption.append(element("strong","",tr("ROCK COUNT  /  RS")),element("span","",tr("Tap a value to filter sites")))
    const {ship,cells}=matrix(e)
    const grid=element("div","mineGrid"+(ship?" shipTable":""))
    for(const r of cells){
      if(!r){grid.append(element("span","blankRS","–"));continue}
      const b=btn("",filterRS===r.rs?"selected":"",()=>{filterRS=filterRS===r.rs?0:r.rs;draw()},"RS "+r.rs+" ×"+r.rocks)
      b.append(element("small","","×"+r.rocks),rsText(r.rs));grid.append(b)
    }
    const {rows,relevant}=sitesFor(e)
    const title=element("div","mineCaption siteCaption")
    const chips=element("div","mineSystems")
    for(const name of ["",...systems]){
      const selected=!area&&siteSystem===name
      const choice=btn(name||tr("All"),selected?"selected":"",()=>filterSystem(name),name||tr("All systems"))
      choice.setAttribute("aria-pressed",String(selected))
      chips.append(choice)
    }
    title.append(element("strong","",(filterRS?"RS "+filterRS:tr("POSSIBLE SITES"))+" · "+relevant.length),chips,LeftPanel.link(tr("Find site"),"site",()=>selectLocation(false,relevant),tr("Find site"),"mineFind"))
    const list=element("div","mineSites")
    if(!relevant.length)list.append(element("p","",tr("No named site linked in this build.")))
    const sites=PanelScroll.list("Mining sites",labelKey(e.name+filterRS),list,relevant,s=>locationRow(s,rows),53)
    el.append(header,caption,grid,title,sites,
      element("div","mineNote",tr("Possible deposits · Availability varies within an area")))
  }
  function keyboard(el:HTMLElement){
    const places=picker==="place",box=element("div","mineTyping")
    const cancel=btn("‹","",()=>{picker=undefined;draw()},tr("Cancel search"))
    const name=element("span",draft?"":"muted",draft||(places?tr("Find an area"):tr("Ore name or RS")))
    box.append(cancel,name,btn("×","",()=>{draft="";draw()},tr("Clear text")))
    const list=element("div","mineSuggestions")
    const footer=element("div","mineActions")
    el.append(box,element("div","mineHelp",places?(hint||tr("Select a location")):tr("Search the current area and mining mode")))
    if(places){
      const matches=(searchSites??areas).filter(a=>(!system||system===a.system)&&clean(a.name+" "+a.system).includes(clean(draft)))
      const actions=element("div","minePickTools")
      if(searchSites)actions.append(element("span","mineHelp",tr("Linked areas · ")+matches.length))
      else actions.append(btn(tr("All areas"),"",()=>{area=undefined;siteSystem="";picker=undefined;draw()}))
      if(system)actions.append(btn(system+" ×","",()=>{forgetStop();system="";hint="";draw()}))
      const candidate=loggedSite
      if(candidate)actions.append(btn(tr("Log · ")+candidate.name,"",()=>locate(candidate)))
      else if(loggedSystem&&!system&&areas.some(a=>a.system===loggedSystem)){
        actions.append(btn(tr("Browse ")+loggedSystem,"",()=>{system=loggedSystem;hint=system+tr(" · Choose an area");forgetStop();draw()}))
      }else if(hint&&lastJump){
        const suggested=lastJump
        actions.append(btn(tr("Last QT · ")+suggested,"",()=>{draft=suggested.toUpperCase();draw()}))
      }
      if(!matches.length)list.append(element("p","",tr("No matching area")))
      el.append(actions,PanelScroll.list("Areas",system+"/"+draft,list,matches,a=>locationRow(a),57))
    }else{
      const matches=rowsByOre(draft)
      el.append(PanelScroll.list("Ore suggestions",labelKey(draft),list,matches,row=>{
        const b=btn("","minePlace",()=>{query=draft;openOre(row)},row.name+" · "+tr(modes[row.mode]))
        b.append(element("span","",row.name),element("small","",tr(modes[row.mode])+" · RS "+row.hits[0].rs),element("i","","›"))
        return b
      }))
      if(!matches.length)list.append(element("p","",tr("No matches in the current filters.")))
      footer.append(btn(tr("Show matches  ·  ")+matches.length,"selected",()=>{query=draft;picker=undefined;draw()}))
    }
    const keys=LeftPanel.keys(draft,s=>{draft=s;draw()})
    el.append(keys)
    if(!places)el.append(footer)
  }
  export function draw(){
    if(get("mine").hidden)return
    const el=get("mine")
    el.dataset.system=siteSystem
    el.replaceChildren()
    if(!data){
      const block=element("div","mineEmpty")
      block.append(element("p","",error||tr("Reading local catalogue…")))
      if(error)block.append(element("small","mineHelp",tr("Use the gear icon for connection settings.")),
        btn(tr("Retry"),"",()=>{key="";render()}))
      el.append(block)
    }else if(picker)keyboard(el)
    else if(focusOre)details(el,focusOre)
    else browse(el)
  }
}
