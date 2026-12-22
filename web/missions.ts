namespace Missions {
  export type Tracked={id:string,title:string,giver:string,current:string,completed:number,total:number,
    history:string[],ends:number|null}
  type Rank={name:string,threshold:number,runs:number}
  type Reward={id:string,name:string,tier:number|null,probability:number|null}
  type Hints={objectives:string[],constants:Record<string,string>,requested_fuel?:"Hydrogen"|"Quantum"|"Both"|null}
  type Info={hints?:Hints,alternate_brief?:boolean,title:string,giver:string,brief:string|null,rank:string|null,gain:number|null,ranks:Rank[],rewards:Reward[]}
  type Panel="objectives"|"brief"|"reputation"|"rewards"
  const {btn,element,link}=LeftPanel
  const titles={objectives:"Observed objectives",brief:"Mission brief",reputation:"Reputation",rewards:"Possible blueprints"}
  let active:Tracked|undefined, details:Info|undefined, section:Panel|undefined
  let briefRevision:number|undefined
  let offline=false,key="",signature="",expected="",warning="",loading=false,requested=false
  let channel:Channel="PTU",serial=0
  function demo():Tracked{
    return {id:"",title:"",giver:"",completed:1,total:2,history:["Go to Asteroid Mining Base"],
      current:"Ambush Origin 135c",ends:null}
  }
  // Match a localized title or objective against the exact definition's template.
  // Some translations append styled reward hints which are absent from telemetry.
  const plain=GameText.label
  // A blueprint describes a possible mission, before a concrete target, ship
  // or location exists. Never borrow the values of another, tracked contract.
  const fieldLabels:Record<string,string>={
    targetname:"Target",objects:"Objectives",ship:"Ship",location:"Location",destination:"Destination",
    defendlocationwrapperlocation:"Location",system:"System",danger:"Risk",item:"Item",racetype:"Race",
    reputationrank:"Rank",cargoroutetoken:"Route",cargogradetoken:"Grade",title:"Contract",
    creature:"Creature",items:"Items",reward:"Reward",distractionkilldescription:"Contract"
  }
  // Legacy INI translations can spell field names literally in square brackets.
  // Limit conversion to known slots so [BP], [100 Rep] and genuine prose survive.
  function normalizeSlots(text:string){
    return text.replace(/\[(target ?name\d*|objects|system|location|lieu|danger|destination|ship|item|ambush ?target|fuelrate|qtfuelrate|hydrogenfuel|qtfuel|refuelrequest|fueltype)\]/gi,
      (_,name:string)=>"~mission("+name.replace(" ","")+")")
      .replace(/~mission\(lieu(?=[|,)])/gi,"~mission(Location")
  }
  export function readableSlots(text:string){
    return normalizeSlots(text).replace(/~mission\([^)]*\)|%(?:ls|[sdiu])\b/gi,"—")
  }
  export function displayTitle(text:string){
    const label=normalizeSlots(plain(text)).replace(/%(?:ls|[sdiu])\b/gi,"—")
    if(!/~mission\(/i.test(label))return label
    // The game catalogue and the companion can use different languages.
    // Look only at the wording around slots, never at the English field IDs.
    const words=label.replace(/~mission\([^)]*\)|\[[^\]]*\]/gi," ")
    const french=/[àâçèéêëîïôùûüœ]|\b(?:de|du|des|les?|la|un|une|dans|sur|pour|contrat|prime|vers|contre|au|aux)\b/i.test(words)
    const lang=french?"fr":/[a-z]/i.test(words)?"en":Locale.language
    return label.replace(/\s*\(Approval:\s*~mission\(approvalcode\)\)?$/i,"")
      .replace(/~mission\(([^|,)]*)(?:[|,]([^)]*))?\)/gi,(_,field:string,kind="")=>{
        const key=field.trim().toLowerCase().replace(/\d+$/,"")
        if(key==="contractor"&&/^[a-z]+Title_?[a-z]*$/i.test(kind)){
          return kind.replace(/Title_?/i," ").replace(/([a-z])([A-Z])/g,"$1 $2").trim()
        }
        return Object.hasOwn(fieldLabels,key)?tr(fieldLabels[key],lang):"—"
      })
  }
  // Keep the catalogue string intact for matching. Only the displayed suffix
  // becomes badges, whether the notification contains EM tags or plain text.
  export function caption(tag:"strong"|"h2",text:string){
    const label=displayTitle(text)
    const el=element(tag,"")
    const suffix=label.match(/(?:\s*\[(?:[+−-]?\d+(?:\/[+−-]?\d+)*\s+Rep|BP)\]\*?)+$/i)
    if(!suffix||!suffix.index){
      el.textContent=label
      return el
    }
    el.className="contractCaption"
    el.title=label
    el.append(element("span","contractName",label.slice(0,suffix.index)))
    for(const part of suffix[0].matchAll(/\[([^\]]+)\](\*?)/g)){
      const style=part[1].toUpperCase()==="BP"?"planTag":"repTag"
      const full=part[1]+part[2]
      const short=tag==="strong"&&full.length>20?full.replace(/^([+−-]?\d+)\/(?:[+−-]?\d+\/)+([+−-]?\d+\s+Rep)$/i,"$1/…/$2"):full
      el.append(element("span","rewardTag "+style,short))
    }
    return el
  }
  function titleText(s:string){
    return plain(s).replace(/(?:\s*\[[^\]\n]{1,160}\]\*?)+$/,"").trim()
  }
  const slots=/~mission\((TargetName\d*|Danger|System|Location|Destination|AmbushTarget|Objects|Ship|DefendLocationWrapperLocation|Item|Amount|Total|Load)(?:[|,][^)]*)?\)/gi
  function matchFields(template:string,line:string):Map<string,string>|undefined{
    if(!template||!line||/[~\[\]<>]/.test(line))return
    // A delivered quantity and item separated by a single space are ambiguous.
    // Bind only the destination, never guess which words belong to the item.
    template=template.replace(/~mission\(amount\)\/~mission\(total\) (?:SCU of )?~mission\(item\)/gi,"~mission(Load)")
    const markers=[...template.matchAll(slots)]
    if(!markers.length||markers.length>4)return
    const prefix=template.slice(0,markers[0].index)
    if(!line.toLowerCase().startsWith(prefix.toLowerCase()))return
    let pos=prefix.length
    const result=new Map<string,string>()
    for(const [i,token] of markers.entries()){
      const start=token.index!+token[0].length
      const divider=template.slice(start,markers[i+1]?.index)
      let end=line.length-divider.length
      if(i+1<markers.length){
        // No adjacent slots or ambiguous separators. Never guess a boundary.
        if(!divider.trim())return
        const lower=line.toLowerCase(),sep=divider.toLowerCase()
        end=lower.indexOf(sep,pos)
        if(end<0||end!==lower.lastIndexOf(sep))return
      }else if(!line.toLowerCase().endsWith(divider.toLowerCase()))return
      if(end<=pos||(!prefix&&!divider&&markers.length===1))return
      const value=line.slice(pos,end).trim(),key=token[1].toLowerCase()
      if(!value||value.length>160||/^(?:unknown|n\/a|target|location|destination|objects|system|\?+|null|—)$/i.test(value)||/(?:…|\.\.\.)$/.test(value))return
      if(key==="load"){
        if(!/^[\d.,]+\s*\/\s*[\d.,]+\s+\S/.test(value))return
        pos=end+divider.length
        continue
      }
      if(result.has(key)&&result.get(key)!==value)return
      result.set(key,value)
      pos=end+divider.length
    }
    return result
  }
  // Never infer a mission target from the pilot's selected ship or navigation route.
  function bindings(t:Tracked,hints?:Hints,title=""){
    const values=new Map<string,string>(Object.entries(hints?.constants??{}))
    const observed=new Map<string,Set<string>>()
    function add(key:string,value:string){
      const choices=observed.get(key)??new Set<string>()
      choices.add(value);observed.set(key,choices)
    }
    // A reconnect can lose the earlier travel step. Match only a unique open
    // instance from this session and build. A different bounty can share its ID.
    const run=offline||selected?undefined:Journal.trackedRun(t.id,expected)
    const templateTitle=titleText(title)
    const liveTitle=titleText(t.title),logTitle=titleText(run?.accept.title??"")
    const compatible=!liveTitle||!logTitle||liveTitle===logTitle
    const titleFields=matchFields(templateTitle,liveTitle||logTitle)
    titleFields?.forEach((value,key)=>add(key,value))
    const loggedSteps=compatible?run?.objectives??[]:[]
    for(const text of [...t.history,t.current,...loggedSteps]){
      const line=plain(text)
      if(!line||/[~\[\]<>]|%(?:ls|[sdiu])\b/i.test(line))continue
      for(const template of hints?.objectives??[]){
        const fields=matchFields(plain(template),line)
        if(!fields)continue
        fields.forEach((value,key)=>add(key,value))
        // The catalogue returns longest forms first, before shorter overlaps.
        break
      }
    }
    for(const [key,choices] of observed)if(choices.size===1)values.set(key,[...choices][0])
    return values
  }
  // Style substitutions as text nodes. Never interpret game strings as markup.
  function emphasize(el:HTMLElement,value:string){
    const re=/\u0001([^\u0002]*)\u0002|\[[^\]\n]{1,160}\]/g
    let pos=0
    for(const match of value.matchAll(re)){
      el.append(value.slice(pos,match.index),element("mark","msField",match[1]??match[0]))
      pos=match.index!+match[0].length
    }
    el.append(value.slice(pos))
    return el
  }
  function briefing(text:string,compact:boolean){
    const box=element("div",compact?"msSummary":"msBrief")
    // Keep offsets into the original text, but never turn a value supplied by
    // the current contract (e.g. a name containing //) into a heading.
    const masked=text.replace(/\u0001[^\u0002]*\u0002/g,value=>"x".repeat(value.length))
    const headings=Array.from(masked.matchAll(/(?<!\S)\/{2,3}([^/\n]{1,120})\/{2,3}(?=\s|$)/g))
      .filter(match=>/[\p{L}\d]/u.test(match[1]))
    if(!headings.length){
      const excerpt=compact?text.split(/FOR IMMEDIATE (?:PROCESSING|ASSIGNMENT)\s*(?:CONTRACT DETAILS\s*)?/i).pop()!.replace(/\s+/g," ").trim():text
      return emphasize(box,excerpt||text)
    }
    box.classList.add("msSections")
    function paragraphs(parent:HTMLElement,body:string){
      for(const part of body.trim().split(/\n[ \t]*\n+/)){
        if(part.trim())parent.append(emphasize(element("p",""),part.trim()))
      }
    }
    paragraphs(box,text.slice(0,headings[0].index))
    headings.forEach((match,i)=>{
      const start=match.index!,end=start+match[0].length
      const group=element("section","msSection")
      const heading=element("h3","")
      heading.append(emphasize(element("span",""),text.slice(start,end).replace(/^\/+|\/+$/g,"").trim()))
      group.append(heading)
      paragraphs(group,text.slice(end,headings[i+1]?.index))
      box.append(group)
    })
    return box
  }
  // Some translations expand RefuelRequest into two clauses regardless of
  // the contract. Only shorten a recognized pair when the generator resolves
  // the requested fuel explicitly. Never infer it from missing price data.
  const rateClause=String.raw`(~mission\((?:QT)?FuelRate\)\s*a?UEC\s*(?:par|per|por|pro|\/)\s*SCU\s*(?:(?:d['’]|de|of|du)\s*)?(?:hydrog[eè]ne?|hidr[oó]geno|wasserstoff|quantum|quantique)(?:\s+fuel)?)`
  const connector=String.raw`\s+(?:et(?:\s+de)?|and|y|und)\s+`
  const fuelPair=new RegExp(rateClause+connector+rateClause+String.raw`(?:[ \t]+(?=[.,;:!?]))?(?=[.,;:!?]|$|\s)`,"gi")
  function requestedRates(text:string,kind:Hints["requested_fuel"]){
    if(kind!=="Hydrogen"&&kind!=="Quantum")return text
    return text.replace(fuelPair,(pair,left:string,right:string)=>{
      const qt=(clause:string)=>/^~mission\(QTFuelRate\)/i.test(clause)
      if(qt(left)===qt(right))return pair
      return qt(left)===(kind==="Quantum")?left:right
    })
  }
  function clean(raw:string,t:Tracked,hints?:Hints,title?:string){
    const values=bindings(t,hints,title)
    const mark=(s:string)=>"\u0001"+GameText.unstyle(s).replace(/[\u0001\u0002]/g,"")+"\u0002"
    const text=normalizeSlots(GameText.unstyle(raw)).replace(/[\u0001\u0002]/g,"").replace(/\\r\\n|\\n|\\r/g,"\n").replace(/\\t/g," ").replace(/<br\s*\/?>/gi,"\n").replace(/<(None|Aucune?|Néant)>/gi,"$1").replace(/<\/?[a-z][\w-]*(?:[ \t]+[^<>\n]*)?\/?>/gi,"")
    return requestedRates(text,hints?.requested_fuel)
      .replace(/\*\*/g,"").replace(/~mission\(Contractor\|SignOff\)/gi,"")
      .replace(/^[ \t]*(?:approval code|code d['’]approbation)[ \t:=]*~mission\(ApprovalCode\)[ \t]*\n?/gim,"")
      .replace(/%(?:ls|[sdiu])\b/gi,"—")
      .replace(/(\b(?:an?|the) +)?~(\w+)\(([^)|,]*)(?:[|,][^)]*)?\)/gi,(_,article="",kind:string,name:string)=>{
        const field=name.trim().toLowerCase()
        const value=kind.toLowerCase()==="mission"?values.get(field):undefined
        if(field==="ambushtarget"){
          if(!value)return details?.alternate_brief?mark("—"):(article?"the ":"")+mark("target ship")
          if(/^an? /i.test(article))article=/^[aeiou]/i.test(value)?"an ":"a "
          if(/^(?:an?|the) /i.test(value))article=""
        }
        return value?article+mark(readableSlots(value)):mark("—")
      })
      .replace(/\r/g,"").replace(/\n{3,}/g,"\n\n").trim()
  }
  function reset(){
    serial++;requested=false;loading=false;details=undefined;section=undefined
    PanelScroll.forget("MISSION BRIEF",...Object.values(titles))
  }
  function clock(){
    if(!active?.ends)return
    const node=document.getElementById("contractTime")
    if(!node)return
    const seconds=Math.max(0,Math.ceil((active.ends-Date.now())/1000))
    const fmt=(n:number)=>String(n).padStart(2,"0")
    const label=(seconds>=3600?fmt(Math.floor(seconds/3600))+":":"")+fmt(Math.floor(seconds/60)%60)+":"+fmt(seconds%60)
    if(node.textContent!==label)node.textContent=label
  }
  let tracked:Tracked|undefined,selected="",choosing=false
  const logged=()=>selected?Journal.getRun(selected):undefined
  export function readingLogs(){
    return !get("missions").hidden&&(choosing||!!selected||section==="rewards"||(!offline&&!!tracked?.id))
  }
  export function resetSelection(){selected="";choosing=false}
  export function logsChanged(){
    if(!readingLogs())return
    if(view)update(view,channel,expected,offline)
    draw()
  }
  function select(id:string){
    selected=id;choosing=false;reset();key=""
    if(view)render()
  }
  export function navigate(name:string,query:string){
    if(query&&Journal.getRun(query))select(query)
    else if(name==="contracts"&&selected)select("")
    choosing=name==="accepted"
    section=name==="brief"||name==="objectives"||name==="reputation"||name==="rewards"?name:undefined
    LeftPanel.show("missions")
  }
  export function inspect(id:string){
    select(id)
    LeftPanel.show("missions")
  }
  function picker(show:boolean){
    choosing=show;draw()
  }
  function accepted(host:HTMLElement){
    const {list,scope,online}=Journal.openRuns()
    const header=element("div","msProgress")
    header.append(element("strong","",tr("Accepted missions")),link(tr("Back"),"back",()=>picker(false),tr("Back to mission")))
    host.append(header)
    // Only collapse an instance into the tracked row if the match is unambiguous.
    const live=online?tracked:undefined
    const match=Journal.trackedRun(live?.id,expected)
    const available=list.filter(r=>r!==match)
    if(live){
      const liveRow=btn("","msRun msLive",()=>select(""),tr("View tracked mission"))
      liveRow.append(element("b","",tr("●  TRACKED")),caption("strong",live.title||live.giver||tr("Tracked contract")))
      host.append(liveRow)
    }
    const bar=element("div","jrCap")
    bar.append(element("b","",online?tr("ACCEPTED THIS SESSION"):tr("LAST SESSION WITH CONTRACTS")),
      element("span","",scope?new Date(scope).toLocaleDateString(Locale.tag()):""))
    host.append(bar)
    const content=element("div","jrStack")
    if(!available.length)content.append(element("div","msNote",Journal.status()||
      (live?tr("No other accepted contracts found."):tr("No open contracts found in this log."))))
    host.append(PanelScroll.list("Accepted contracts",scope||"",content,available,r=>{
      const row=btn("","msRun"+(r.id===selected?" msViewing":""),()=>select(r.id),tr("View ")+displayTitle(r.accept.title))
      const info=element("b","",Journal.time(r.accept.at)+"   ·   "+(r.id===selected?tr("VIEWING"):tr("ACCEPTED")))
      row.append(info,caption("strong",r.accept.title))
      return row
    },84))
    const bottom=element("div","msProgress")
    bottom.append(element("div","msNote",available.length&&Journal.status()||tr("No end logged. Active status unconfirmed.")),
      link(tr("History"),"history",()=>{choosing=false;Journal.history()},tr("Accepted history")))
    host.append(bottom)
  }
  export function update(v:Snapshot,ch:Channel,build:string|null,off:boolean){
    if(briefRevision!==v.brief_revision){
      briefRevision=v.brief_revision
      serial++;requested=false;loading=false;signature=""
    }
    channel=ch;offline=off;expected=build||""
    tracked=off?demo():v.frame?v.contract??undefined:undefined
    if(selected&&tracked?.id&&Journal.trackedRun(tracked.id,expected)?.id===selected)selected=""
    const r=logged()
    const t:Tracked|undefined=r?{id:r.definition,title:r.accept.title,giver:"",completed:0,total:0,
      current:r.objectives.at(-1)??"",history:r.objectives.slice(0,-1),ends:null}:tracked
    const error=!build?Maintenance.catalogueMessage(ch,true):
      v.channel&&v.game_build!==build?(v.game_build?Maintenance.catalogueMessage(ch,false):tr("Catalogue unavailable")):
      r&&r.accept.build!==build?tr("Brief unavailable for this game build"):
      (r||!off)&&t&&!t.id?tr("No contract definition in the log"):""
    const tag=JSON.stringify([ch,build,r?.id??(off?"demo":"live"),error,t?.id,t?.title,t?.giver])
    // Opening the picker already draws it. An unchanged telemetry frame must
    // keep the same rows mounted until the user's finger lifts.
    const next=JSON.stringify([t,r?.end?.kind,tracked&&[tracked.id,tracked.title],!!v.frame])
    if(tag===key&&next===signature){if(!get("missions").hidden)clock();return}
    if(key!==tag){reset();key=tag;warning=error}
    signature=next;active=t
    draw()
  }
  function request(){
    if(!active||requested||warning)return
    requested=true;loading=true
    const token=++serial
    invoke<Info|null>("mission_info",{channel,expected,id:active.id,observed:active.title,preview:offline&&!selected?"ambush":null}).then(info=>{
      if(token!==serial)return
      details=info??undefined
      if(!info)warning=tr("No exact match in this catalogue")
    }).catch(()=>{if(token===serial)warning=tr("Contract catalogue unavailable")})
    .finally(()=>{if(token===serial){loading=false;draw()}})
  }
  function show(panel?:Panel){
    section=panel;draw()
  }
  function reward(r:Reward){
    const label=plain(r.name||"")
    const name=label&&!/^[@<]/.test(label)?label:r.id.split(".").pop()!.replace(/^BP_CRAFT_/,"").replace(/_/g," ")
    const row=r.tier!==null?btn("","msReward",()=>Blueprints.openReward(r.id,r.tier!),name):element("div","msReward")
    row.append(element("span","msRewardName",name))
    Blueprints.markOwned(row,r)
    if(r.probability!=null)row.append(element("b","",(100*r.probability).toLocaleString("en-US",{maximumFractionDigits:2})+"%"))
    if(r.tier!=null)row.append(element("i","","›"))
    return row
  }
  function line(a:string,b:string,c:string){
    const row=element("div","msRank")
    row.append(element("span","",a),element("span","",b),element("b","",c))
    return row
  }
  function objective(t:Tracked,text:string){
    return ObjectiveText.display(text,t.id,logged()?.accept.build??expected)
  }
  function overview(host:HTMLElement,t:Tracked,brief:string){
    const obj=element("div","msObjectives")
    const top=element("div","msProgress")
    const run=logged()
    top.append(element("span","",run?Journal.time(run.accept.at)+"  ·  "+run.objectives.length+tr(run.objectives.length===1?" objective logged":" objectives logged"):t.total?t.completed+tr(" of ")+t.total+tr(" visible steps done"):tr("Awaiting objectives")),
      link(tr("Objectives"),"objectives",()=>show("objectives")))
    obj.append(top)
    const previous=t.history.at(-1)
    if(t.completed)obj.append(emphasize(element("div","msPrevious"),previous?"✓   "+objective(t,previous):t.completed+tr(" completed · Details unavailable")))
    const hero=element("div","msActive")
    hero.append(element("small","",run?tr("LAST LOGGED OBJECTIVE"):t.current?tr("CURRENT OBJECTIVE"):tr("OBJECTIVE STATUS")),
      emphasize(element("strong",""),objective(t,t.current)||(run?tr("No objective recorded"):tr("Waiting for the next update"))))
    obj.append(hero)
    const header=element("div","msProgress")
    header.append(element("small","",tr("MISSION BRIEF")))
    if(brief)header.append(link(tr("Full briefing"),"brief",()=>show("brief")))
    const text=briefing(brief||warning||(loading?tr("Reading local catalogue…"):tr("No briefing available")),true)
    const foot=element("div","msFooter")
    if(details?.rank) {
      const rank=element("div","msMin")
      rank.append(element("small","",tr("MIN. RANK")),element("strong","",details.rank))
      foot.append(rank)
    }
    if(details?.gain){
      const label=tr("Base rep +")+details.gain
      foot.append(details.ranks.length?link(label,"rep",()=>show("reputation"),label,"msRep"):element("span","msRep",label))
    }
    if(details?.rewards.length)foot.append(link(tr("Blueprints · ")+details.rewards.length,"plans",()=>show("rewards"),tr("Blueprint rewards")))
    host.append(obj,header)
    if(text.classList.contains("msSections")){
      host.append(PanelScroll.list("MISSION BRIEF",key,element("div","msScroll"),[text],x=>x))
    }else host.append(text)
    if(foot.childElementCount)host.append(foot)
  }
  function expanded(host:HTMLElement,t:Tracked,brief:string,panel:Panel){
    const header=element("div","msProgress")
    header.append(element("strong","",tr(titles[panel])),link(tr("Contract"),"back",()=>show(),tr("Back to mission")))
    const block=element("div","msContent")
    if(panel==="brief"){
      block.append(briefing(brief,false))
      if(brief.includes("\u0001["))block.prepend(element("div","msNote",tr("Bracketed fields vary by contract.")))
    }
    const run=logged()
    if(panel==="objectives"&&run){
      block.append(element("div","msNote",tr("Logged objectives in order of appearance")))
      for(const entry of run.objectives)block.append(emphasize(element("div","msLogged"),objective(t,entry)))
      if(!run.objectives.length)block.append(element("div","msNote",tr("No objective recorded")))
    }else if(panel==="objectives"){
      block.append(element("div","msNote",t.completed+tr(" completed · ")+t.total+tr(" visible")))
      if(t.completed>t.history.length)block.append(element("div","msUnknown",(t.completed-t.history.length)+tr(" completed without a recorded title")))
      for(const entry of t.history)block.append(emphasize(element("div","msDone"),"✓   "+objective(t,entry)))
      block.append(emphasize(element("div","msNow"),objective(t,t.current)||tr("Waiting for the next update")))
      const extra=t.total-t.completed-(t.current?1:0)
      if(extra>0)block.append(element("div","msUnknown",extra+tr(" other visible · Titles unavailable")))
    }
    if(panel==="reputation"&&details){
      block.append(element("div","msNote",tr("Missions from zero at +")+details.gain+tr(" base rep per success")),
        line(tr("TARGET RANK"),"POINTS","MISSIONS"))
      for(const rank of details.ranks)block.append(line(rank.name,amount(rank.threshold),amount(rank.runs)))
    }
    if(panel==="rewards"&&details){
      block.append(element("div","msNote",tr("Possible rewards on success · Tap a plan for its recipe")))
      for(const item of details.rewards)block.append(reward(item))
    }
    const wrap=element("div","msScroll")
    const list=PanelScroll.list(titles[panel],key,wrap,[block],x=>x)
    host.append(header,list)
  }
  export function draw(){
    const host=get("missions")
    if(host.hidden)return
    host.replaceChildren()
    if(choosing){accepted(host);return}
    const t=active,r=logged()
    const top=element("div","msTop")
    const open=link(tr("Accepted"),"accepted",()=>picker(true))
    if(!t){
      top.append(element("span","",tr("Contracts")),open)
      const empty=element("div","msEmpty")
      empty.append(element("strong","",view?.frame?tr("No tracked contract"):tr("Waiting for telemetry")),
        element("p","",view?.frame?tr("Track a contract in mobiGlas or browse accepted missions."):tr("The tracked contract will appear here when the game connects.")))
      host.append(top,empty);return
    }
    request()
    top.append(element("span","",t.giver||details?.giver||(r?tr("Mission log"):tr("Contract"))))
    if(r){
      top.append(element("small","msBadge",r.end?tr(r.end.kind):tr("Viewing")))
      if(!offline&&tracked)top.append(link(tr("Tracked"),"back",()=>select(""),tr("Return to tracked mission")))
    }else if(!offline){
      if(t.ends){
        const clock=element("b","");clock.id="contractTime";top.append(clock)
      }
      top.append(element("small","",tr("●  TRACKED")))
    }else top.append(element("small","",tr("Demo")))
    top.append(open)
    host.append(top,caption("h2",t.title||details?.title||(loading?tr("Loading…"):tr("Tracked contract"))))
    const brief=clean(details?.brief??"",t,details?.hints,details?.title)
    if(section)expanded(host,t,brief,section)
    else overview(host,t,brief)
    clock()
  }
}
