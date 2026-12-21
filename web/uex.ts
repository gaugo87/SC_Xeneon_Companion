// Public UEX data only. The native bridge owns the durable cache and the rate gate.
// Reconcile what is visible instead of queuing work for tabs no longer in use.
namespace Market {
  type Section="prices"|"routes"|"equipment"|"refineries"
  interface Row {
    id:number;name:string;name_full:string;slug:string;code:string;uuid:string;scu:number
    is_raw:number;is_refined:number;is_concept:number;id_parent:number;section:string;type:string
    outpost_name:string;planet_name:string;moon_name:string;value:number
    nickname:string;displayname:string;city_name:string;space_station_name:string;star_system_name:string
    terminal_name:string;id_terminal:number;price_sell:number;price_buy:number;date_modified:number
    game_version:string;scu_buy:number;scu_sell:number;id_commodity:number;commodity_name:string
    id_category:number;id_item:number;item_name:string;item_uuid:string
    destination_terminal_name:string;id_terminal_destination:number;destination_star_system_name:string
    origin_star_system_name:string;origin_terminal_name:string;distance:number;price_origin:number
    price_destination:number;scu_origin:number;scu_destination:number
  }
  type Reply={data:Row[]|null,stamp:number,expires:number,issue:""|"client"|"server"|"offline"|"empty",until:number}
  type Item=[string,string,string|null,number,number|null,string|null]
  type Catalog={ships:[string,string,string][],items:Item[]}
  type Port={kind:string,min:number,max:number,sub?:string[]|null,restricted:boolean,stock?:string}
  const E=LeftPanel.element,B=LeftPanel.btn
  const label=(s:string,cls="")=>E("span",cls,s)
  const wide=()=>get("growPanel").getAttribute("aria-expanded")==="true"
  const norm=(s:string)=>(s||"").normalize("NFD").replace(/\p{M}/gu,"").toLowerCase().replace(/[^a-z0-9]/g,"")
  const sections:Section[]=["prices","routes","equipment","refineries"]
  const headings={prices:"Prices",routes:"Routes",equipment:"Equipment",refineries:"Refineries"}
  function remember(key:string,val?:string){
    try{
      if(val!=null)localStorage.setItem("uex."+key,val)
      return localStorage.getItem("uex."+key)||""
    }catch{return ""}
  }
  let section=sections.find(s=>s===remember("section"))||"prices"
  let current="",last=remember("last"),build:string|null=null
  // Keep the seat identity for explicit selection, independent of each page's filter.
  type ShipChoice={filter:"auto"|"none"|number,requested:string}
  const equipmentShip:ShipChoice={filter:"auto",requested:""}
  const routeShip:ShipChoice={filter:"auto",requested:""}
  let catalogue:Catalog|undefined,loadingLocal=false,fitId="",ports:Port[]|undefined
  let byUUID=new Map<string,Item>()
  let badge="",source="",fromOre=false,requested="",commodity=0,sell=true,system=""
  let origin=0,target=0,cargo=0,free:number|undefined,budget:number|undefined,selected="",capacityKey=""
  let shipItems=true,category=0,grade="",family="",eqSystem="",term="",part=0
  let menu:(()=>void)|undefined
  const store=new Map<string,Reply>()
  const repeated=new Set<string>()
  let busy=false,next=0,desired=new Map<string,{kind:string,id:number}>(),tick=0
  const open=()=>!!document.getElementById("market")&&!get("market").hidden
  function redraw(){if(open())draw()}
  export function track(id:string,generation:string|null){
    if(current===id&&generation===build)return
    if(generation!==build){catalogue=undefined;fitId="";build=generation}
    current=id
    if(id&&id!==last){last=id;remember("last",last)}
    redraw()
  }
  function loadLocal(){
    if(loadingLocal||catalogue)return
    const generation=build
    loadingLocal=true
    invoke<Catalog>("uex_catalog",{ship:null}).then(result=>{
      if(build===generation)catalogue=result
    }).catch(()=>{if(build===generation)catalogue={items:[],ships:[]}})
      .finally(()=>{
        loadingLocal=false
        byUUID=new Map(catalogue?.items.map(i=>[i[0],i]))
        redraw()
      })
  }
  function fittings(ship:string){
    if(fitId===ship)return
    ports=undefined;fitId=ship
    const generation=build
    invoke<Port[]>("uex_catalog",{ship}).then(result=>{
      if(fitId===ship&&build===generation)ports=result
    }).catch(()=>{if(fitId===ship&&build===generation)ports=[]}).finally(redraw)
  }
  function read(kind:string,id=0){
    const key=kind+":"+id
    desired.set(key,{kind,id})
    return store.get(key)?.data||[]
  }
  const due=(k:string)=>{
    const reply=store.get(k)
    return !reply||(!reply.issue&&reply.expires<=Date.now())
  }
  const pause=(n:number)=>new Promise<void>(resolve=>setTimeout(resolve,n))
  async function pump(){
    if(busy||!open())return
    const key=[...desired.keys()].find(due)
    if(!key)return
    busy=true
    await pause(Math.max(0,next-Date.now()))
    const config=desired.get(key)
    if(!config||!open()){busy=false;redraw();return}
    const start=Date.now()
    try{
      const reply=await invoke<Reply>("uex",config)
      if(!reply||!Array.isArray(reply.data)&&!reply.issue)throw Error()
      if(!reply.issue)repeated.delete(key)
      if(reply.issue==="empty"&&!repeated.has(key)){
        repeated.add(key)
        window.setTimeout(()=>{
          if(!open()||!desired.has(key)||store.get(key)!==reply)return
          reply.issue="";reply.expires=0
          draw()
        },Math.max(0,reply.until-Date.now()+30))
      }
      store.set(key,reply)
      if(reply.stamp>=start||reply.issue==="offline")next=start+1100
      if(reply.issue==="client")next=reply.until+40
    }catch{
      const old=store.get(key)
      store.set(key,{data:old?.data??null,issue:"offline",stamp:old?.stamp||0,expires:0,until:0})
      next=start+1100
    }finally{busy=false;redraw()}
  }
  function retry(){
    for(const k of desired.keys()){
      const r=store.get(k)
      if(r?.issue&&Date.now()>=r.until){r.issue="";r.expires=0}
    }
    badge="";draw()
  }
  function status(){
    const node=get("marketStatus")
    const keys=[...desired.keys()]
    const issues=keys.map(k=>store.get(k)).filter((r):r is Reply=>!!r?.issue)
    const issue=issues.find(r=>r.issue==="server")||issues.find(r=>r.issue==="client")||issues[0]
    const loading=keys.some(due)
    const wait=Math.max(0,Math.ceil(((issue?.until||0)-Date.now())/1000))
    let msg=badge
    if(issue){
      msg=tr(issue.issue==="server"?"UEX rate limit reached":issue.issue==="client"?"Companion rate limit reached":issue.issue==="empty"?(section==="refineries"?"No reported yield":"UEX returned no routes"):"UEX unavailable")
      if(wait)msg+=" · "+tr("Retry in")+" "+wait+" s"
      const stamp=Math.min(...issues.filter(r=>r.data).map(r=>r.stamp))
      if(isFinite(stamp))msg+=" · "+tr("Cached")+" "+age(stamp/1000).text
    }
    node.hidden=!msg&&!loading
    node.classList.toggle("warn",!!msg)
    node.replaceChildren(label(msg||tr("Loading UEX…")))
    if(msg&&!wait)node.append(B(tr(issue?"Retry":"Close"),"uxLink",retry))
    clearTimeout(tick)
    tick=window.setTimeout(()=>{
      if(!open())return
      if(wait)status()
      else if(!menu)draw()
    },wait?1000:60000)
    return loading||!!issue
  }
  const paths={
    refineries:"M2 21V10l7 4v-4l6 4 1-11h4l2 18ZM6 18h2m3 0h2m3 0h2",
    pin:"M12 22S4 14 4 9a8 8 0 1 1 16 0c0 5-8 13-8 13ZM9 9a3 3 0 1 0 6 0 3 3 0 0 0-6 0",
    area:"M2 21h20M4 20V8l7-5v17m0-10h8v10M7 10v2m0 3v2m8-4v3",
    prices:"M3 3v18h18M7 16l5-6 4 3 6-8m-6 0h6v6",
    routes:"M5 4h6a3 3 0 0 1 0 6H5a3 3 0 0 1 0-6Zm8 10h6a3 3 0 0 1 0 6h-6a3 3 0 0 1 0-6ZM8 10v4h5m3 0v-4h-3",
    equipment:"M3 7l9-5 9 5v10l-9 5-9-5ZM3 7l9 5 9-5m-9 5v10M7 5l9 5",
    external:"M11 5H3v16h16v-8M14 3h7v7m0-7L10 14",
    ship:"M2 21 12 2l10 19-10-5Zm10-5V3",
    find:"M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 7 7",
    edit:"M3 16 16 3l5 5L8 21H3ZM13 6l5 5",
    down:"m5 9 7 7 7-7",reset:"M4 10a8 8 0 1 1 1 7M4 4v6h6"
  }
  function icon(key:keyof typeof paths){
    const s=E("i","uxIcon");s.innerHTML=svg(paths[key]);return s
  }
  function bar(...children:HTMLElement[]){
    const d=E("div","uxBar");d.append(...children);return d
  }
  function action(name:string,fn:()=>void,cls="uxLink",active?:boolean){
    const el=B(name,cls,()=>{speech=undefined;badge="";fn();draw()})
    if(active!=null){el.classList.toggle("picked",active);el.setAttribute("aria-pressed",String(active))}
    return el
  }
  function field(title:string,value:string,fn:()=>void,cls="",symbol:keyof typeof paths="down"){
    const b=action("",fn,"uxField "+cls)
    b.setAttribute("aria-label",GameText.unstyle(title+" "+value))
    const body=E("span","uxFieldText")
    if(title)body.append(E("small","",title))
    body.append(label(value))
    if(symbol==="find")b.append(icon(symbol))
    b.append(body)
    if(symbol!=="find")b.append(icon(symbol))
    return b
  }
  const body=()=>get("uxContent")
  function age(seconds:number){
    const hours=(Date.now()/1000-seconds)/3600
    if(!seconds||!isFinite(hours)||hours<0)return {text:"—",color:"unknown"}
    return {text:hours<1?"<"+ageUnit(1):hours<48?ageUnit(Math.floor(hours)):ageUnit(Math.floor(hours/24),true),
      color:hours<24?"recent":hours<120?"middle":"old"}
  }
  function ageUnit(n:number,days=false){return tr(days?"{n}d":"{n}h").replace("{n}",String(n))}
  function clock(stamp:number,short=false){
    const a=age(stamp),s=label("","uxAge "+a.color)
    s.title=stamp?new Date(stamp*1000).toLocaleString(Locale.tag()):tr("Unknown")
    s.setAttribute("aria-label",a.text)
    s.append(E("i","uxClock"),short?"":a.text)
    return s
  }
  const alpha=(a:Row,b:Row)=>a.name.localeCompare(b.name)
  function list<T>(title:string,key:string,items:T[],render:(r:T)=>HTMLElement,pitch:number){
    const ul=E("div","uxList")
    if(!items.length)ul.append(E("div","uxEmpty",tr("No results for these filters")))
    body().append(PanelScroll.list(title,key,ul,items,render,pitch))
  }
  type Choice={title:string,note?:string,aliases?:string[],symbol?:keyof typeof paths,run:()=>void}
  function choose(title:string,options:Choice[]|(()=>Choice[]),search=false,initial="",submit?:(v:string)=>void){
    let value=initial
    menu=()=>{
      const frame=body()
      const head=bar(action("← "+tr("Back"),()=>menu=undefined),label(title,"uxMenuTitle"),
        action(tr("Clear"),()=>value=""))
      if(submit)head.append(action(tr("Apply"),()=>{submit(value);menu=undefined},"uxApply"))
      frame.append(head)
      if(search)frame.append(label(value||tr("Search by name"),"uxQuery"))
      else head.lastElementChild!.remove()
      const q=norm(value),choices=typeof options==="function"?options():options
      const matches=choices.filter(o=>!q||norm(o.title+" "+(o.note||"")).includes(q)||o.aliases?.some(s=>norm(s).includes(q)))
      if(q&&typeof options==="function"){
        const rank=(o:Choice)=>norm(o.title)===q?0:o.aliases?.some(s=>norm(s)===q)?1:norm(o.title).startsWith(q)?2:3
        matches.sort((a,b)=>rank(a)-rank(b))
      }
      list("UEX",title+value,matches,o=>{
        const b=action("",()=>{menu=undefined;o.run()},"uxOption")
        if(o.symbol){b.classList.add("uxSuggestion");b.append(icon(o.symbol))}
        b.append(label(o.title),label(o.note||""));b.setAttribute("aria-label",GameText.unstyle(o.title))
        return b
      },49)
      if(search)frame.append(LeftPanel.keys(value,s=>{value=s;draw()}))
    }
  }
  function numeric(title:string,old:number|undefined,limit:number,save:(n:number)=>void,clear?:()=>void){
    let value=old?.toString()||"",replace=true
    menu=()=>{
      const keypad=E("div","uxPad")
      LeftPanel.editor(keypad,value,s=>{if(/^\d{0,12}$/.test(s)&&Number(s)<=limit){value=s;replace=false;draw()}})
      for(const key of ["1","2","3","4","5","6","7","8","9","C","0","⌫"]){
        keypad.append(action(key,()=>{
          const s=key==="C"?"":key==="⌫"?value.slice(0,-1):(replace?"":value)+key
          if(+s<=limit&&s.length<=12){value=s;replace=false}
        },"uxNumber"))
      }
      body().append(bar(action("← "+tr("Back"),()=>menu=undefined),label(title,"uxMenuTitle"),
        ...(clear?[action(tr("Unlimited"),()=>{menu=undefined;clear()},"uxApply")]:[]),
        action(tr("Apply"),()=>{if(value){menu=undefined;save(+value)}},"uxApply")),
        label((value?amount(+value):"—")+"   /   "+tr("Max")+" "+amount(limit),"uxQuery"),keypad)
    }
  }

