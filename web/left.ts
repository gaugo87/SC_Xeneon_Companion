// Localized game strings can contain emphasis tags, even around a single
// item name. Keep the payload as text (including [!], < and > comparisons).
namespace GameText {
  export function unstyle(text:string){
    if(!/[<&]/.test(text))return text
    return text.replace(/(?:<|&lt;)\s*\/?\s*EM\d*\s*(?:>|&gt;)/gi,"")
  }
  export function label(text:string){
    return unstyle(text).replace(/(?:\\[nrt]|\s)+/g," ").trim()
  }
}

// All left-panel actions go through the no-activate button surface.
namespace LeftPanel {
  const tabs={mine:"tabMine",plans:"tabPlans",missions:"tabMissions",journal:"tabJournal",market:"tabUEX",ships:"tabShips",connectionPanel:"settings"}
  type Section=keyof typeof tabs
  let lastTab:Exclude<Section,"connectionPanel">="journal"
  export function expand(on:boolean){
    get("growPanel").closest(".left")!.classList.toggle("expanded",on)
    get("growPanel").setAttribute("aria-label",tr(on?"Collapse panel":"Expand panel"))
    get("growPanel").setAttribute("aria-expanded",String(on))
    Voice.dock(on)
    get("growPanel").innerHTML=svg(on?"M3 9h6V3m6 0v6h6M3 15h6v6m6 0v-6h6":"M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6")
  }
  function expanded(){
    return get("growPanel").getAttribute("aria-expanded")==="true"
  }
  function resize(open:boolean){
    expand(open)
    show(lastTab)
  }
  export function dismissOutside(target:Element|null){
    if(!expanded()||!target?.closest(".layout")||target.closest(".left"))return false
    window.cancelPanelPress()
    resize(false)
    return true
  }
  export function show(current:Section){
    expand(current!=="connectionPanel"&&expanded())
    get("growPanel").hidden=current==="connectionPanel"
    if(current!=="market")Market.leave()
    if(current!=="connectionPanel")lastTab=current
    for(const [panel,tab] of Object.entries(tabs)){
      const selected=current===panel
      get(panel).hidden=!selected
      get(tab).classList.toggle("current",selected)
      get(tab).setAttribute(panel==="connectionPanel"?"aria-expanded":"aria-pressed",String(selected))
    }
    if(current!=="connectionPanel"){
      const strip=get("tabStrip"),tab=get(tabs[current])
      const a=strip.getBoundingClientRect(),b=tab.getBoundingClientRect()
      strip.scrollLeft+=Math.min(0,b.left-a.left)+Math.max(0,b.right-a.right)
    }
    if(current==="market")Market.draw()
    if(current==="ships")ShipGuide.draw()
    if(current==="mine")Mining.draw()
    if(current==="plans")Blueprints.draw()
    if(current==="missions")Missions.draw()
    if(current==="journal")Journal.draw()
  }
  export function relabel(){
    if(!get("connectionPanel").hidden)return
    show(lastTab)
  }
  export function mount(){
    get(tabs.market).onclick=()=>show("market")
    get(tabs.ships).onclick=()=>show("ships")
    get("growPanel").onclick=()=>resize(!expanded())
    get(tabs.mine).onclick=()=>show("mine")
    get(tabs.plans).onclick=()=>show("plans")
    get(tabs.missions).onclick=()=>show("missions")
    get(tabs.journal).onclick=()=>show("journal")
    get(tabs.connectionPanel).onclick=()=>show(get("connectionPanel").hidden?"connectionPanel":lastTab)
    show("journal")
  }
  export function element<K extends keyof HTMLElementTagNameMap>(tag:K,cls:string,text=""){
    const e=document.createElement(tag);e.className=cls;e.textContent=GameText.unstyle(text);return e
  }
  export function btn(label:string,cls:string,fn:()=>void,accessible=label){
    const b=element("button",cls,label);b.type="button";b.onclick=fn
    if(accessible)b.setAttribute("aria-label",GameText.unstyle(accessible))
    return b
  }
  // Navigation retains the whole touch target. Only static paths go into SVG.
  const linkIcons={
    accepted:"M4 5h3m4 0h10M4 12h3m4 0h10M4 19h3m4 0h10",
    objectives:"M19.7 12a7.7 7.7 0 1 1-15.4 0 7.7 7.7 0 1 1 15.4 0M12 1v6m0 10v6M1 12h6m10 0h6M13 12a1 1 0 1 1-2 0 1 1 0 1 1 2 0",
    brief:"M5 2h10l4.5 4.5V22H5zM14.5 2v5H19M8.7 11h7m-7 4h7m-7 3h4",
    rep:"M3 5.2 12 2l9 3.2v8.5L12 22l-9-8.3zM7 10l5-3 5 3m-10 4 5-3 5 3",
    plans:"M3 7l9-5 9 5-9 5zM3 7v10l9 5 9-5V7m-9 5v10M7 5l9 5",
    history:"M3 10a9 9 0 1 1 2 8M3 5v5h5m4-3v6l4 2",
    site:"M20 10c0 5-8 12-8 12S4 15 4 10a8 8 0 1 1 16 0M15 10a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
    back:""
  }
  export function link(label:string,icon:keyof typeof linkIcons,fn:()=>void,accessible=label,cls=""){
    const back=icon==="back"
    const b=btn(label,"navLink"+(back?" navBack":"")+(cls?" "+cls:""),fn,accessible)
    if(!back)b.insertAdjacentHTML("afterbegin",svg(linkIcons[icon]))
    b.insertAdjacentHTML("beforeend",'<svg class="navArrows" aria-hidden="true" viewBox="0 0 20 20"><path d="m3 4 6 6-6 6"/><path d="m10 4 6 6-6 6"/></svg>')
    return b
  }
  export function toggle(label:string,cls:string,expanded:boolean,change:()=>void,accessible=label){
    const b=btn(label,cls+" disclosure",change,accessible)
    b.setAttribute("aria-expanded",String(expanded))
    return b
  }
  // Bind the virtual keyboard to the same editor used by touch. No OS key events.
  const editors=new WeakMap<HTMLElement,{value:string,edit:(v:string)=>void}>()
  export function editor(board:HTMLElement,value:string,edit:(v:string)=>void){
    editors.set(board,{value,edit})
  }
  export function interact(op:string,name:string){
    const norm=(s:string)=>s.replace(/\s+/g," ").trim().toLowerCase()
    const area=get("tabStrip").closest(".left")!
    const controls=[...area.querySelectorAll<HTMLButtonElement>("button"),button("settings")]
      .filter(b=>b.getClientRects().length&&b.id!=="configure")
    const describe=(b:HTMLButtonElement)=>({
      id:b.id,label:b.getAttribute("aria-label")||b.innerText.trim(),text:b.innerText.trim().replace(/\s+/g," "),
      description:b.getAttribute("aria-description")||undefined,
      disabled:b.disabled,selected:b.getAttribute("aria-pressed")==="true"||b.classList.contains("selected")
    })
    const active=()=>[...area.querySelectorAll<HTMLElement>(".mineKeys,.uxPad")].find(el=>el.getClientRects().length)
    const lists=[...area.querySelectorAll<HTMLElement>(".touchList")].filter(el=>el.getClientRects().length)
    const panel=[...area.querySelectorAll<HTMLElement>(":scope > div")].find(el=>!el.hidden)?.id
    const response={shown:true,view:panel}
    if(op==="inputs")return {...response,controls:controls.map(describe),typing:!!active(),
      scroll:lists.map(l=>({offset:l.scrollTop,max:l.scrollHeight-l.clientHeight}))}
    const input=active(),store=input&&editors.get(input)
    if(op==="scroll"){
      if(lists.length!==1)return {shown:false}
      const box=lists[0],max=box.scrollHeight-box.clientHeight
      const delta=Number(name)
      const where:Record<string,number>={up:box.scrollTop-box.clientHeight*.85,down:box.scrollTop+box.clientHeight*.85,top:0,bottom:max}
      if(!Object.hasOwn(where,norm(name))&&!isFinite(delta))return {shown:false}
      box.scrollTop=where[norm(name)]??(box.scrollTop+delta)
      box.dispatchEvent(new Event("scroll"))
      return {...response,offset:box.scrollTop}
    }
    if(op==="type"||op==="key"&&store&&["backspace","clear","space"].includes(norm(name))){
      if(!store||name.length>54)return {shown:false}
      store.edit(op==="type"?name:norm(name)==="clear"?"":norm(name)==="space"?store.value+" ":store.value.slice(0,-1))
      return response
    }
    if(op==="tap"||op==="key"){
      const query=norm(name)
      if(!query)return {shown:false}
      let matches=controls.filter(b=>b.id&&norm(b.id)===query)
      if(!matches.length)matches=controls.filter(b=>[describe(b).label,describe(b).text].some(v=>norm(v)===query))
      if(op==="key"&&query==="enter"){
        matches=controls.filter(b=>b.classList.contains("uxApply")||b.closest(".mineActions")&&b.classList.contains("selected"))
      }else if(op==="key"&&query==="escape"){
        matches=controls.filter(b=>b.closest(".mineTyping")&&b===b.parentElement?.firstElementChild||b.classList.contains("navBack")||b.innerText.startsWith("← "))
      }
      if(matches.length!==1||matches[0].disabled)return {shown:false}
      const target=matches[0]
      target.click()
      return {...response,pressed:describe(target).label}
    }
    return {shown:false}
  }
  let qwerty=false
  export function setKeyboardLayout(next:boolean){
    if(qwerty===next)return
    qwerty=next
    // Keep an open search and its draft, including UEX's local picker state.
    window.cancelPanelPress()
    for(const board of document.querySelectorAll<HTMLElement>(".mineKeys")){
      const current=editors.get(board)
      if(current)fillKeys(board,current.value,current.edit)
    }
  }
  function fillKeys(board:HTMLElement,draft:string,edit:(s:string)=>void){
    board.replaceChildren()
    board.dataset.layout=qwerty?"qwerty":"azerty"
    const rows=qwerty?["QWERTYUIOP","ASDFGHJKL","ZXCVBNM"]:["AZERTYUIOP","QSDFGHJKLM","WXCVBN"]
    for(const row of ["1234567890",...rows]){
      for(const letter of row){
        board.append(btn(letter,"",()=>edit((draft+letter).slice(0,54))))
      }
    }
    board.append(btn(tr("Space"),"wide",()=>{if(draft&&draft.length<54)edit(draft+" ")}),
      btn(tr("Delete"),"wide",()=>edit(draft.slice(0,-1)),tr("Backspace")))
  }
  export function keys(draft:string,edit:(s:string)=>void){
    const board=element("div","mineKeys")
    editor(board,draft,edit)
    fillKeys(board,draft,edit)
    return board
  }
}
