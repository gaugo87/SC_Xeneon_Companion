namespace Maintenance {
  type Row={state:string,build?:string,catalog?:string,language?:string}
  type Release={automatic:boolean,checked:boolean,checking:boolean,error:string|null,version:string|null,progress:number|null}
  type Scan={first:boolean,version:string,game:boolean,running:number,lastSuccess?:number,manual:boolean,
    translations:boolean,release?:Release,rows?:Record<Channel,Row>&{additional?:{channel:string,build:string}[]},error?:string}
  let release:Release|undefined,checkingRelease=false,readingRelease=false
  const states:Record<string,string>={absent:"Not detected",missing:"Not built",error:"Unavailable",stale:"Update available",current:"Up to date"}
  let scan:Scan|undefined, welcome=false, step=0, busy=false, loading=false, rescan=false
  const chosen=new Set<Channel>()
  let status="",operation="",installerError="",resultChannel=""
  type Progress={channel:Channel,phase:number,elapsed:number,rendered?:[number,number]}
  const stages=["Preparing files","Reading game data","Rendering ships","Checking the catalogue","Generating pilot and outfits"]
  let progress:Progress|undefined,started=0,reading=false
  const runningChannel=()=>operation||(scan?.running===1?"LIVE":scan?.running===2?"PTU":"")
  function waiting(section:HTMLElement,current:string){
    set("settingsTitle",tr("{channel} catalogue").replace("{channel}",current))
    const box=document.createElement("div")
    box.id="buildProgress"
    box.setAttribute("aria-busy","true")
    const header=text("div","")
    header.append(text("strong",tr("Update in progress")))
    const clock=text("time","00:00")
    clock.id="elapsed"
    header.append(clock)
    const estimate=text("p",tr("Estimated duration · 2–3 minutes"))
    estimate.className="buildEstimate"
    const steps=document.createElement("ol")
    for(const [i,name] of stages.entries()){
      const li=text("li","")
      li.append(text("b",String(i+1)),text("span",tr(name)),text("small",""))
      steps.append(li)
    }
    const note=text("p",tr("Please wait. Keep Star Citizen closed until the update finishes."))
    note.className="buildNote"
    box.append(header,estimate,steps,note)
    section.append(box)
    showTime()
  }
  function showTime(){
    const clock=document.getElementById("elapsed")
    if(!clock)return
    const elapsed=Math.max(0,Math.floor((performance.now()-started)/1000))
    clock.textContent=String(Math.floor(elapsed/60)).padStart(2,"0")+":"+String(elapsed%60).padStart(2,"0")
    clock.title=tr("Elapsed time")
    const phase=progress?.phase??0
    document.querySelectorAll<HTMLElement>("#buildProgress li").forEach((li,i)=>{
      li.className=i<phase?"complete":i===phase?"active":""
      li.querySelector("b")!.textContent=i<phase?"✓":String(i+1)
      const n=progress?.rendered
      li.querySelector("small")!.textContent=i===2&&phase===2&&n?n[0]+" / "+n[1]:""
    })
  }
  async function readProgress(){
    const channel=runningChannel()
    if(!channel||reading)return
    reading=true
    try{
      const data=await invoke<Progress|null>("catalog_progress")
      if(channel!==runningChannel())return
      if(data?.channel===channel){
        if(!progress)started=performance.now()-data.elapsed*1000
        progress=data
      }else if(!data&&!busy&&!loading)void check()
    }catch{}finally{reading=false;showTime()}
  }
  const needsUpdate=(state?:string)=>state==="stale"||state==="missing"
  const notices=typeof BroadcastChannel==="function"?new BroadcastChannel("catalogue-state"):undefined
  let pending:Channel[]=[]
  export function catalogueMessage(c:Channel,missing:boolean){
    return tr(missing?"Create the {channel} catalogue":"Update the {channel} catalogue").replace("{channel}",c)
  }
  function mark(el:HTMLElement,list:string[]){
    const hint=list.length?tr("Update available")+" · "+list.join(" / "):""
    el.classList.toggle("pending",!!hint)
    el.title=hint
    if(hint)el.setAttribute("aria-description",hint)
    else el.removeAttribute("aria-description")
  }
  export function indicators(){
    const list=release?.version?[...pending,"SC Xeneon Companion "+release.version]:pending
    for(const id of ["settings","configure","openUpdates"]){
      const el=get(id)
      if(el)mark(el,list)
    }
  }
  function report(data:Scan){
    if(data.release){release=data.release;indicators()}
    if(!data.rows)return
    pending=channels.filter(c=>needsUpdate(data.rows?.[c]?.state))
    indicators()
    notices?.postMessage(pending)
  }
  export function watch(){
    window.addEventListener("companion-release",()=>void readRelease())
    if(notices)notices.onmessage=event=>{
      if(!Array.isArray(event.data))return
      pending=channels.filter(c=>event.data.includes(c))
      indicators()
    }
    const inspect=async()=>{
      try{report(await invoke<Scan>("inspection"))}catch{}
    }
    get("settings").addEventListener("click",()=>{if(!get("connectionPanel").hidden)void inspect()})
    void inspect();setInterval(inspect,120000)
  }
  export const markup='<section id="catalogues" hidden></section>'
  function action(id:string,label:string,run:()=>void,disabled=false){
    const b=document.createElement("button")
    b.id=id;b.textContent=label;b.onclick=run;b.disabled=disabled
    return b
  }
  function text(tag:string,value:string){
    const el=document.createElement(tag);el.textContent=value;return el
  }
  async function readRelease(){
    if(readingRelease)return
    readingRelease=true
    try{
      const previous=release?.progress
      release=await invoke<Release>("release_status")
      indicators()
      if(get("appUpdate")){
        if(release.progress!=null&&previous!=null)set("releaseInfo",releaseText(release))
        else if(previous!=null&&release.progress==null&&!busy)void check()
        else paint()
      }
    }catch{}finally{readingRelease=false}
  }
  async function releaseAction(enabled?:boolean){
    if(checkingRelease||busy)return
    checkingRelease=true;installerError="";paint()
    try{
      release=enabled===undefined?await invoke<Release>("check_release"):
        await invoke<Release>("release_preference",{enabled})
    }catch(e){installerError=typeof e==="string"?e:"Unable to check GitHub for updates."}
    finally{checkingRelease=false;paint()}
  }
  function releaseText(r:Release){
    if(r.progress!=null)return r.progress<100?tr("Downloading…")+" "+r.progress+" %":tr("Verifying installer… Confirm in Setup.")
    if(checkingRelease||r.checking)return tr("Checking…")
    if(installerError||r.error)return tr(installerError||r.error!)
    if(r.version)return tr(scan?.game?"Close Star Citizen to install.":"Update available")
    return r.checked?tr("Up to date"):""
  }
  function appUpdate(section:HTMLElement,r:Release,locked:boolean,frozen:boolean){
    const block=text("div","");block.id="appUpdate"
    const header=text("div","");header.className="setupBar"
    const version=text("strong","SC Xeneon Companion "+scan!.version)
    if(r.version)version.append(text("span"," → "+r.version))
    const info=text("span",releaseText(r))
    info.setAttribute("role","status");info.id="releaseInfo"
    header.append(version,info)
    const tools=text("div","");tools.className="setupBar"
    const checking=r.checking||checkingRelease
    const auto=action("autoRelease",(r.automatic?"✓  ":"○  ")+tr("Auto-check GitHub"),
      ()=>void releaseAction(!r.automatic),locked||checkingRelease)
    auto.setAttribute("role","switch");auto.setAttribute("aria-checked",String(r.automatic))
    tools.append(auto,action("checkRelease",tr("Check now"),()=>void releaseAction(),locked||checking),
      action("installUpdate",tr("Local file…"),()=>void task("choose_update",{}),frozen||checking))
    block.append(header,tools)
    if(r.version){
      const actions=text("div","");actions.className="setupBar"
      actions.append(action("installRelease",tr("Download & install"),()=>void task("install_release",{version:r.version}),frozen||checking),
        action("laterRelease",tr("Later"),()=>{step=0;paint()},locked))
      block.append(actions)
    }
    section.append(block)
  }
  type Scope="game"|"briefs"
  const starStrings="https://raw.githubusercontent.com/MrKraken/StarStrings/master/src/For_Players/Data/Localization/english/global.ini"
  type Translation={source:string,auto:boolean,language?:string,exists?:boolean,
    backup?:boolean,checked?:number,result?:string,error?:string,cancelled?:boolean,
    enabled?:boolean,count?:number,filename?:string}
  type Editor={channel:Channel,build:string,scope:Scope,info?:Translation,source:string,auto:boolean,
    message:string,pending:boolean}
  let editor:Editor|undefined
  let drafts:Partial<Record<Scope,Editor>>={}
  const messages:Record<string,string>={
    updated:"Game text updated. Refresh the catalogue to use it here.",
    current:"The game file is up to date.",restored:"Original restored. Automatic updates are off.",
    paused:"Automatic updates are off.",changed:"The installation changed. Go back and refresh.",
    game:"Close Star Citizen before continuing",unsafe:"Check the game folder and file permissions.",
    access:"Check the source file and game folder permissions.",
    offline:"Download failed. Check the link and connection.",
    invalid:"Check the URL. It must return a Star Citizen INI file."
  }
  const briefMessages:Record<string,string>={
    ...messages,updated:"Briefs and objectives updated.",current:"Briefs and objectives are up to date.",
    invalid:"Select a valid INI file or enter a direct file URL.",
    access:"Could not read the file or save the companion translation.",
    catalog:"Build this catalogue before importing texts.",
    no_briefs:"No matching briefs or objectives. Check the INI file."
  }
  async function sourceAction(e:Editor,mode:string){
    if(e.pending)return
    e.pending=true;e.message="";paint()
    const briefs=e.scope==="briefs",feedback=briefs?briefMessages:messages
    try{
      const data=await invoke<Translation>("translation",{channel:e.channel,build:e.build,scope:e.scope,
        action:mode,source:mode==="apply"?e.source.trim():"",auto:e.auto})
      if(data.cancelled)return
      if(data.error)e.message=feedback[data.error]||feedback.access
      else{
        e.info=data;e.source=data.source;e.auto=data.source?data.auto:true
        e.message=feedback[data.result??""]||""
        if(!briefs&&(mode==="apply"||mode==="restore")){status="";await check()}
      }
    }catch(err){e.message=typeof err==="string"?err:feedback.access}
    finally{e.pending=false;paint()}
  }
  function editSource(channel:Channel,build:string,scope:Scope="game"){
    if(!editor)drafts={}
    const draft=drafts[scope]
    if(draft?.info){editor=draft;paint();return}
    editor=drafts[scope]={channel,build,scope,source:"",auto:true,pending:false,message:""}
    void sourceAction(editor,"read")
  }
  function sourcePanel(section:HTMLElement,e:Editor){
    const briefs=e.scope==="briefs"
    set("settingsTitle",tr(briefs?"Briefs & objectives":"Game translation"))
    const panel=text("div","")
    panel.id="gameSource"
    const info=e.info
    const back=action("sourceBack",tr("Back"),()=>{editor=undefined;drafts={};paint();void check()},e.pending)
    const tabs=text("div","")
    tabs.id="sourceTabs"
    for(const scope of ["game","briefs"] as const){
      const tab=action(scope+"Tab",tr(scope==="game"?"Star Citizen":"Briefs & objectives"),
        ()=>{if(scope!==e.scope)editSource(e.channel,e.build,scope)},e.pending)
      tab.setAttribute("aria-pressed",String(scope===e.scope));tabs.append(tab)
    }
    panel.append(tabs,text("h3",e.channel+"   /   "+tr("Build")+" "+e.build))
    if(info){
      if(briefs){
        const summary=text("div","")
        summary.id="briefSummary"
        const current=!!info.enabled
        const caption=text("strong",tr(current?"Custom translation":"Game text"))
        caption.classList.toggle("usingBriefs",current)
        if(info.count){
          caption.append(text("small"," · "+info.count.toLocaleString(Locale.tag())+" "+tr(info.count===1?"text":"texts")+(info.filename?" · "+info.filename:"")))
        }
        summary.append(caption)
        if(info.count)summary.append(action("toggleBriefs",tr(current?"Use game text":"Use saved translation"),
          ()=>void sourceAction(e,current?"disable":"enable"),e.pending))
        panel.append(summary,text("p",tr("The companion translates briefs and objectives. Missing or ambiguous translations keep the original text. Star Citizen files stay untouched.")))
      }else panel.append(text("p","Data / Localization / "+info.language+" / global.ini"))
      const label=document.createElement("label")
      label.htmlFor="sourceValue";label.textContent=tr("INI file URL")
      const value=document.createElement("textarea")
      value.id="sourceValue";value.value=e.source;value.disabled=e.pending;value.inputMode="url"
      value.rows=2;value.autocomplete="off";value.spellcheck=false;value.maxLength=4096
      value.placeholder="https://…/global.ini"
      const needsCatalog=briefs&&scan?.rows?.[e.channel]?.catalog!==e.build
      const blocked=briefs?needsCatalog:!!scan?.game
      const sourceChanged=()=>{
        e.source=value.value
        e.message=""
        apply.disabled=!e.source.trim()||e.pending||blocked
        auto.disabled=e.pending||briefs&&!e.source.trim()
        if(!blocked)set("sourceMessage","")
      }
      value.oninput=sourceChanged
      const auto=action("autoSource",(e.auto?"✓  ":"○  ")+tr(briefs?"Check this URL hourly":"Automatically update this build"),()=>{
        e.auto=!e.auto;paint()
      },e.pending)
      auto.setAttribute("role","switch");auto.setAttribute("aria-checked",String(e.auto))
      if(briefs&&!e.source.trim())auto.disabled=true
      const apply=action("applySource",tr(briefs?"Use URL":info.exists?"Save & replace":"Save & install"),
        ()=>void sourceAction(e,"apply"),e.pending||!e.source.trim()||blocked)
      const actions=text("div","");actions.className="setupBar";actions.append(apply)
      if(briefs)actions.append(action("importBriefs",tr("Import INI…"),()=>void sourceAction(e,"import"),e.pending||blocked))
      if(info.auto)actions.append(action("stopSource",tr("Stop auto-updates"),()=>void sourceAction(e,briefs?"stop":"disable"),e.pending))
      if(!briefs&&info.backup)actions.append(action("restoreSource",tr("Restore original"),()=>void sourceAction(e,"restore"),e.pending||blocked))
      if(e.channel==="LIVE"&&!briefs){
        const header=text("div","")
        header.className="sourceHeader"
        header.append(label,action("starStrings",tr("Use MrKraken link"),()=>{
          value.value=starStrings
          sourceChanged()
        },e.pending))
        panel.append(header)
      }else panel.append(label)
      panel.append(value,auto)
      if(!briefs)panel.append(text("p",tr(info.exists?"Replaces the game file after backing up the original.":"Creates this file in the game folder.")+" "+
        tr("Checks hourly while the companion is running and the game is closed.")))
      panel.append(actions)
      if(info.checked)panel.append(text("small",tr("Last check")+" · "+new Date(info.checked*1000).toLocaleString(Locale.tag(),{dateStyle:"short",timeStyle:"short"})))
    }
    const message=text("p",tr(e.pending?"Please wait…":!briefs&&scan?.game?"Close Star Citizen to change game files.":
      briefs&&scan?.rows?.[e.channel]?.catalog!==e.build?briefMessages.catalog:e.message))
    message.id="sourceMessage";message.setAttribute("role","status")
    panel.append(message,back)
    section.append(panel)
  }
  async function check(initial=false){
    if(busy)return
    if(loading){rescan=true;return}
    loading=true
    try{
      const previous=scan?.running
      scan=await invoke<Scan>("inspection")
      if(!busy&&(previous===1||previous===2)&&!runningChannel()){
        resultChannel=previous===1?"LIVE":"PTU"
        status=scan.lastSuccess===previous?"Update complete. You can start Star Citizen.":"Catalog operation failed"
        progress=undefined
      }
      report(scan)
      if(initial&&runningChannel()){
        step=1;started=performance.now();void readProgress()
      }else if(initial&&scan.first){
        welcome=true;step=1
        for(const c of channels)if(scan.rows?.[c]?.build)chosen.add(c)
      }
    }catch{status="Check the companion and game installations"}
    finally{loading=false;if(rescan){rescan=false;void check()}else paint()}
  }
  async function task(method:string,args:Record<string,unknown>,queue:Channel[]=[]){
    if(busy)return
    busy=true;status="";installerError="";resultChannel=""
    try{
      if(method==="rebuild"){
        for(const channel of queue){
          operation=channel;resultChannel=channel;progress=undefined;started=performance.now();paint()
          await invoke(method,{channel})
        }
        status="Update complete. You can start Star Citizen."
        if(welcome)step=2
      }else{
        paint();await invoke(method,args)
      }
    }catch(e){
      const error=typeof e==="string"?e:"Catalog operation failed"
      if(method==="choose_update"||method==="install_release")installerError=error
      else status=error
    }
    finally{operation="";progress=undefined;busy=false;await check()}
  }
  export function paint(){
    const section=get("catalogues")
    if(!section)return
    indicators()
    if(Notifications.showing()||Shortcuts.showing()||!get("voicePage").hidden)return
    const current=runningChannel()
    get("language").hidden=!!editor&&!current
    const prefs=!current&&(step===0||step===2)
    get("preferences").hidden=!prefs
    section.hidden=prefs
    if(prefs){
      set("settingsTitle",tr(step===2?"2 / 3   Telemetry":"Advanced settings"))
      set("done",tr(step===2?"Continue":"Done"))
      get("openShortcuts").hidden=step===2
      get("openNotifications").hidden=step===2
      get("openUpdates").hidden=step===2
      return
    }
    set("settingsTitle",tr(step===3?"Ready":welcome?"Welcome":"Updates"))
    section.replaceChildren()
    if(current){waiting(section,current);return}
    if(editor){sourcePanel(section,editor);return}
    const locked=busy||!!scan?.running||release?.progress!=null,frozen=locked||!!scan?.game
    if(welcome){
      const steps=document.createElement("div");steps.className="steps"
      for(const [i,t] of ["Game files","Telemetry","Finish"].entries()){
        const item=text("span",(i+1)+"   "+tr(t));item.classList.toggle("now",i+1===step);steps.append(item)
      }
      section.append(steps)
    }
    if(step===3){
      section.append(text("h3","SC Xeneon Companion"),text("p",tr("Use the gear to change telemetry settings or update your catalogues.")),
        action("finish",tr("Done"),()=>void invoke("close_panel")))
      return
    }
    if(!welcome&&release)appUpdate(section,release,locked,frozen)
    section.append(text("h3",tr(welcome?"Detected installations":"Local catalogues")))
    const messageForCard=!!status&&!!scan?.rows?.[resultChannel as Channel]?.build
    const hint=(!messageForCard&&status)||scan?.error||(scan?.game?"Close Star Citizen to update game files or rebuild catalogues.":welcome?"Python and the catalogue tools are included.":"")
    if(hint){
      const msg=text("p",tr(hint));msg.id="updateState";msg.setAttribute("role","status")
      section.append(msg)
    }
    for(const c of channels){
      const row=scan?.rows?.[c],state=row?.state??"error"
      const box=document.createElement("div");box.className="buildCard "+state
      const title=text("strong",c)
      const desc=text("small",row?.build?((row.catalog&&row.catalog!==row.build?row.catalog+" → ":tr("Build")+" ")+row.build+
        (row.language?"  ·  global.ini":"")):"—")
      const message=text("span",tr(states[state]))
      const enabled=!!row?.build&&!frozen
      if(welcome){
        const select=action("pick"+c,chosen.has(c)?"✓":"",()=>{
          if(chosen.has(c))chosen.delete(c);else chosen.add(c)
          paint()
        },!enabled)
        select.setAttribute("aria-label",c);select.setAttribute("aria-pressed",String(chosen.has(c)))
        box.append(select,title,desc,message)
        if(row?.build){
          const choose=action("source"+c,tr("Translation…"),()=>editSource(c,row.build!),locked)
          message.classList.add("withSource")
          message.append(choose)
        }
      }else{
        const build=action("build"+c,tr(state==="current"?"Rebuild":state==="missing"?"Create":"Update"),
          ()=>void task("rebuild",{},[c]),!enabled)
        if(needsUpdate(state))mark(build,[c])
        const buttons=text("div","");buttons.className="setupBar"
        if(row?.build)buttons.append(action("source"+c,tr("Translation…"),()=>editSource(c,row.build!),locked))
        buttons.append(build)
        box.append(title,message,desc,buttons)
      }
      if(messageForCard&&resultChannel===c){
        const foot=text("div",tr(status))
        foot.className="buildNoteLine";foot.id="updateState";foot.setAttribute("role","status")
        if(status==="Update complete. You can start Star Citizen.")foot.classList.add("ready")
        box.append(foot)
      }
      section.append(box)
    }
    const option=(choice:string)=>void task("catalog_option",{choice})
    const extra=scan?.rows?.additional
    if(extra?.length){
      const note=text("p",tr("Detected without catalogue support")+" · "+extra.map(row=>row.channel+" / "+row.build).join(" · "))
      note.id="otherInstalls";section.append(note)
    }
    const bar=document.createElement("div");bar.className="setupBar"
    bar.append(action("folder",tr("Choose another folder…"),()=>option("folder"),frozen),
      action("refresh",tr("Refresh"),()=>{status="";void check()},locked))
    if(scan?.manual)bar.append(action("autoRoot",tr("Auto"),()=>option("auto"),frozen))
    section.append(bar)
    const use=scan?.translations!==false
    const lang=action("translations",(use?"✓  ":"○  ")+tr("Use local translations"),()=>option(use?"original":"translations"),frozen)
    lang.setAttribute("role","switch");lang.setAttribute("aria-checked",String(use))
    section.append(lang,text("p",tr("Read custom global.ini files when building catalogues.")))
    const buttons=document.createElement("div");buttons.className="setupBar"
    if(welcome)buttons.append(action("createAll",tr("Build selected catalogues"),()=>void task("rebuild",{},Array.from(chosen)),frozen||!chosen.size||[...chosen].some(c=>!scan?.rows?.[c].build)))
    buttons.append(action("backSettings",tr(welcome?"Skip":"Back"),()=>{step=welcome?2:0;paint()},locked))
    section.append(buttons)
  }
  export function mount(){
    if(location.hash.endsWith("-updates"))step=1
    window.addEventListener("companion-release",()=>void readRelease())
    window.addEventListener("open-updates",()=>{
      if(!Notifications.showing()&&!welcome&&!editor&&!busy&&get("voicePage").hidden&&get("shortcutPage").hidden)get("openUpdates").click()
    })
    get("openUpdates").onclick=()=>{step=1;welcome=false;paint();void check()}
    get("done").onclick=()=>{if(step===2){step=3;paint()}else void invoke("close_panel")}
    void check(true)
    setInterval(()=>{if(release?.progress!=null||busy&&get("installRelease"))void readRelease()},500)
    setInterval(()=>{if(runningChannel()){showTime();void readProgress()}},1000)
    setInterval(()=>{if((step===0||step===1)&&!busy&&!editor)void check()},15000)
  }
}