  function findShip(vehicles:Row[]){
    const choice=section==="equipment"?equipmentShip:routeShip
    const requestedShip=choice.requested
    if(requestedShip&&vehicles.length){
      const chosen=vehicles.find(s=>[s.name,s.name_full,s.slug].some(n=>norm(n)===norm(requestedShip)))
        ||vehicles.find(s=>norm(s.name.split(" ")[0])===norm(requestedShip))
      choice.requested=""
      if(chosen)choice.filter=chosen.id
      else badge=tr("Ship not found")
    }
    const match=catalogue?.ships.find(s=>s[0].toLowerCase()===(current||last).toLowerCase())
    // Some ship entries (notably C2) have no UUID. Match the exact full name,
    // preferring the base LIVE definition over longer NPC and salvage variants.
    const auto=vehicles.find(v=>v.uuid&&v.uuid.toLowerCase()===match?.[1])
      ||(match?vehicles.find(v=>v.name_full&&norm(v.name_full)===norm(match[2])):undefined)
    const manual=typeof choice.filter==="number"
    const selectedShip=manual?vehicles.find(v=>v.id===choice.filter):choice.filter==="auto"?auto:undefined
    const uuid=selectedShip?.uuid?.toLowerCase()
    const exact=uuid?catalogue?.ships.find(s=>s[1]===uuid):undefined
    const named=selectedShip?.name_full?catalogue?.ships.find(s=>norm(s[2])===norm(selectedShip.name_full)):undefined
    const code=manual?(exact||named)?.[0]:choice.filter==="auto"?(current||last):undefined
    return {selectedShip,code,auto}
  }
  function shipControls(vehicles:Row[],equipment:boolean){
    const {selectedShip:v,auto}=findShip(vehicles)
    const choice=equipment?equipmentShip:routeShip
    const manual=typeof choice.filter==="number"
    const title=manual?"Selected ship":current?"Current ship":last?"Last ship":"No ship"
    function pick(){
      const options:Choice[]=vehicles.filter(s=>!s.is_concept).slice().sort(alpha).map(s=>({
        title:s.name_full||s.name,note:amount(s.scu)+" SCU",
        run:()=>{choice.filter=s.id;choice.requested="";part=0;selected=""}
      }))
      if(auto)options.unshift({title:tr(current?"Current ship":"Last ship"),note:auto.name,run:()=>{
        choice.filter="auto";choice.requested="";part=0;selected=""
      }})
      options.unshift({title:tr(equipment?"All ships":"No ship"),run:()=>{choice.filter="none";choice.requested="";part=0;selected=""}})
      choose(tr("Choose ship"),options,true)
    }
    const ship=action("",()=>{
      if(!v){pick();return}
      if(equipment)choice.filter="none"
      else pick()
      selected="";part=0
    },"uxShip",!!v)
    const caption=E("span","uxFieldText")
    if(v)caption.append(E("small","",tr(title)),label(v.name))
    else caption.append(label(tr(equipment?"All ships":"No ship")))
    ship.append(icon("ship"),caption,label(v?"✓":""))
    const chooser=action(tr("Choose ship"),pick)
    chooser.append(icon("down"))
    return [ship,chooser]
  }

