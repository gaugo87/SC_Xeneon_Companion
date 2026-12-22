namespace Blueprints {
  type Plan={id:string,tier:number,name:string,product:string,seconds:number|null,missions:number,standard:boolean,added?:boolean|null}
  type Entry=Plan&{label:string,search:string,alt:string}
  export type Material={name:string,quantity:number|null,unit:string,quality:number|null,optional:boolean,choice:number|null}
  type Mission={title:string,giver:string,variants:number,rank:string|null,pool:number|null,once:boolean}
  type Detail={sources:Mission[],materials:Material[],choices:{take:number,options:number}[],incomplete:boolean,crafting?:Crafting.Data|null}
  const {btn,element,toggle}=LeftPanel
  const normalize=(text:string)=>text.normalize("NFD").toLowerCase().replace(/[^a-z0-9]/g,"")
  const decimal=(n:number|null)=>n==null?"—":n.toLocaleString("en-US",{maximumFractionDigits:6})
  const countText=(n:number)=>n+" mission"+(n===1?"":"s")
  let context="",channel:Channel="PTU",expected="",epoch=0
  let patch="",additions:Entry[]|undefined
  let entries:Entry[]|undefined, selected:Entry|undefined, detail:Detail|undefined
  let choosing=false,error="",query="",filter="All",draft=""
  let mode:"list"|"search"|"recipe"|"missions"|"unmatched"|"craft"="list"
  let simulation:Crafting.Simulator|undefined
  let loading:Promise<void>|undefined,link:{id:string,tier:number}|{name:string}|undefined
  // Only a unique title can confirm ownership. The search box intentionally
  // accepts looser matches than the received-plan notifications.
  const titleKey=(title:string)=>GameText.label(title).normalize("NFC").trim().toLowerCase()
    .replace(/\\n$/,"").trim().replace(/\s+/g," ")
    .replace(/^(?:civ|cmp|ind|mil|sth)\/\d+\/[a-d]\s+/,"")
    .replace(/^neutrino racing (flight suit|helmet) (\w+)$/,"$2 racing $1")
  const byName=new Map<string,Entry|null>()
  const recipeKey=(p:{id:string,tier:number|null})=>p.id+"/"+p.tier
  const owned=new Map<string,Entry>()
  let logged:string[]=[],unmatched:string[]=[],historyStatus=""
  function indexNames(){
    byName.clear()
    for(const entry of entries??[]){
      const key=titleKey(entry.name)
      if(!key)continue
      // Some localized armour names point to the wrong body part.
      const part=entry.product.match(/_(arms|core|helmet|legs)_/i)?.[1].toLowerCase()
      const labelPart=key.match(/\b(arms|core|helmet|legs)\b/)?.[1]
      byName.set(key,byName.has(key)||(part&&labelPart&&part!==labelPart)?null:entry)
    }
    updateOwned()
  }
  function updateOwned(){
    owned.clear()
    for(const p of entries??[])if(p.standard)owned.set(recipeKey(p),p)
    unmatched=[]
    for(const raw of logged){
      const title=GameText.label(raw)
      const entry=byName.get(titleKey(title))
      if(entry)owned.set(recipeKey(entry),entry)
      else unmatched.push(title)
    }
  }
  export function logsChanged(ch:Channel,names:ReadonlySet<string>,status:string){
    if(ch!==channel)return
    const changed=names.size!==logged.length||logged.some(name=>!names.has(name))
    const redraw=changed||(status!==historyStatus&&filter==="Owned")
    historyStatus=status
    if(changed){
      logged=[...names]
      updateOwned()
    }
    if(redraw&&entries)draw()
  }
  export function openReward(id:string,tier:number){
    selected=undefined;detail=undefined;choosing=false;mode="list"
    filter="All";query="";error=""
    link={id,tier}
    LeftPanel.show("plans")
  }
  export async function displayed(requested=filter){
    for(let i=0;i<36&&!get("plans").hidden&&(!entries||link||selected&&!detail)&&!error;i++){
      await new Promise(resolve=>setTimeout(resolve,80))
    }
    if(get("plans").hidden||!entries||error)return {shown:false,status:error||"Unavailable"}
    if(selected&&detail)return {shown:true,recipe:selected.label,materials:detail.materials.slice(0,12),
      incomplete:detail.incomplete||detail.materials.length>12,possibleMissions:detail.sources.length}
    if(requested==="New"&&!additions)return {shown:false,filter:requested,patch,comparisonAvailable:false,status:tr(noBaseline)}
    const found=matches(query)
    const result={shown:true,filter,count:found.length,examples:found.slice(0,6).map(p=>p.label)}
    return filter==="New"?{...result,patch,comparisonAvailable:true}:result
  }
  export async function spokenName(value:string){
    await ensureIndex()
    const q=normalize(value)
    if(entries?.some(e=>e.search.includes(q)||titleKey(e.label)===titleKey(value)))return {value} as Vocabulary.Match
    return Vocabulary.match(value,entries?.map(e=>e.label)??[])
  }
  export function filtered(which:"Owned"|"New",name:string){
    selected=undefined;link=undefined;detail=undefined;choosing=false;mode="list"
    filter=which;query=name
    LeftPanel.show("plans")
    return displayed(which)
  }
  export function navigate(name:string){
    if(name){openLogged(name);return}
    selected=undefined;link=undefined;detail=undefined;choosing=false;mode="list"
    filter="All";query=""
    LeftPanel.show("plans")
  }
  export function openLogged(name:string){
    selected=undefined;detail=undefined;choosing=false;mode="list"
    filter="All";query=name;error=""
    link={name}
    LeftPanel.show("plans")
  }
  function duration(n:number|null){
    if(n==null)return "—"
    const secs=Math.round(n)
    return [[Math.floor(secs/3600),"h"],[Math.floor(secs/60)%60,"m"],[secs%60,"s"]]
      .filter(pair=>pair[0]!==0).map(pair=>pair.join("")).join(" ")||"0s"
  }
  // Only repair a wrong body part when the other three products independently
  // agree on the exact name of the same family, variant and crafting tier.
  function catalogueLabels(plans:Plan[]){
    type Piece={index:number,slot:string,stated:string,prefix:string,suffix:string}
    const sets=new Map<string,Piece[]>()
    const labels=plans.map(p=>GameText.label(p.name))
    plans.forEach((plan,index)=>{
      const product=/^(.+?)_(arms|core|helmet|legs)_(\d+(?:_\d+)*)$/i.exec(plan.product)
      if(!product)return
      const key=product[1].toLowerCase()+"/"+product[3]+"/"+plan.tier
      const pieces=sets.get(key)??[]
      const name=/^(.+?\s)(arms|core|helmet|legs)(\s.*|)$/i.exec(labels[index])
      pieces.push({index,slot:product[2].toLowerCase(),stated:name?.[2].toLowerCase()??"",
        prefix:name?.[1]??"",suffix:name?.[3]??""})
      sets.set(key,pieces)
    })
    for(const pieces of sets.values()){
      if(pieces.length!==4||new Set(pieces.map(p=>p.slot)).size!==4)continue
      const wrong=pieces.filter(p=>p.slot!==p.stated)
      if(wrong.length!==1||!wrong[0].stated)continue
      const target=wrong[0],peer=pieces.find(p=>p!==target)!
      if(!pieces.every(p=>p.prefix===peer.prefix&&(p===target||p.suffix===peer.suffix)))continue
      const slot=target.slot[0].toUpperCase()+target.slot.slice(1)
      labels[target.index]=peer.prefix+slot+peer.suffix
    }
    return labels
  }
  function prepare(plans:Plan[]){
    const names=new Map<string,number>()
    const labels=catalogueLabels(plans)
    for(const name of labels)names.set(name,(names.get(name)??0)+1)
    return plans.map((p,i)=>{
      const name=labels[i]
      const code=p.id.replace(/^CraftingBlueprintRecord\.(BP_CRAFT_)?/i,"")
      const named=name&&!/^[@<]|^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(name)
      const label=named?name:code.replace(/_/g," ")
      const alt=(names.get(name)??0)>1?p.id.split(".").pop()!.replace(/^BP_CRAFT_/i,"").slice(-14):""
      const search=normalize(p.id.replace(/^CraftingBlueprintRecord\./,""))+" "+normalize(p.product.replace(/^EntityClassDefinition\./,""))
      return {...p,name,label,alt,search}
    }).sort((a,b)=>a.label.localeCompare(b.label))
  }
  export function update(v:Snapshot,ch:Channel,build:string|null){
    const mismatch=!!v.channel&&!(ch==="LIVE"&&v.hotfix)&&(!v.game_build||v.game_build!==build)
    const next=ch+"/"+build+"/"+mismatch
    if(next===context)return
    if(channel!==ch){logged=[];historyStatus=""}
    byName.clear();owned.clear();unmatched=[]
    context=next;channel=ch;expected=build??""
    patch="";additions=undefined
    epoch++;loading=undefined;link=undefined;entries=undefined;selected=undefined;detail=undefined;simulation=undefined
    PanelScroll.forget("Blueprints","Plan suggestions","Rewards","Materials")
    mode="list";choosing=false;query="";filter="All";draft=""
    error=!build?Maintenance.catalogueMessage(ch,true):mismatch?(v.game_build?Maintenance.catalogueMessage(ch,false):tr("Catalogue unavailable")):""
    draw()
  }
  function ensureIndex(){
    if(!entries&&expected&&!error)return loading??=loadIndex()
  }
  async function loadIndex(){
    const token=++epoch
    try{
      const data=await invoke<{plans:Plan[],patch:string|null}>("blueprints",{channel,expected})
      if(token!==epoch)return
      if(!data.plans.length)throw Error()
      entries=prepare(data.plans)
      patch=data.patch??expected
      additions=entries.some(p=>p.added!=null)?entries.filter(p=>p.added):undefined
      indexNames()
    }catch{if(token===epoch)error=tr("Blueprint catalogue unavailable")}
    finally{if(token===epoch){loading=undefined;draw()}}
  }
  async function choose(plan:Entry){
    const token=++epoch
    selected=plan;mode="recipe";detail=undefined;choosing=false;error="";simulation=undefined
    PanelScroll.forget("Rewards","Materials")
    draw()
    try{
      const item=await invoke<Detail>("blueprint_detail",{channel,expected,id:plan.id,tier:plan.tier})
      if(token!==epoch)return
      detail={...item,materials:item.materials.map(m=>({...m,name:GameText.label(m.name)}))}
      if(detail.crafting&&!detail.incomplete)simulation=Crafting.create(detail.crafting,detail.materials,detail.choices)
    }catch{if(token===epoch)error=tr("Recipe unavailable · Check catalogue")}
    if(token===epoch)draw()
  }
  function back(){
    if(choosing||mode==="missions"||mode==="craft"){choosing=false;mode="recipe";draw();return}
    epoch++;selected=undefined;detail=undefined;mode="list";error="";draw()
  }
  const noBaseline="No previous catalogue for this channel. Compare after the next game update."
  function newCaption(n:number){
    const label=n===1?tr("1 new blueprint in {version}"):tr("{n} new blueprints in {version}").replace("{n}",amount(n))
    return label.replace("{version}",patch)
  }
  function matches(text:string){
    const q=normalize(text)
    const source=filter==="New"?additions:entries
    const results=(source??[]).filter(p=>(filter!=="Missions"||p.missions>0)&&(filter!=="Owned"||owned.has(recipeKey(p)))
      &&(!q||normalize(p.label).includes(q)||p.search.includes(q)))
    if(q){
      const score=(e:Entry)=>{const n=normalize(e.label);return n===q?0:n.startsWith(q)?1:n.includes(q)?2:3}
      results.sort((a,b)=>score(a)-score(b))
    }
    return results
  }
  export function markOwned(row:HTMLElement,plan:{id:string,tier:number|null}){
    if(plan.tier===null)return
    const apply=()=>{
      const match=owned.get(recipeKey(plan))
      if(!match)return
      const mark=element("span","bpCheck")
      mark.innerHTML=svg("M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M7 12l3.4 3.4L17 8.8")
      mark.setAttribute("aria-hidden","true")
      row.classList.add("bpOwned")
      row.setAttribute("aria-description",match.standard?tr("Default blueprint"):tr("Received · Journal"))
      row.prepend(mark)
    }
    // A mission can be opened before the Blueprints tab. Keep the buttons
    // mounted under the user's finger while the shared index loads.
    const pending=ensureIndex()
    if(pending)void pending.then(()=>{if(row.isConnected)apply()})
    else apply()
  }
  function row(plan:Entry,short=false){
    const b=btn("","bpEntry",()=>{
      if(short){query=draft}
      void choose(plan)
    },plan.label+(plan.alt?" "+plan.alt:""))
    const main=element("span","bpName",plan.label)
    markOwned(b,plan)
    if(plan.alt)main.append(element("small",""," · "+plan.alt))
    const note=plan.missions?countText(plan.missions):plan.standard?tr("Default"):tr("Recipe")
    b.append(main,element("small",plan.missions?"bpLinked":"",note),element("i","","›"))
    return b
  }
  function search(el:HTMLElement){
    const box=element("div","mineTyping")
    box.append(btn("‹","",()=>{mode="list";draw()},tr("Cancel search")),
      element("span",draft?"":"muted",draft||tr("Blueprint or item")),
      btn("×","",()=>{draft="";draw()},tr("Clear text")))
    const results=matches(draft)
    const list=element("div","mineSuggestions")
    const menu=PanelScroll.list("Plan suggestions",filter+"/"+draft,list,results,p=>row(p,true),65)
    if(!results.length)list.append(element("p","",tr("No plans match these filters.")))
    const actions=element("div","mineActions")
    actions.append(btn(tr("Show matches  ·  ")+amount(results.length),"selected",()=>{
      query=draft;mode="list";draw()
    }))
    el.append(box,element("div","mineHelp",filter==="All"?tr("Search by name or item code"):tr("Filter · ")+tr(filter)),menu,
      LeftPanel.keys(draft,s=>{draft=s;draw()}),actions)
  }
  function browse(el:HTMLElement){
    // Voice and local navigation can request New before the index has loaded.
    // An empty array is a valid comparison, undefined means no baseline.
    if(filter==="New"&&!additions){filter="All";query=""}
    const bar=element("div","mineSearch")
    const input=btn("","mineInput",()=>{mode="search";draft=query;draw()},tr("Search blueprints"))
    input.innerHTML=svg("M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0M16 16l6 6")
    input.append(element("span",query?"":"muted",query||tr("Blueprint or item name")))
    bar.append(input)
    if(query)bar.append(btn("×","mineClear",()=>{query="";draw()},tr("Clear search")))
    const filters=element("div","bpFilters")
    for(const f of ["All","Missions","Owned","New"]){
      if(f==="New"&&!additions)continue
      const option=btn(f==="Missions"?tr("Mission rewards"):tr(f),f===filter?"selected":"",()=>{filter=f;draw()})
      option.setAttribute("aria-pressed",String(f===filter))
      filters.append(option)
    }
    const results=matches(query)
    const cap=element("div","mineCaption"+(filter==="Owned"?" bpSummary":""))
    let summary=channel+"  /  "+expected
    if(filter==="Owned"){
      const base=results.filter(p=>p.standard).length
      summary=historyStatus||[base?amount(base)+tr(" default"):"",results.length>base?amount(results.length-base)+tr(" from journal"):""]
        .filter(Boolean).join("  ·  ")
    }
    const count=amount(results.length)+" "+(results.length===1?tr("BLUEPRINT"):tr("BLUEPRINTS"))
    if(filter==="New")summary=query?count:channel
    cap.append(element("strong","",filter==="New"&&additions?newCaption(additions.length):count),
      element("span","",summary))
    if(filter==="Owned"&&unmatched.length&&!query){
      const open=LeftPanel.link(tr("Unmatched")+" · "+unmatched.length,"history",()=>{mode="unmatched";draw()})
      cap.append(open)
    }
    const list=element("div","bpResults")
    if(!results.length){
      const empty=filter==="New"&&!query?"No blueprints added since the previous catalogue.":
        filter==="Owned"?"No known owned blueprint matches.":"No matching blueprint."
      list.append(element("p","",tr(empty)),btn(tr("Clear filters"),"",()=>{filter="All";query="";draw()}))
    }
    el.append(bar,filters,cap,PanelScroll.list("Blueprints",filter+"/"+query,list,results,p=>row(p),64))
  }
  function unmatchedList(el:HTMLElement){
    const header=element("div","bpReturn")
    header.append(LeftPanel.link(tr("Back"),"back",()=>{mode="list";draw()}),element("strong","",tr("Unmatched")))
    el.append(header,element("p","",tr("Received in the journal. No unique match in this catalogue.")),
      PanelScroll.list("Unmatched",context,element("div","bpResults"),unmatched,
        name=>element("div","bpUnmatched",name)))
  }
  function title(el:HTMLElement,plan:Entry){
    const header=element("div","bpReturn")
    const label=toggle("","bpLabel",choosing,()=>{
      choosing=!choosing;mode="recipe";draw()
    },tr("Choose blueprint"))
    label.append(element("small","",plan.alt?tr("VARIANT · ")+plan.alt:tr("BLUEPRINT")),element("strong","",plan.label))
    if(owned.has(recipeKey(plan))){
      const stamp=element("span","bpStamp","✓ "+(plan.standard?tr("Default blueprint"):tr("Received · Journal")))
      label.querySelector("small")!.append(stamp)
    }
    header.append(LeftPanel.link(tr("Back"),"back",back,tr("‹  Back")),label)
    el.append(header)
  }
  function missions(el:HTMLElement,info:Detail){
    const cap=element("div","mineCaption")
    cap.append(element("strong","",countText(info.sources.length).toUpperCase()),element("span","",tr("Possible rewards on success")))
    const list=element("div","bpSources")
    const menu=PanelScroll.list("Rewards",selected!.id,list,info.sources,m=>{
      const item=element("div","bpMission")
      const head=element("div","bpIssuer")
      head.append(element("span","",m.giver||tr("Unknown issuer")))
      if(m.pool)head.append(element("small","",m.pool>1?tr("Pool of ")+m.pool:tr("Single plan")))
      const meta=[m.rank?tr("Min. rank · ")+m.rank:"",m.variants>1?m.variants+tr(" variants"):"",m.once?tr("One-time"):""]
      item.append(head,Missions.caption("strong",m.title),element("small","",meta.filter(Boolean).join("   /   ")))
      return item
    })
    el.append(cap,menu)
  }
  function material(m:Material,info:Detail){
    const showMine=Mining.hasMaterial(m.name)
    const b=showMine?btn("","bpMat link",()=>Mining.findMaterial(m.name),tr("Find ")+m.name+tr(" in Mining")):element("div","bpMat")
    const label=element("span","bpResource",m.name||tr("Unknown material"))
    if(m.optional)label.append(element("small","",tr("Optional")))
    if(!info.incomplete&&m.choice!=null){
      const choice=info.choices[m.choice]
      label.append(element("small","", tr("Choose ")+choice.take+tr(" of ")+choice.options))
    }
    const unit=m.unit==="standardCargoUnits"?"SCU":m.unit==="unité"?"pcs":m.unit
    b.append(label,element("span","",decimal(m.quantity)+(unit?" "+unit:"")),
      element("span","",decimal(m.quality)),element("i","",showMine?"›":""))
    return b
  }
  function recipe(el:HTMLElement,plan:Entry,info:Detail){
    const rewards=element("div","bpReward")
    rewards.append(element("span","",tr("Mission rewards")))
    if(info.sources.length){
      const label=countText(info.sources.length)
      const count=LeftPanel.link(label,mode==="missions"?"back":"accepted",()=>{
        mode=mode==="missions"?"recipe":"missions";draw()
      },label,"bpCount")
      count.setAttribute("aria-expanded",String(mode==="missions"))
      rewards.append(count)
    }else rewards.append(element("small","",plan.standard?tr("Default blueprint"):tr("No linked mission")))
    el.append(rewards)
    if(mode==="missions"){missions(el,info);return}
    const cap=element("div","mineCaption")
    cap.append(element("strong","",tr("CRAFTING RECIPE")),element("span","",tr("Craft time  ·  ")+duration(plan.seconds)))
    const columns=element("div","bpColumns")
    for(const text of [tr("Material"),tr("Quantity"),tr("Min. quality")])columns.append(element("span","",text))
    const list=element("div","bpCost")
    if(!info.materials.length)list.append(element("p","",tr("No ingredients recorded.")))
    el.append(cap,columns,PanelScroll.list("Materials",plan.id,list,info.materials,m=>material(m,info)))
    if(info.incomplete){
      el.append(element("div","mineNote alert",tr("Incomplete recipe · Verify in game")))
    }else if(simulation){
      const open=btn(tr("Crafting simulator"),"bpSimulate",()=>{mode="craft";draw()},tr("Simulator"))
      open.insertAdjacentHTML("afterbegin",svg("M3 6h4m4 0h10M3 12h10m4 0h4M3 18h4m4 0h10M7 4h4v4H7zM13 10h4v4h-4zM7 16h4v4H7z"))
      open.insertAdjacentHTML("beforeend",svg("m5 5 7 7-7 7m8-14 7 7-7 7"))
      el.append(open)
    }else if(!info.materials.some(m=>Mining.hasMaterial(m.name))){
      el.append(element("div","mineNote",plan.standard?tr("Default blueprint · Catalogue data"):channel+"  /  "+expected))
    }
  }
  export function refreshResources(){
    if(mode==="recipe"&&detail)draw()
  }
  export function draw(){
    const el=get("plans")
    if(el.hidden)return
    if(link&&entries){
      const choice=link
      link=undefined
      const plan="name" in choice?byName.get(titleKey(choice.name)):
        entries.find(x=>x.id===choice.id&&x.tier===choice.tier)
      if(plan){void choose(plan);return}
    }
    el.replaceChildren()
    if(!entries){
      const block=element("div","mineEmpty")
      block.append(element("p","",error||tr("Reading blueprints…")))
      if(error)block.append(element("small","mineHelp",tr("Use the gear icon for connection settings.")),
        btn(tr("Retry"),"",()=>{context="";render()}))
      el.append(block)
      void ensureIndex()
    }else if(mode==="search")search(el)
    else if(mode==="unmatched")unmatchedList(el)
    else if(!selected)browse(el)
    else{
      title(el,selected)
      if(choosing)browse(el)
      else if(!detail)el.append(element("p","",error||tr("Reading recipe…")))
      else if(mode==="craft"&&simulation)simulation.draw(el)
      else recipe(el,selected,detail)
    }
  }
}
