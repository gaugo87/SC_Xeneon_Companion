namespace Journal {
  const {btn,element,toggle}=LeftPanel
  const incidents={fine:"Fine",grievous_harm:"Grievous bodily harm",homicide:"Homicide"}
  const social={
    party:"Party update",party_online:"Member connected",party_offline:"Member disconnected",
    member_joined:"Member joined",member_left:"Member left",party_leader:"New party leader",
    party_left:"You left the party",party_kicked:"You were removed from the party",party_disbanded:"Party disbanded",
    invite_declined:"Invitation declined",invite_expired:"Invitation expired",
    party_launch:"Party launch",launch_accepted:"Party launch accepted",launch_cancelled:"Party launch cancelled",
    join_failed:"Could not join session",friend_added:"Friend added",incoming_call:"Incoming call",
    channel_member_joined:"Member joined channel",channel_member_left:"Member left channel"
  }
  const labels={accepted:"Accepted",completed:"Completed",abandoned:"Abandoned",failed:"Failed",ended:"Ended",
    blueprint:tr("Blueprint"),travel:tr("Location"),wallet:"Wallet",objective:tr("Objective"),definition:tr("Definition"),
    refinery:"Refining completed",...incidents,...social}
  type Kind=keyof typeof labels
  type Entry={seq:number,at:string,session:string,build:string,kind:Kind,mission:string,title:string,delta:number|null,order_count?:number}
  type Report={current:string,scanning:boolean,missing:boolean,partial:boolean,events:Entry[],hotfix_sessions?:string[],excluded_sessions?:string[]}
  export type Run={id:string,definition:string,accept:Entry,lastSeen:string,objectives:string[],end?:Entry}
  const filters=["All events","Contracts","Incidents","Party & session","Refining completed","Accepted","Completed",
    "Abandoned","Failed","Blueprints","Objectives","Travel","Wallet","Fines","Grievous harm","Homicide",
    "Party members","Connections","Invitations","Party launch","Channels","Friends & calls"] as const
  type Filter=typeof filters[number]
  type Picker="date"|"session"|"type"
  let dayFormat=new Intl.DateTimeFormat("en-GB",{day:"2-digit",month:"short",year:"numeric"})
  const hourFormat=new Intl.DateTimeFormat("en-GB",{hour:"2-digit",minute:"2-digit",second:"2-digit",hourCycle:"h23"})
  const dates=new Map<string,string>()
  export function languageChanged(){
    const keep=timeline.find(e=>day(e.at)===date)
    dayFormat=new Intl.DateTimeFormat(Locale.tag(),{day:"2-digit",month:"short",year:"numeric"})
    dates.clear();date=keep?day(keep.at):""
  }
  function day(at:string){
    if(!dates.has(at))dates.set(at,dayFormat.format(new Date(at)))
    return dates.get(at)!
  }
  export function time(at:string){return hourFormat.format(new Date(at))}
  const sign=(n:number)=>(n>0?"+":"")+amount(n)+" aUEC"
  let channel:Channel="PTU",context="",current="",generation=0,after=0,deadline=0
  let pending=false,scanning=true,missing=false,partial=false,error="",online=false,matched=false
  const original:Entry[]=[],runs=new Map<string,Run>()
  // Ownership spans sessions and is independent of the visible journal filters.
  const received=new Set<string>()
  const hotfix=new Set<string>()
  const excluded=new Set<string>()
  let playingHotfix=false
  let timeline:Entry[]=[],filter:Filter="All events",date="",session="",menu:Picker|undefined
  const terminal=(e:Entry)=>["completed","abandoned","failed","ended"].includes(e.kind)
  // Group by mission instance, never by title or definition. Markers often precede acceptance.
  // Match completed missions only, never generic end or failure events.
  export function isCompletedFilter(query:string){
    const words=query.normalize("NFD").toLowerCase().replace(/\p{M}/gu,"").replace(/[^a-z]+/g," ")
      .split(" ").filter(w=>w&&!/^(les|mes|the|my|all|tous|toutes|des|contracts?|contrats?|missions?)$/.test(w))
    return words.length===1&&/^(completed|success|successful|succeeded|finished|reussi(?:e?s?)|termine(?:e?s?)|complete(?:e?s?)|finalise(?:e?s?)|accompli(?:e?s?))$/.test(words[0])
  }
  export function navigate(query:string){
    menu=undefined;session=date=""
    const term=query.trim().toLowerCase()
    filter=isCompletedFilter(query)?"Completed":filters.find(s=>s.toLowerCase()===term||tr(s).toLowerCase()===term)||"All events"
    LeftPanel.show("journal")
  }
  export function latestCompleted(){
    navigate("Completed")
    const event=timeline.find(e=>e.kind==="completed")
    if(!event||channel!=="LIVE"||scanning)return {available:false,status:status()||"No completed LIVE contract"}
    const run=runs.get(event.mission)
    if(run)Missions.inspect(run.id)
    return {available:true,detail:!!run,title:Missions.displayTitle(event.title).slice(0,120),at:event.at,wallet_change_unconfirmed:event.delta}
  }
  function index(){
    runs.clear()
    original.sort((a,b)=>a.at<b.at?-1:a.at>b.at?1:a.seq-b.seq)
    const definitions=new Map<string,Set<string>>()
    for(const e of original){
      if(e.kind==="definition"){
        const key=e.build+"/"+e.mission
        const ids=definitions.get(key)??new Set<string>()
        ids.add(e.title.toLowerCase());definitions.set(key,ids)
      }
      if(e.kind==="accepted"){
        const prior=runs.get(e.mission)
        if(prior)prior.lastSeen=e.session
        else runs.set(e.mission,{id:e.mission,definition:"",accept:e,lastSeen:e.session,objectives:[]})
      }
    }
    for(const r of runs.values()){
      const ids=definitions.get(r.accept.build+"/"+r.id)
      if(ids?.size===1)r.definition=[...ids][0]
    }
    const ends=new Map<string,Entry>(),items:Entry[]=[]
    for(const e of original){
      if(e.kind==="definition")continue
      const run=runs.get(e.mission)
      if(e.kind==="accepted"&&run?.accept!==e)continue
      if(e.kind==="objective"){
        if(!run||run.end||run.objectives.includes(e.title))continue
        run.objectives.push(e.title)
      }
      if(terminal(e)){
        const prior=ends.get(e.mission)
        if(prior&&prior.kind!=="ended")continue
        if(!run&&!e.title)continue
        ends.set(e.mission,e)
        if(run)run.end=e
        continue
      }
      items.push(e)
    }
    const credits=items.filter(e=>e.kind==="wallet"&&Number(e.delta)>0)
    const completed=[...ends.values()].filter(e=>e.kind==="completed")
    const close=(a:Entry,b:Entry)=>a.session===b.session&&Math.abs(Date.parse(a.at)-Date.parse(b.at))<=2000
    for(const e of ends.values()){
      const title=runs.get(e.mission)?.accept.title||e.title
      const nearby=e.kind==="completed"?credits.filter(c=>close(c,e)):[]
      // Only show a unique, contemporaneous wallet movement. It is not proof of a payout.
      const delta=nearby.length===1&&completed.filter(c=>close(c,nearby[0])).length===1?nearby[0].delta:null
      items.push({...e,title,delta})
    }
    timeline=items.sort((a,b)=>a.at>b.at?-1:a.at<b.at?1:b.seq-a.seq)
    // Keep the latest receipt first, even when older logs are imported later.
    received.clear()
    for(const e of timeline)if(e.kind==="blueprint"&&e.title.trim())received.add(e.title.trim())
  }
  // The first snapshot on startup or opt-in is a baseline, never a request to
  // revisit an earlier acceptance. A newer notice supersedes a pending one.
  let seenAcceptance:number|undefined,openAcceptance=0
  function newContract(seq:number|undefined){
    if(seq!==seenAcceptance){
      openAcceptance=seenAcceptance===undefined?0:seq??0
      seenAcceptance=seq
      if(openAcceptance>after)deadline=0
    }
    if(!openAcceptance||after<openAcceptance)return
    const accepted=openAcceptance
    openAcceptance=0
    const run=[...runs.values()].find(r=>r.accept.seq===accepted)
    if(!run||run.end||run.accept.session!==current||missing)return
    window.cancelPanelPress()
    Missions.inspect(run.id)
  }
  function refresh(){
    if(!context||pending||performance.now()<deadline)return
    pending=true
    const token=generation
    invoke<Report>("journal",{channel,after}).then(data=>{
      if(token!==generation)return
      const tagged=hotfix.size
      if(channel==="LIVE")for(const id of data.hotfix_sessions??[])hotfix.add(id)
      // Reclassification of a previously indexed, moved file can arrive
      // after the first page of history. Revoke those receipts as well.
      const previous=excluded.size
      for(const id of data.excluded_sessions??[])excluded.add(id)
      const corrected=previous!==excluded.size
      if(corrected){
        const keep=original.filter(e=>!excluded.has(e.session))
        original.length=0
        for(const e of keep)original.push(e)
      }
      const changed=corrected||tagged!==hotfix.size||data.events.length>0||error||current!==data.current||scanning!==data.scanning||
        missing!==data.missing||partial!==data.partial||!after&&deadline===0
      current=data.current;scanning=data.scanning;partial=data.partial;missing=data.missing;error=""
      if(corrected||data.events.length){
        for(const e of data.events){
          if(!excluded.has(e.session)&&Number.isFinite(Date.parse(e.at))){
            original.push(e)
          }
          after=Math.max(after,e.seq)
        }
        index()
      }
      if(changed)notify()
    }).catch(()=>{
      if(token!==generation)return
      error=tr("Local journal unavailable");notify()
    }).finally(()=>{
      if(token===generation){
        pending=false
        deadline=performance.now()+(openAcceptance>after?500:scanning?950:3000)
      }
    })
  }
  function notify(){
    if(!get("journal").hidden)draw()
    Missions.logsChanged()
    Blueprints.logsChanged(channel,received,status())
  }
  export function update(v:Snapshot,c:Channel,build:string|null){
    const tag=[c,build,!!v.channel,v.game_build,v.hotfix].join("/")
    if(tag!==context){
      playingHotfix=!!v.hotfix&&v.channel==="LIVE"&&c==="LIVE"
      generation++;context=tag;channel=c;online=!!v.channel;matched=!!build&&(!online||v.game_build===build||playingHotfix)
      pending=false;scanning=true;missing=false;partial=false;error="";current="";after=0;deadline=0
      seenAcceptance=undefined;openAcceptance=0
      timeline=[];original.length=0;dates.clear();runs.clear();date="";session="";menu=undefined
      received.clear();hotfix.clear();excluded.clear()
      Blueprints.logsChanged(channel,received,status())
      PanelScroll.forget("Journal events","Journal menu","Accepted contracts")
      Missions.resetSelection()
      if(!get("journal").hidden)draw()
    }
    newContract(v.channel==="LIVE"&&c==="LIVE"?v.accepted_seq??undefined:undefined)
    if(openAcceptance||!get("journal").hidden||!get("plans").hidden||Missions.readingLogs())refresh()
  }
  export function status(){
    return error||(scanning?tr("Indexing game logs…"):missing?tr("Current log unavailable"):partial?tr("Some logs unavailable"):"")
  }
  export function getRun(instance:string){return runs.get(instance)}
  export function openRuns(){
    refresh()
    // Never use a previous log as the active session while a game is running.
    const scope=online?current:[...runs.values()].map(r=>r.lastSeen).sort().at(-1)
    const list=[...runs.values()].filter(run=>!run.end&&run.lastSeen===scope).reverse()
    return {list,scope,online}
  }
  export function trackedRun(id:string|undefined,build:string){
    if(!online||!current||!id)return
    const definition=id.toLowerCase().replace(/[{}]/g,"")
    const hits=[...runs.values()].filter(r=>r.lastSeen===current&&!r.end&&r.definition===definition&&r.accept.build===build)
    if(hits.length===1)return hits[0]
  }
  export function history(){
    date="";session="";filter="Accepted";menu=undefined
    PanelScroll.forget("Journal events")
    LeftPanel.show("journal")
  }
  function matches(e:Entry){
    switch(filter){
      case "All events":return true
      case "Contracts":return e.kind==="accepted"||terminal(e)
      case "Blueprints":return e.kind==="blueprint"
      case "Objectives":return e.kind==="objective"
      case "Travel":return e.kind==="travel"
      case "Incidents":return Object.hasOwn(incidents,e.kind)
      case "Fines":return e.kind==="fine"
      case "Grievous harm":return e.kind==="grievous_harm"
      case "Party & session":return Object.hasOwn(social,e.kind)
      case "Party members":return ["member_joined","member_left","party_leader","party_left","party_kicked","party_disbanded","party"].includes(e.kind)
      case "Connections":return e.kind==="party_online"||e.kind==="party_offline"
      case "Invitations":return e.kind==="invite_declined"||e.kind==="invite_expired"
      case "Party launch":return ["party_launch","launch_accepted","launch_cancelled","join_failed"].includes(e.kind)
      case "Channels":return e.kind==="channel_member_joined"||e.kind==="channel_member_left"
      case "Friends & calls":return e.kind==="friend_added"||e.kind==="incoming_call"
      default:return labels[e.kind]===filter
    }
  }
  function eventName(kind:Kind){
    return Locale.language!=="en"&&["accepted","completed","abandoned","failed","ended"].includes(kind)?
      tr(kind):tr(labels[kind])
  }
  function eventHeading(e:Entry,title=eventName(e.kind)){
    const heading=element("b","",title)
    if(hotfix.has(e.session))heading.append(element("span","jrHotfix","HOTFIX"))
    return heading
  }
  function activityRow(e:Entry){
    const attack=e.kind==="grievous_harm"||e.kind==="homicide"
    const entry=element("div","jrRow "+e.kind+(attack?" jrAttack":""))
    const when=element("div","jrTime",time(e.at))
    when.append(element("small","",day(e.at).slice(0,6)))
    const detail=element("div","jrDetails"),bar=element("div","jrMeta")
    let subject=e.title
    if(e.kind==="fine"){
      const [value,unit]=subject.split(" ")
      subject=amount(Number(value))+" "+unit
    }
    if(e.kind==="join_failed"&&subject==="Waiting for player shard data to stow")subject=tr(subject)
    if(attack)subject=tr("Attacker")+" · "+(subject||tr("Name unavailable"))
    // Keep the event itself prominent when the HUD supplied no usable name.
    bar.append(eventHeading(e,subject?eventName(e.kind):tr("Party & session")))
    detail.append(bar,element("strong","",subject||eventName(e.kind)))
    entry.append(when,detail)
    return entry
  }
  function row(e:Entry){
    if(Object.hasOwn(incidents,e.kind)||Object.hasOwn(social,e.kind))return activityRow(e)
    const run=runs.get(e.mission)
    const close=e.kind==="completed",plan=e.kind==="blueprint"&&matched
    const contract=e.kind==="accepted"||terminal(e)
    const name=contract?Missions.displayTitle(e.title):GameText.label(e.kind==="wallet"?sign(e.delta!):e.kind==="objective"?
      ObjectiveText.display(e.title,run?.definition??"",e.build):e.title)
    const cls="jrRow "+e.kind
    const entry=run||plan?btn("",cls,()=>{
      if(run)Missions.inspect(run.id)
      else Blueprints.openLogged(name)
    },tr(labels[e.kind])+" · "+name):element("div",cls)
    const when=element("div","jrTime",time(e.at))
    when.append(element("small","",day(e.at).slice(0,6)))
    const detail=element("div","jrDetails")
    const bar=element("div","jrMeta")
    bar.append(eventHeading(e))
    if(e.kind==="refinery"&&e.order_count&&e.order_count>1)
      bar.append(element("span","",amount(e.order_count)+" "+tr("Refinery orders completed")))
    if(close)bar.append(element("span","",e.delta!==null?tr("Wallet Δ  ")+sign(e.delta):tr("Wallet Δ  —")))
    if(e.kind==="accepted")bar.append(element("span","",run?.end?eventName(run.end.kind):tr("No end logged")))
    detail.append(bar,contract?Missions.caption("strong",name):element("strong","",name))
    entry.append(when,detail)
    if(run||plan)entry.append(element("i","","›"))
    return entry
  }
  function change(key:Picker,value:string){
    if(key==="date"){date=value;session=""}
    if(key==="session")session=value
    if(key==="type")filter=value as Filter
    menu=undefined;PanelScroll.forget("Journal events");draw()
  }
  function menuButton(key:Picker,label:string,aria:string){
    return toggle(label,"",menu===key,()=>{
      menu=menu===key?undefined:key;PanelScroll.forget("Journal menu");draw()
    },aria)
  }
  function choices(host:HTMLElement,pick:Picker,dated:Entry[]){
    const data=pick==="type"?[...filters]:pick==="date"?["",...new Set(timeline.map(e=>day(e.at)))]:
      ["",...new Set(dated.map(e=>e.session))]
    const selected=pick==="type"?filter:pick==="date"?date:session
    const list=PanelScroll.list("Journal menu",pick,element("div","jrStack"),data,v=>{
      const label=pick==="session"?v?day(v)+"  ·  "+time(v)+(hotfix.has(v)?"  ·  HOTFIX":""):tr("All sessions"):tr(v||"All dates")
      return btn(label,"jrChoice"+(selected===v?" selected":""),()=>change(pick,v))
    },57)
    host.append(list)
  }
  export function draw(){
    const host=get("journal")
    if(host.hidden)return
    refresh();host.replaceChildren()
    const bar=element("div","jrFilters")
    bar.append(menuButton("type",tr(filter),tr("Event type")),menuButton("date",date||tr("All dates"),tr("Filter by date")),
      menuButton("session",session?time(session)+(hotfix.has(session)?" · HOTFIX":""):tr("All sessions"),tr("Filter by session")))
    host.append(bar)
    const dated=date?timeline.filter(e=>day(e.at)===date):timeline
    if(menu){choices(host,menu,dated);return}
    const quick=element("div","jrQuick")
    for(const f of ["Accepted","Completed","Blueprints"] as const){
      quick.append(btn(tr(f),f===filter?"selected":"",()=>change("type",f===filter?"All events":f),f==="Blueprints"?tr("Logged blueprints"):tr(f)))
    }
    const items=dated.filter(e=>(!session||session===e.session)&&matches(e))
    const cap=element("div","jrCap")
    const mode=(session?hotfix.has(session):playingHotfix)?"HOTFIX":channel
    cap.append(element("b","",amount(items.length)+(items.length===1?tr(" EVENT"):tr(" EVENTS"))),
      element("span","",mode+"  ·  "+(status()||(session?day(session)+"  ·  ":"")+tr("Local time"))))
    host.append(quick,cap)
    const content=element("div","jrStack")
    if(!items.length)content.append(element("div","msNote",status()||tr("No events match these filters.")))
    host.append(PanelScroll.list("Journal events",filter+date+session,content,items,row,78))
    if(items.some(e=>e.kind==="completed"&&e.delta!==null))
      host.append(element("div","jrNote",tr("Wallet Δ is an observed change. Payment unconfirmed.")))
  }
}