  function tableHeader(grid:string,labels:string[]){
    const line=E("div","uxHeader "+grid)
    for(const text of labels)line.append(label(tr(text)))
    body().append(line)
  }
  function group(options:string[],active:string,pick:(v:string)=>void){
    const div=bar(...options.map(s=>action(tr(s),()=>pick(s),"uxChoice",s===active)))
    div.className="uxGroup";return div
  }
  const systems=["All","Nyx","Pyro","Stanton"]
  const base=(name:string)=>name.replace(/\s*\((ore|raw)\)$/i,"").trim()
  function placeName(name:string){
    return (name||"").replace(/^(Admin|Refinery Ore Sales) - /,"")
      .replace(/^TDD - Trade and Development Division - (?:.* - )?/,"")
      .replace(/^CBD - Central Business District - /,"CBD · ")
      .replace(/ \((Stanton|Nyx|Pyro)\)$/,"")
  }
  type Place={title:string,system:string,ids:number[],aliases:string[],raw:boolean,regular:boolean}
  let station:Place|undefined,terminalBuys=true
  function locations(){
    const terminals=read("terminals").filter(t=>
      (t.type==="commodity"||t.type==="commodity_raw")&&(!system||t.star_system_name===system))
    const areas=new Map<string,Place>()
    const singles:Place[]=[]
    for(const t of terminals){
      const raw=t.type==="commodity_raw",sys=t.star_system_name||""
      const title=t.name.replace("TDD - Trade and Development Division - ","TDD · ")
      const aliases=[t.name,t.nickname,t.displayname,t.city_name,t.space_station_name,t.outpost_name,t.planet_name,t.moon_name].filter(Boolean)
      singles.push({title,system:sys,aliases,ids:[t.id],raw,regular:!raw})
      const name=t.city_name||t.space_station_name||t.outpost_name||t.displayname
      if(!name)continue
      const key=sys+"|"+norm(name)
      const area=areas.get(key)||{title:name,system:sys,ids:[],aliases:[name,t.displayname].filter(Boolean),raw:false,regular:false} as Place
      area.ids.push(t.id)
      area.raw ||= raw;area.regular ||= !raw
      areas.set(key,area)
    }
    const byName=(a:Place,b:Place)=>a.title.localeCompare(b.title)
    return [...[...areas.values()].filter(a=>a.ids.length>1).sort(byName),...singles.sort(byName)]
  }
  function visit(place:Place){
    station=place;terminalBuys=sell;requested=""
    PanelScroll.forget("Terminal buys","Terminal sells")
  }
  function pickMarket(initial=""){
    choose(tr("Resource or location"),()=>{
      const places:Choice[]=locations().map(p=>({
        title:p.title,aliases:p.aliases,symbol:p.ids.length>1?"area":"pin",
        note:[p.ids.length>1?p.ids.length+" "+tr("terminals"):tr("Terminal"),p.system].filter(Boolean).join(" · "),
        run:()=>visit(p)
      }))
      const goods:Choice[]=read("commodities").slice().sort(alpha).map(g=>({
        title:g.name,note:g.code||tr("Commodity"),symbol:"equipment",aliases:base(g.name)==="Gold"?["Or"]:[],
        run:()=>{station=undefined;commodity=g.id;requested=""}
      }))
      return [...goods,...places]
    },true,initial)
  }
  function terminalView(place:Place){
    const multi=place.ids.length>1
    const terminalMap=new Map(read("terminals").map(t=>[t.id,t]))
    const focus=field("",place.title,()=>pickMarket(),"uxSearch","find")
    focus.append(E("small","",place.system))
    const back=action("← "+tr("Back"),()=>station=undefined)
    const switches=group(["Terminal buys","Terminal sells"],terminalBuys?"Terminal buys":"Terminal sells",s=>terminalBuys=s==="Terminal buys")
    const direction=bar(switches)
    direction.classList.add("uxTrade")
    body().append(bar(back,focus),direction)
    const quotes=new Map<string,Row>()
    const merge=(rows:Row[])=>{
      for(const row of rows){
        if(!place.ids.includes(row.id_terminal))continue
        const key=row.id_terminal+"|"+row.id_commodity
        const old=quotes.get(key)
        if(!old||row.date_modified>=old.date_modified)quotes.set(key,row)
      }
    }
    if(place.regular)merge(read("commodities_prices_all"))
    if(place.raw)merge(read("commodities_raw_prices_all"))
    // Keep a newer individual quote when arriving from the price comparison.
    for(const [key,reply] of store){
      if(key.startsWith("ore:")||key.startsWith("prices:"))merge(reply.data||[])
    }
    const rate=(p:Row)=>terminalBuys?p.price_sell:p.price_buy
    const offers=[...quotes.values()].filter(p=>rate(p)>0).sort((a,b)=>
      (a.commodity_name||"").localeCompare(b.commodity_name||"")||
      (terminalBuys?-1:1)*(rate(a)-rate(b))||b.date_modified-a.date_modified)
    summary={location:place.title,terminalBuys,count:offers.length,examples:offers.slice(0,4).map(p=>({
      name:p.commodity_name,price_per_scu:rate(p),scu:terminalBuys?p.scu_sell:p.scu_buy,age:age(p.date_modified).text
    }))}
    const split=wide()&&multi,grid="uxStock"+(split?" uxSplit":"")
    tableHeader(grid,["Commodity",...(split?["Terminal"]:[]),terminalBuys?"Demand · SCU":"Stock · SCU","aUEC / SCU","Age"])
    list(terminalBuys?"Terminal buys":"Terminal sells",place.ids.join("|"),offers,p=>{
      const title=p.commodity_name||read("commodities").find(g=>g.id===p.id_commodity)?.name||"—"
      const terminal=terminalMap.get(p.id_terminal)
      const name=terminal?.nickname||terminal?.name||p.terminal_name||"—"
      const row=E("div","uxLine "+grid),item=E("span","uxFieldText")
      item.append(E("strong","",title))
      if(multi&&!split)item.append(label(name,"uxVenue"))
      row.append(item)
      if(split)row.append(label(name,"uxVenue"))
      const qty=terminalBuys?p.scu_sell:p.scu_buy
      row.append(label(qty==null?"—":amount(qty),qty===0?"uncertain":""),label(amount(rate(p)),"uxMoney"),clock(p.date_modified))
      row.title=GameText.unstyle(title+" · "+name)
      return row
    },55)
    set("uxCount",amount(offers.length)+" "+tr("offers"))
  }
  function prices(){
    if(station){terminalView(station);return}
    const goods=read("commodities")
    if(requested&&goods.length){
      const q=norm(requested)==="or"?"gold":norm(requested)
      const matches=goods.filter(g=>norm(base(g.name))===norm(base(requested)))
      const match=fromOre||/\((ore|raw)\)$/i.test(requested)?matches.find(g=>g.is_raw)||matches[0]:
        goods.find(g=>norm(g.name)===q)||matches[0]||goods.find(g=>norm(g.code)===q)
      if(match){commodity=match.id;requested=""}
      else{
        const places=locations()
        const exact=places.filter(p=>[p.title,...p.aliases].some(alias=>norm(alias)===q))
        const place=exact.find(p=>p.ids.length>1)||exact.find(p=>norm(p.title)===q)|| (exact.length===1?exact[0]:undefined)
        if(place){visit(place);terminalView(place);return}
        if(places.length){const value=requested;requested="";pickMarket(value);menu?.();get("uxCount").parentElement!.hidden=true;return}
      }
    }
    const good=goods.find(g=>g.id===commodity)
    const search=field("",good?base(good.name):requested||tr("Resource or location"),()=>pickMarket(),"uxSearch","find")
    if(good)search.append(E("small","",good.code||""))
    const line=bar(search)
    if(good){
      source=good.slug
      const versions=goods.filter(g=>norm(base(g.name))===norm(base(good.name))||
        (g.is_raw!==good.is_raw&&(g.id===good.id_parent||g.id_parent===good.id)))
      const raw=versions.find(g=>g.is_raw),refined=versions.find(g=>!g.is_raw)
      if(raw&&refined)line.append(group(["Raw","Refined"],good.is_raw?"Raw":"Refined",s=>commodity=s==="Raw"?raw.id:refined.id))
    }
    const mode=group(["Sell","Buy"],sell?"Sell":"Buy",v=>sell=v==="Sell")
    const filters=bar(mode,group(systems,system||"All",s=>system=s==="All"?"":s))
    filters.classList.add("uxFilters")
    body().append(line,filters)
    if(!good){
      if(goods.length)body().append(E("div","uxHint",tr("Search for a resource, city, station or terminal.")))
      return
    }
    const rate=(p:Row)=>sell?p.price_sell:p.price_buy
    const raw=!!good.is_raw&&/\((ore|raw)\)$/i.test(good.name)
    const rows=read(raw?"ore":"prices",good.id)
    const offers=rows.filter(p=>rate(p)>0&&(!system||system===p.star_system_name))
      .sort((a,b)=>(sell?-1:1)*(rate(a)-rate(b))||b.date_modified-a.date_modified)
    summary={resource:good.name,sell,system,count:offers.length,top:offers.slice(0,4).map(p=>({
      name:p.terminal_name,system:p.star_system_name,price_per_scu:rate(p),scu:sell?p.scu_sell:p.scu_buy,age:age(p.date_modified).text
    }))}
    const headers=["Location","System","Patch",...(wide()?[sell?"Demand · SCU":"Stock · SCU"]:[]),"aUEC / SCU "+(sell?"↓":"↑"),"Age"]
    tableHeader("uxPrice",headers)
    list("Prices",[good.id,sell,system].join("|"),offers,p=>{
      const row=action("",()=>visit({title:p.terminal_name.replace("TDD - Trade and Development Division - ","TDD · "),
        system:p.star_system_name,ids:[p.id_terminal],aliases:[],raw,regular:!raw}),"uxPrice uxLine")
      row.setAttribute("aria-label",GameText.unstyle(placeName(p.terminal_name)))
      row.disabled=!p.id_terminal
      row.title=GameText.unstyle(p.terminal_name)
      row.append(E("strong","",placeName(p.terminal_name)),label(p.star_system_name),label(p.game_version||"—"))
      if(wide())row.append(label(amount(sell?p.scu_sell:p.scu_buy)))
      row.append(label(amount(rate(p)),"uxMoney"),clock(p.date_modified))
      return row
    },55)
    set("uxCount",amount(offers.length)+" "+tr("locations"))
  }

  interface Trip {r:Row,qty:number,cost:number,gross:number,buy:number,sale:number}
  let resource=""
  const mineral=(s:string)=>norm(base(s||"").replace(/^Raw /i,"")).replace(/^aluminium$/,"aluminum")
  function refineries(){
    const data=read("refineries_yields").filter(t=>t.commodity_name)
    const names=[...new Set(data.map(t=>base(t.commodity_name)))].sort()
    if(!resource&&names.length)resource=names[0]
    const chooseOre=()=>choose(tr("Commodity"),names.map(name=>({title:name,run:()=>{resource=name}})),true)
    const rows=data.filter(t=>mineral(t.commodity_name)===mineral(resource))
    const stationName=(t:Row)=>t.space_station_name||t.city_name||t.outpost_name||placeName(t.terminal_name)||"—"
    const value=(t:Row)=>valid(t.value)?t.value:-Infinity
    rows.sort((a,b)=>value(b)-value(a)||stationName(a).localeCompare(stationName(b)))
    body().append(bar(field(tr("Commodity"),resource||"—",chooseOre,"","find"),label("UEX · "+tr("Yield bonus"),"uxYieldTitle")))
    tableHeader("uxYield",["Refineries","System","Yield bonus","Age"])
    summary={mineral:resource,count:rows.length,refineries:rows.slice(0,5).map(t=>({station:stationName(t),bonus:valid(t.value)?t.value:null}))}
    get("uxCount").textContent="UEX · "+rows.length
    if(!rows.length&&data.length){body().append(E("div","uxHint",tr("No reported yield")));return}
    list("Refineries",resource,rows,t=>{
      const el=E("div","uxYield")
      el.append(label(stationName(t)),label(t.star_system_name||"—"),label(valid(t.value)?(t.value>0?"+":"")+amount(t.value)+" %":"—",t.value>0?"gain":t.value<0?"loss":""),clock(t.date_modified))
      return el
    },48)
  }
  // Persist one reported LIVE hierarchy, independently of manual route choices.
  type OriginHint={system:string,names:string[]}
  let hint:OriginHint={system:"",names:[]},manual=false
  try{
    const h=JSON.parse(remember("place"))
    if(typeof h?.system==="string"&&Array.isArray(h.names)&&h.names.every((x:unknown)=>typeof x==="string"))hint=h
  }catch{}
  export function trackPlace(v:Snapshot){
    if(!v.ready||v.demo_mode||v.channel!=="LIVE")return
    const nodes=v.frame?.actor?.state?.location?.hierarchy??[]
    const sun=systems.slice(1).find(s=>nodes.some(n=>[norm(s),norm(s)+"system"].includes(norm(n.display_name))||norm(n.id||"").endsWith(norm(s)+"solarsystem")))
    if(!sun)return
    const names=nodes.map(h=>h.display_name).filter(n=>n&&![norm(sun),norm(sun)+"system"].includes(norm(n))).reverse()
    if(hint.system===sun&&names.every((n,i)=>n===hint.names[hint.names.length-names.length+i]))return
    hint={system:sun,names}
    remember("place",JSON.stringify(hint))
    if(section==="routes"&&!menu&&!manual)redraw()
  }
  function localTerminals(places:Row[]){
    const last=Mining.lastLivePlace()
    for(const place of hint.names.length||!last?hint.names:[last]){
      const found=places.filter(t=>(!hint.system||!t.star_system_name||norm(t.star_system_name)===norm(hint.system))&&
        [t.space_station_name,t.city_name,t.outpost_name,t.nickname,t.displayname,placeName(t.name)].some(n=>n&&norm(n)===norm(place)))
      if(found.length)return {place,found}
    }
    return {place:"",found:[] as Row[]}
  }
  function routes(){
    const vehicles=read("vehicles"),places=read("terminals").filter(t=>t.type==="commodity").sort(alpha)
    const {selectedShip:v}=findShip(vehicles)
    const capacity=v?.scu
    const id=String(v?.id??"")
    if(capacityKey!==id){capacityKey=id;free=capacity;selected=""}
    if(requestedFree!=null&&vehicles.length){
      free=Math.min(requestedFree,capacity??999999);requestedFree=undefined
    }
    const setBudget=(n?:number)=>{budget=n;selected=""}
    const shipbar=bar(...shipControls(vehicles,false),
      field(tr("Free SCU"),amount(free)+(capacity!=null?" / "+amount(capacity):""),
        ()=>numeric(tr("Free SCU"),free,capacity??999999,n=>{free=n;selected=""}),"","edit"),
      field(tr("Budget")+" · aUEC",budget==null?tr("Unlimited"):amount(budget),
        ()=>numeric(tr("Budget")+" · aUEC",budget,999999999999,setBudget,()=>setBudget()),"","edit"))
    shipbar.classList.add("uxShipBar")
    const {place,found}=localTerminals(places)
    if(!manual&&!pendingRoute&&places.length){
      const id=found.length===1?found[0].id:0
      if(id!==origin){origin=id;target=cargo=0;selected=""}
    }
    if(pendingRoute&&places.length){
      manual=true
      const p=pendingRoute;pendingRoute=undefined
      const terminal=(q:string)=>places.find(t=>norm(t.name)===norm(q))||places.find(t=>[placeName(t.name),t.nickname,t.displayname].some(s=>norm(s)===norm(q)))
      origin=terminal(p.query)?.id||0
      target=p.to?terminal(p.to)?.id||0:0
      if(!origin||p.to&&!target){origin=0;badge=tr("Terminal not found")}
    }
    const from=places.find(t=>t.id===origin)
    const quotes=from?read("routes",origin):[]
    const destinations=new Map(quotes.map(r=>[r.id_terminal_destination,r.destination_terminal_name]))
    const goods=new Map(quotes.map(r=>[r.id_commodity,r.commodity_name]))
    function selectOrigin(){
      const options:Choice[]=[...found,...places.filter(t=>!found.includes(t))].map(t=>({title:t.name,note:found.includes(t)?tr("Last known area")+" · "+place:t.star_system_name,run:()=>{
        manual=true;origin=t.id;target=cargo=0;selected=""
      }}))
      if(manual&&place)options.unshift({title:tr("Last known area")+" · "+place,run:()=>{manual=false}})
      choose(tr("From"),options,true)
    }
    function selectDestination(){
      const choices=[...destinations].map(([id,title])=>({title,note:quotes.find(r=>r.id_terminal_destination===id)?.destination_star_system_name,
        run:()=>{target=id;selected=""}})).sort((a,b)=>a.title.localeCompare(b.title))
      choose(tr("To"),[{title:tr("Anywhere"),run:()=>{target=0;selected=""}},...choices],true)
    }
    function pickCargo(){
      const choices=[...goods].map(([id,title])=>({title,run:()=>{cargo=id;selected=""}})).sort((a,b)=>a.title.localeCompare(b.title))
      choose(tr("Commodity"),[{title:tr("All"),run:()=>{cargo=0;selected=""}},...choices],true)
    }
    const flip=action("⇄",()=>{manual=true;const t=origin;origin=target;target=t;selected=""})
    flip.disabled=!places.some(p=>p.id===target);flip.setAttribute("aria-label",tr("Reverse route"))
    const filters=bar(field(tr("From")+(!manual&&place?" · "+tr("Last known area"):""),from?.name||(!manual&&place)||tr("Choose origin"),selectOrigin),flip,
      field(tr("To"),destinations.get(target)||places.find(t=>t.id===target)?.name||tr("Anywhere"),selectDestination),
      field(tr("Commodity"),goods.get(cargo)||tr("All"),pickCargo))
    if(wide())filters.append(action("↺ "+tr("Reset filters"),()=>{target=cargo=0;selected=""}))
    body().append(shipbar,filters)
    if(!from||!free||budget===0){
      body().append(E("div","uxHint",tr(!from?"Choose a departure terminal.":!free?"Set available cargo space in SCU.":"Set your trading budget.")))
      return
    }
    const dates=new Map<string,Row>()
    if(quotes.length){
      const add=(p:Row)=>dates.set(p.id_terminal+"-"+p.id_commodity,p)
      read("commodities_prices_all").forEach(add)
      if(quotes.some(r=>/\((ore|raw)\)$/i.test(r.commodity_name)))read("commodities_raw_prices_all").forEach(add)
    }
    const trips:Trip[]=[]
    for(const r of quotes){
      if(target&&target!==r.id_terminal_destination||cargo&&cargo!==r.id_commodity)continue
      if(!(r.price_origin>0&&r.price_destination>r.price_origin))continue
      const affordable=budget==null?Infinity:budget/r.price_origin
      const qty=Math.floor(Math.min(free,affordable,r.scu_origin,r.scu_destination))
      if(!(qty>0))continue
      const a=dates.get(origin+"-"+r.id_commodity),b=dates.get(r.id_terminal_destination+"-"+r.id_commodity)
      trips.push({r,qty,cost:qty*r.price_origin,gross:qty*(r.price_destination-r.price_origin),
        buy:a?.price_buy===r.price_origin?a.date_modified:0,sale:b?.price_sell===r.price_destination?b.date_modified:0})
    }
    trips.sort((a,b)=>b.gross-a.gross||a.r.distance-b.r.distance)
    summary={count:trips.length,top:trips.slice(0,3).map(({r,qty,gross,buy,sale})=>({
      from:r.origin_terminal_name,to:r.destination_terminal_name,cargo:r.commodity_name,scu:qty,gross_auec:gross,
      purchase_age:age(buy).text,sale_age:age(sale).text
    }))}
    const chosen=trips.find(t=>t.r.code===selected)
    set("uxCount",tr("Gross · Fuel and fees excluded"))
    if(chosen){
      const {r,qty,cost,gross,buy,sale}=chosen
      source=r.code
      const intro=E("div","uxIntro")
      intro.append(action("← "+tr("All routes"),()=>selected=""),E("strong","",placeName(r.origin_terminal_name)+"  →  "+placeName(r.destination_terminal_name)),
        bar(label(r.origin_star_system_name+" → "+r.destination_star_system_name+"  ·  "+amount(r.distance)+" Gm  ·"),label(r.commodity_name,"uxCargo")))
      const detail=E("div","uxDetail")
      detail.append(intro,bar(label(tr("Buy")+" · "+placeName(r.origin_terminal_name)),label(amount(r.price_origin)+" / SCU"),clock(buy),label(amount(cost)+" aUEC")),
        bar(label(tr("Sell")+" · "+placeName(r.destination_terminal_name)),label(amount(r.price_destination)+" / SCU"),clock(sale),label(amount(qty*r.price_destination)+" aUEC")),
        bar(label(tr("Cargo")),label(qty+" / "+free+" SCU"),label(budget==null?tr("Unlimited budget"):amount(budget-cost)+" aUEC "+tr("left"))),
        bar(label(tr("Est. gross profit")),label("+"+amount(gross)+" aUEC","uxGross")))
      const limit=qty===free?"Cargo full":budget!=null&&(qty+1)*r.price_origin>budget?"Budget limit":"Supply or demand limit"
      detail.append(label(tr(limit)+" · "+(free-qty)+" SCU "+tr("unused"),"uxReason"))
      body().append(detail)
      return
    }
    tableHeader("uxRoute",wide()?["Destination","System","Cargo","SCU","Buy / SCU","Sell / SCU","Cost","Gm","Gross ↓"]:["Destination","Cargo","SCU","Gross ↓"])
    list("Routes",[origin,target,cargo,free,budget].join("|"),trips,({r,qty,cost,gross,buy,sale})=>{
      const row=action("",()=>selected=r.code,"uxLine uxRoute")
      const where=label(placeName(r.destination_terminal_name))
      if(!wide())where.append(E("small","",r.destination_star_system_name+" · "+amount(r.distance)+" Gm"))
      row.append(where)
      if(wide())row.append(label(r.destination_star_system_name))
      row.append(label(r.commodity_name,"uxCargo"),label(String(qty)))
      if(wide()){
        const a=label(amount(r.price_origin)),b=label(amount(r.price_destination))
        a.append(clock(buy,true));b.append(clock(sale,true))
        row.append(a,b,label(amount(cost)),label(amount(r.distance)))
      }
      row.append(label("+"+amount(gross),"uxGross"))
      return row
    },wide()?49:59)
    if(trips.length)source=trips[0].r.code
    set("uxCount",amount(trips.length)+" "+tr("routes · Gross aUEC"))
  }

  const families:Record<string,string>={Civ:"Civilian",Mil:"Military",Ind:"Industrial",Sth:"Stealth",Cmp:"Competition"}
  function shipCategory(c:Row){
    return ["Systems","Vehicle Weapons","Propulsion","Avionics","Module","Liveries","Vehicles"].includes(c.section)
      ||[25,26,27,29,30,31,67,109,110].includes(c.id)
  }
  function fit(item:Item){
    const [uuid,kind,sub,size]=item
    const relevant=ports?.filter(p=>p.kind===kind&&size>=p.min&&size<=p.max&&(!p.sub?.length||!!sub&&p.sub.includes(sub)))||[]
    if(relevant.some(p=>!p.restricted))return "Verified"
    if(relevant.some(p=>p.stock===uuid))return "Stock"
    return relevant.length?"Unverified":""
  }
  function resetEquipment(){
    category=0;part=0;term=family=grade=eqSystem=requestedCategory="";showShops=false
  }
  function equipment(){
    const vehicles=shipItems?read("vehicles"):[]
    const categories=read("categories").filter(c=>shipCategory(c)===shipItems).sort(alpha)
    if(requestedCategory&&categories.length){
      const ids:Record<string,number>={shield:23,shields:23,bouclier:23,boucliers:23,powerplant:21,cooler:19,quantumdrive:22}
      const exact=categories.find(c=>[norm(c.name),norm(tr(c.name)),String(c.id)].includes(requestedCategory))
      category=exact?.id||ids[requestedCategory]||-1
      requestedCategory=""
      if(category===-1)badge=tr("Category not found")
    }
    const active=new Set(categories.filter(c=>!category||category===c.id).map(c=>c.id))
    const terminals=new Map(read("terminals").map(t=>[t.id,t]))
    const shops=read("items_prices_all")
    const {selectedShip:v,code}=findShip(vehicles)
    const mine=shipItems&&!!v
    if(mine&&code)fittings(code)
    const top=bar(group(["Player","Ship"],shipItems?"Ship":"Player",s=>{shipItems=s==="Ship";resetEquipment()}))
    if(shipItems)top.append(...shipControls(vehicles,true))
    body().append(top)
    function choices(title:string,values:string[],onSelect:(s:string)=>void){
      choose(tr(title),["",...values].map(s=>({title:tr(s||"All"),run:()=>{onSelect(s);part=0}})))
    }
    const visible=(p:Row)=>{
      if(!(p.price_buy>0)||!active.has(p.id_category)||!p.item_name)return false
      if(eqSystem&&eqSystem!==terminals.get(p.id_terminal)?.star_system_name)return false
      const item=byUUID.get(p.item_uuid?.toLowerCase())
      if(family&&family!==families[item?.[5]?.split("/")[0]||""])return false
      if(grade&&(!item?.[4]||grade!=="ABCD"[item[4]-1]))return false
      return !mine||!!item&&!!fit(item)
    }
    const names=new Map<number,string>()
    for(const p of shops)if(visible(p))names.set(p.id_item,p.item_name)
    const search=field("",term||tr("Equipment name"),()=>{
      const options=[...names].map(([id,title])=>({title,run:()=>{term=title;part=id}}))
        .sort((a,b)=>a.title.localeCompare(b.title))
      choose(tr("Equipment name"),options,true,term,s=>{term=s;part=0})
    },"uxName","find")
    search.disabled=!shops.length||!categories.length||mine&&!ports
    const type=field("",tr(categories.find(c=>c.id===category)?.name||"All categories"),()=>{
      const types=[{id:0,name:"All categories",section:""},...categories]
      choose(tr("Category"),types.map(c=>({title:tr(c.name),note:tr(c.section),run:()=>{category=c.id;part=0}})),true)
    })
    type.disabled=!categories.length
    const loc=field("",eqSystem||tr("All systems"),()=>choices("System",systems.slice(1),s=>eqSystem=s),"uxSystem")
    const reset=action(tr("Reset filters"),()=>{resetEquipment();equipmentShip.filter="none";equipmentShip.requested=""})
    reset.prepend(icon("reset"))
    const middle=bar(search,type,loc)
    body().append(middle)
    if(shipItems){
      const a=field(tr("Class"),tr(family||"All"),()=>choices("Class",Object.values(families),s=>family=s),"inlineField")
      const b=field(tr("Grade"),tr(grade||"All"),()=>choices("Grade",["A","B","C","D"],s=>grade=s),"inlineField")
      if(wide())middle.append(a,b,reset)
      else body().append(bar(a,b,reset))
    }else middle.append(reset)
    if(mine&&(!code||!ports?.length)){
      body().append(E("div","uxHint",tr(code&&!ports?"Reading ship slots…":"No slot data for this ship. Choose All ships to browse.")))
      return
    }
    const needle=norm(term)
    if(showShops&&shops.length&&categories.length&&catalogue&&!equipmentShip.requested){
      const matches=[...names].filter(([,s])=>norm(s).includes(needle))
      if(matches.length===1){part=matches[0][0];showShops=false}
    }
    type Offer={p:Row,system:string,info:string,place:string,match:string}
    const best=new Map<number,Offer>(),detail:Offer[]=[]
    for(const p of shops){
      if(!names.has(p.id_item)||!(p.price_buy>0)||!active.has(p.id_category)||(part&&part!==p.id_item)||needle&&!norm(p.item_name).includes(needle))continue
      const t=terminals.get(p.id_terminal),sys=t?.star_system_name||"—"
      if(eqSystem&&eqSystem!==sys)continue
      const item=byUUID.get(p.item_uuid?.toLowerCase())
      const rank=item?.[4]?"ABCD"[item[4]-1]:""
      const cls=families[item?.[5]?.split("/")[0]||""]
      if(grade&&grade!==rank||family&&cls!==family)continue
      const match=mine&&item?fit(item):""
      if(mine&&!match)continue
      const info=item?["S"+item[3],cls&&tr(cls),rank,match&&match!=="Verified"?tr(match):""].filter(Boolean).join(" · "):
        tr(categories.find(c=>c.id===p.id_category)?.name||"")
      const place=t?.name||p.terminal_name||"—"
      const offer={p,system:sys,info,place,match}
      if(part)detail.push(offer)
      const prev=best.get(p.id_item)
      if(!prev||prev.p.price_buy>p.price_buy)best.set(p.id_item,offer)
    }
    const offers=(part?detail:[...best.values()]).sort((a,b)=>Number(a.match==="Unverified")-Number(b.match==="Unverified")||a.p.price_buy-b.p.price_buy)
    summary={count:offers.length,top:offers.slice(0,4).map(({p,info,system,place,match})=>({
      item:p.item_name,info,system,place,match,price:p.price_buy,age:age(p.date_modified).text
    }))}
    const head=E("div","uxHeader uxEqHead")
    head.dataset.results=String(offers.length)
    head.append(part?action("← "+tr("All items"),()=>{part=0;term=""}):label(tr(shipItems?"Components":"Equipment")),
      label(tr(part?"Shops":"Best price")),label(tr("Buy")+" · aUEC ↑"))
    body().append(head)
    const first=offers[0]?.p
    if(part&&first){
      const detail=read("items",first.id_category).find(i=>i.id===part||i.uuid===first.item_uuid)
      source=detail?.slug||""
    }
    list(part?"Shops":"Equipment",[mine,code,category,shipItems,term,family,grade,eqSystem,part].join("|"),offers,({p,info,place,system,match})=>{
      const row=action("",()=>part=part?0:p.id_item,"uxLine uxEquip")
      const description=label(info,match==="Unverified"?"uncertain":"uxInfo")
      row.append(E("strong","",p.item_name),description,label(place,"uxShop"),label(system,"uxSys"),
        label(amount(p.price_buy),"uxMoney"),clock(p.date_modified))
      row.title=GameText.unstyle([p.item_name,info,place,system].join(" · "))
      return row
    },wide()?49:60)
    set("uxCount",amount(offers.length)+" "+tr(part?"shops":"items"))
    if(!catalogue?.items.length&&shipItems&&catalogue)set("uxCount",tr("LIVE catalogue unavailable"))
  }
  export function filterContext(){
    if(!open()||menu||speech?.pending)return
    if(section==="prices"&&!station&&commodity)return {view:"prices",system:system||"All"}
    if(section==="equipment")return {view:"equipment",system:eqSystem||"All"}
  }
  export function filterSystem(value:string){
    const active=filterContext()
    const name=systems.find(s=>norm(s)===norm(value))
    if(!active||!name)return {shown:false}
    const next=name==="All"?"":name
    if(active.view==="prices")system=next
    else eqSystem=next
    badge=""
    draw()
    const result=summary as {count?:number}|undefined
    const checked=filterContext()
    const shown=checked?.view===active.view&&checked.system===name&&result?.count!=null
    return {shown,system:name,unchanged:name===active.system,empty:shown&&result?.count===0}
  }
  export function fromMining(name:string,yields=false){
    speech=undefined
    station=undefined;commodity=0;requested=name;fromOre=true;system="";sell=true
    resource=name;badge="";section=yields?"refineries":"prices";menu=undefined;LeftPanel.show("market")
  }
  export type Navigation={system?:string,category?:string,grade?:string,family?:string,shops?:boolean,op?:string,query:string,to:string,ship:string,buy:boolean,budget:number|null,scu:number|null}
  let requestedCategory="",showShops=false
  let requestedFree:number|undefined
  type SpokenLookup={pending:boolean,choices?:string[]}
  let speech:SpokenLookup|undefined
  // Use only the datasets that the active page requests, through the same cache and rate gate.
  function resolveSpoken(){
    if(!speech?.pending)return true
    let result:Vocabulary.Match|undefined
    if(section==="prices"){
      const goods=read("commodities")
      if(!store.has("commodities:0"))return false
      const suffix=requested.match(/\s*\((?:ore|raw)\)$/i)?.[0]||""
      const name=base(requested)
      if(norm(name)!=="or"&&!goods.some(g=>norm(g.code)===norm(name)||norm(base(g.name))===norm(name))){
        const names=goods.map(g=>base(g.name))
        if(!suffix&&!/^(thorite|totorite)$/.test(norm(name))){
          const places=locations()
          if(!store.has("terminals:0"))return false
          for(const p of places)names.push(p.title,...p.aliases)
        }
        result=Vocabulary.match(name,names,true)
        requested=result.value+suffix
      }
    }else if(section==="routes"&&pendingRoute){
      const terminals=read("terminals")
      if(!store.has("terminals:0"))return false
      const names=terminals.filter(t=>t.type==="commodity").flatMap(t=>[t.name,placeName(t.name),t.nickname,t.displayname])
      result=Vocabulary.match(pendingRoute.query,names)
      pendingRoute.query=result.value
      if(!result.choices&&pendingRoute.to){
        result=Vocabulary.match(pendingRoute.to,names)
        pendingRoute.to=result.value
      }
    }else if(section==="equipment"){
      const items=read("items_prices_all")
      if(!store.has("items_prices_all:0"))return false
      result=Vocabulary.match(term,new Set(items.map(i=>i.item_name)))
      term=result.value
    }
    speech.pending=false
    speech.choices=result?.choices
    if(speech.choices){
      badge=speech.choices.join(" / ")+" ?"
      pendingRoute=undefined
      requested=""
    }
    return true
  }
  export async function spokenSearch(kind:string,opt:Navigation){
    const lookup:SpokenLookup={pending:!!opt.query}
    navigate(kind,opt,lookup)
    for(let i=0;i<60&&lookup.pending&&speech===lookup;i++)await pause(80)
    if(speech!==lookup||lookup.pending)return {shown:false}
    if(lookup.choices)return {shown:false,choices:lookup.choices}
    if(badge===tr("Terminal not found")||badge===tr("Ship not found"))return {shown:false}
    return {shown:true}
  }
  export function navigate(kind:string,opt:Navigation,lookup?:SpokenLookup){
    speech=lookup
    const {query,to}=opt
    const sys=systems.slice(1).find(s=>norm(s)===norm(opt.system||""))||""
    // An API search only applies a ship when this particular request names one.
    if(kind==="equipment"||kind==="routes"){
      const choice=kind==="equipment"?equipmentShip:routeShip
      choice.filter="none";choice.requested=opt.ship?.trim()||""
      badge=""
    }
    if(kind==="routes"){
      budget=opt.budget??undefined
      requestedFree=opt.scu??undefined
      capacityKey="";free=undefined;selected=""
    }
    if(kind==="equipment"&&opt.ship)shipItems=true
    if(kind==="routes")pendingRoute=undefined
    if(kind==="prices"||kind==="uex")sell=!opt.buy
    section=sections.find(s=>s===kind)||"prices"
    menu=undefined;fromOre=false
    if(section==="prices"){station=undefined;commodity=0;requested=query||"";system=sys;badge=""}
    if(section==="equipment"){
      resetEquipment();term=query||"";eqSystem=sys;badge=""
      requestedCategory=norm(opt.category||"");showShops=!!opt.shops
      family=Object.values(families).find(f=>[norm(f),norm(tr(f))].includes(norm(opt.family||"")))||""
      grade=(opt.grade||"").toUpperCase()
      if(family||grade||requestedCategory)shipItems=true
    }
    if(section==="routes"){
      manual=!!query
      origin=target=cargo=0;selected=""
      if(query){
        const anywhere=["","any","all","anywhere","alldestinations","partout","tous","toutes","toutesdestinations","touteslesdestinations","nimporteou"]
        pendingRoute={query,to:anywhere.includes(norm(to))?"":to}
      }
    }
    LeftPanel.show("market")
  }
  let pendingRoute:{query:string,to:string}|undefined
  export function leave(){speech=undefined;clearTimeout(tick);desired.clear();menu=undefined;badge=""}
  // A bounded summary of the actual displayed results. Never send the full catalogue.
  let summary:object|undefined
  export async function displayed(){
    const selectedSection=section
    for(let i=0;i<60&&open()&&section===selectedSection;i++){
      if(![...desired.keys()].some(due)&&!loadingLocal)break
      await pause(100)
    }
    if(!open()||section!==selectedSection||menu)return {status:"Selection changed or ambiguous"}
    const status=get("marketStatus")
    return {section,status:status.hidden?badge:status.innerText,results:summary||body().querySelector(".uxHint")?.textContent||"Unavailable"}
  }
  export function draw(){
    if(!open())return
    summary=undefined
    desired.clear();source=""
    const panel=get("market"),nav=bar()
    nav.classList.add("uxNav")
    if(fromOre)nav.append(B("← "+tr("Mining"),"uxBack",()=>{fromOre=false;LeftPanel.show("mine")}))
    for(const s of sections){
      const tab=action(tr(headings[s]),()=>{section=s;menu=undefined;remember("section",s)},"uxTab",section===s)
      tab.prepend(icon(s));nav.append(tab)
    }
    const content=E("div","uxBody"),note=E("div","uxStatus"),footer=E("div","uxFooter")
    content.id="uxContent";note.id="marketStatus";note.setAttribute("role","status")
    const count=label("UEX");count.id="uxCount"
    const navOut=B(tr("Browser"),"uxLink",()=>{
      if(source)invoke("uex_browser",{section,slug:source}).catch(()=>{badge=tr("Cannot open browser");redraw()})
    })
    navOut.append(icon("external"));footer.append(count)
    const day=ageUnit(24),fiveDays=ageUnit(5,true)
    for(const [color,text] of [["recent","< "+day],["middle",day+" – < "+fiveDays],["old","≥ "+fiveDays]]){
      const key=label("","uxAge "+color);key.append(E("i","uxClock"),text);footer.append(key)
    }
    footer.append(navOut)
    panel.replaceChildren(nav,note,content,footer)
    if(menu){menu();footer.hidden=true}
    else{
      if(section==="routes"||section==="equipment")loadLocal()
      if(!resolveSpoken())content.append(E("div","uxHint",tr("Loading UEX…")))
      else if(section==="prices")prices()
      else if(section==="equipment")equipment()
      else if(section==="refineries")refineries()
      else routes()
    }
    navOut.disabled=!source
    if(section==="refineries")navOut.hidden=true
    if(source)navOut.title="UEX · "+source
    if(status())panel.querySelectorAll<HTMLElement>(".uxEmpty").forEach(e=>e.hidden=true)
    void pump()
  }
}
