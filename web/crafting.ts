// Material quality belongs to an ingredient slot, not to the recipe as a whole.
namespace Crafting {
  type Range=[number,number,number,number]
  type Curve={key:string,ranges:Range[],inverse:boolean,additive:boolean}
  export type Data={slots:Curve[][],base:Record<string,number>}
  type Slot={material:Blueprints.Material,effects:Curve[],min:number,q:number}
  type Reading={curve:Curve,value:number|null,count:number}
  const {btn,element}=LeftPanel
  const format=(n:number,digits=2)=>n.toLocaleString(Locale.tag(),{maximumFractionDigits:digits})
  const signed=(n:number)=>(n>0?"+":n<0?"−":"")+format(Math.abs(n),3)
  const titles:Record<string,string>={
    Weapon_Recoil_Kick:"Recoil kick",Weapon_Recoil_Handling:"Recoil handling",
    Weapon_Recoil_Smoothness:"Recoil smoothness",Weapon_FireRate:"Fire rate",Weapon_Damage:"Damage / projectile",
    Weapon_Tractor_FullStrengthDist:"Full force range",Weapon_Tractor_MaxDist:"Beam range",
    Weapon_Tractor_MaxVolume:"Max. volume",Weapon_Tractor_Force:"Beam force",
    Health_MaxHealth:"Integrity",Armor_TemperatureMax:"Heat resistance",Armor_TemperatureMin:"Cold resistance",
    Armor_DamageMitigation:"Damage mitigation",Armor_RadiationDissipation:"Radiation dissipation",
    Weapon_HullScraping_Efficiency:"Scraping efficiency",Weapon_HullScraping_Radius:"Scraping radius",
    Weapon_HullScraping_Speed:"Scraping speed",Radar_MinAimAssistDistance:"Min. assist range",
    Radar_MaxAimAssistDistance:"Max. assist range",Quantum_Speed:"Quantum speed",
    Quantum_FuelRequirement:"Quantum fuel use",ItemResource_CoolantGeneration:"Cooling output",
    Shield_MaxHealth:"Shield strength",ItemResource_PowerGeneration:"Power pips"
  }
  const glyphs:Record<string,string>={
    Weapon_Recoil_Kick:"M3 19h18M5 15l4-4 3 2 7-9m-6 0h6v6",
    Weapon_FireRate:"M5 6l5 6-5 6m7-12 5 6-5 6M2 12h3m12 0h4",
    Weapon_Damage:"M5 12a7 7 0 1 1 14 0 7 7 0 1 1-14 0M2 12h5m5-10v5m5 5h5m-10 5v5M11 12h2"
  }
  const priority=["Weapon_Recoil_Kick","Weapon_FireRate","Weapon_Damage"]
  // Decorative slot markers, drawn locally like the instrument icons.
  const crystals=[
    "M4 26 9 12 23 5 35 13 40 27 25 38 12 35ZM9 12 18 19 23 5 29 18 35 13M4 26 18 19 12 35M18 19 29 18 40 27 25 38 18 19M29 18 25 38",
    "M7 29 5 15 12 11 17 16 23 3 31 9 28 22 35 16 40 21 29 37 16 40ZM7 29 12 20 5 15M12 11 12 20 16 40 17 16 25 12 23 3M25 12 31 9M25 12 21 36 28 22 34 24 40 21M34 24 29 37",
    "M3 26 11 14 19 13 25 5 33 12 41 16 38 31 21 39 9 35ZM3 26 15 24 11 14M15 24 19 13 30 18 33 12M30 18 41 16M30 18 27 28 38 31M27 28 21 39 15 24 27 28M15 24 9 35",
    "M4 21 15 6 30 6 40 21 26 39 16 39ZM4 21H40M15 6 12 21 16 39M30 6 32 21 26 39M12 21 22 6 32 21 21 39Z"
  ]
  function rank(k:string){
    const n=priority.indexOf(k)
    return n>=0?n:k.startsWith("Weapon_Recoil_")?4:3
  }
  // DataCore intervals are inclusive. Never extrapolate below a defined range.
  function sample(c:Curve,q:number){
    const part=c.ranges.find(([lo,hi])=>lo<=q&&q<=hi)
    if(!part)return null
    const [lo,hi,a,b]=part
    return lo===hi?a:a+(b-a)*(q-lo)/(hi-lo)
  }
  function calculate(slots:Slot[]){
    const metrics=new Map<string,Reading>()
    for(const slot of slots)for(const curve of slot.effects){
      const current=sample(curve,slot.q),prev=metrics.get(curve.key)
      const combined=prev==null?current:
        current==null||prev.value==null||prev.curve.additive!==curve.additive?null:
        curve.additive?prev.value+current:prev.value*current
      metrics.set(curve.key,{curve,value:combined,count:(prev?.count??0)+1})
    }
    return [...metrics.values()].sort((a,b)=>rank(a.curve.key)-rank(b.curve.key))
  }

  // The non-activating Windows panel forwards pointer coordinates, not native input events.
  let drag:{id:number,rail:HTMLElement,set:(n:number)=>void}|undefined
  const rails=new WeakMap<HTMLElement,(n:number)=>void>()
  export function cancel(){drag=undefined}
  export function begin(target:Element|null,id:number,x:number){
    if(drag){cancel();return true}
    const rail=target?.closest<HTMLElement>(".craftRail")
    const set=rail&&rails.get(rail)
    if(!rail||!set)return false
    drag={id,rail,set}
    return move(id,x)
  }
  export function move(id:number,x:number,finish=false){
    if(!drag||drag.id!==id)return false
    const {rail,set}=drag
    const rect=rail.getBoundingClientRect()
    if(finish||!rect.width)cancel()
    if(rect.width>0){
      const pad=rail.firstElementChild!.getBoundingClientRect().width/2
      set(Math.max(0,Math.min(1,(x-rect.left-pad)/Math.max(1,rect.width-2*pad))))
    }
    return true
  }
  export function create(data:Data,materials:Blueprints.Material[],choices:{take:number,options:number}[]){
    // A flat simulation cannot select an alternative on the player's behalf.
    if(choices.length||!Array.isArray(data.slots)||data.slots.length!==materials.length)return
    const slots:Slot[]=[]
    for(const [i,effects] of data.slots.entries()){
      if(!Array.isArray(effects)||!effects.every(c=>Object.hasOwn(titles,c.key)&&Array.isArray(c.ranges)))return
      if(!effects.length)continue
      const material=materials[i],min=Math.max(0,Math.ceil(material.quality??0))
      if(material.optional||min>1000)return
      slots.push({material,effects,min,q:Math.max(min,500)})
    }
    if(slots.length&&slots.length<=4&&calculate(slots).length<=5)return new Simulator(slots,data.base)
  }

  export class Simulator {
    constructor(private slots:Slot[],private base:Record<string,number>){}
    draw(parent:HTMLElement){
      const host=element("section","craft")
      const head=element("div","craftHead"),metrics=element("div","craftMetrics")
      const traits=element("div","craftTraits"),list=element("div","craftInputs")
      const note=element("div","craftNote")
      const refreshers:(()=>void)[]=[]
      const readings=calculate(this.slots)
      const outputs=readings.map(({curve},i)=>{
        const k=curve.key,box=element("div","craftMetric")
        const name=element("div","craftName",tr(titles[k]))
        if(i<3&&glyphs[k])name.insertAdjacentHTML("afterbegin",svg(glyphs[k]))
        const value=element("strong",""),change=element("span","craftDelta")
        box.append(name)
        if(i<3)box.append(value)
        box.append(change)
        ;(i<3?metrics:traits).append(box)
        return (v:number|null)=>{
          if(v==null){value.textContent="—";change.textContent="—";change.removeAttribute("data-tone");return}
          const rawDelta=curve.additive?v:(v-1)*100
          const d=Math.round((curve.inverse?-rawDelta:rawDelta)*1000)/1000
          const gain=k==="Weapon_Recoil_Kick"||k==="Quantum_FuelRequirement"?-d:d
          const base=this.base[k]
          const delta=signed(d)+(curve.additive?"":" %")
          change.dataset.tone=gain>0?"gain":gain<0?"loss":"even"
          if(i>=3){change.textContent=delta;return}
          value.replaceChildren()
          if(Number.isFinite(base)){
            value.append(format(curve.additive?base+v:base*v))
            if(k==="Weapon_FireRate")value.append(element("small","",tr("RPM")))
          }else if(!curve.additive)value.append("×"+format(v,4))
          else value.append(delta)
          change.textContent=curve.additive&&!Number.isFinite(base)?tr("Change"):delta
        }
      })
      const refresh=()=>{
        for(const update of refreshers)update()
        calculate(this.slots).forEach(({value},i)=>outputs[i](value))
      }
      head.append(element("strong","",tr("Crafting simulator")),
        btn(tr("Reset to Q 500"),"craftReset",()=>{
          for(const s of this.slots)s.q=Math.max(500,s.min)
          refresh()
        }))
      traits.hidden=outputs.length<=3
      note.textContent=readings.some(r=>r.count>1)?tr("Estimate · Multipliers combined per stat"):tr("Estimated stats · Adjust quality or tap a value")
      for(const [i,s] of this.slots.entries()){
        const row=element("div","craftMaterial")
        const title=element("div","craftResource"),m=s.material
        const unit=m.unit==="standardCargoUnits"?"SCU":m.unit==="unité"?tr("pcs"):m.unit
        title.append(element("strong","",m.name),element("small","",(m.quantity==null?"—":format(m.quantity,6))+" "+unit))
        const rail=element("div","craftRail"),thumb=element("div","craftThumb")
        rail.setAttribute("role","slider");rail.setAttribute("aria-label",m.name)
        rail.setAttribute("aria-valuemin",String(s.min));rail.setAttribute("aria-valuemax","1000")
        rail.append(thumb)
        rails.set(rail,t=>{s.q=s.min+Math.round(t*(1000-s.min));refresh()})
        const number=btn("","craftNumber",()=>this.keypad(host,i,refresh),tr("Quality")+" · "+m.name)
        const resource=element("div","craftSource")
        if(m.name.length<=13)resource.innerHTML=svg(crystals[i],44)
        resource.append(title);row.append(resource,rail,number)
        refreshers.push(()=>{
          rail.setAttribute("aria-valuenow",String(s.q))
          rail.style.setProperty("--q",String(s.min===1000?1:(s.q-s.min)/(1000-s.min)))
          number.textContent="Q "+s.q
        })
        list.append(row)
      }
      host.append(head,metrics,traits,list,note);parent.append(host)
      refresh()
    }
    private keypad(host:HTMLElement,index:number,refresh:()=>void){
      const shade=element("div","craftShade"),pad=element("div","craftPad")
      const {material,min,q}=this.slots[index]
      const title=element("div","craftPadTitle")
      title.append(element("strong","",material.name),element("small","",tr("Quality")+" "+min+" – 1000"))
      let draft=String(q),replace=true
      const display=element("strong","craftDisplay",draft)
      const apply=(next:boolean)=>{
        if(!valid())return
        this.slots[index].q=Number(draft);shade.remove();refresh()
        if(next)this.keypad(host,index+1,refresh)
      }
      const valid=()=>draft!==""&&Number(draft)>=min&&Number(draft)<=1000
      const confirm=btn(tr("Apply"),"",()=>apply(false)),next=btn(tr("Next"),"",()=>apply(true))
      const sync=()=>{
        display.textContent=draft||"—"
        confirm.disabled=next.disabled=!valid()
        display.classList.toggle("alert",!valid())
      }
      const adjust=(by:number)=>{
        draft=String(Math.max(min,Math.min(1000,Number(draft)+by)))
        replace=true;sync()
      }
      const field=element("div","craftPadField")
      field.append(btn("−","",()=>adjust(-1)),display,btn("+","",()=>adjust(1)))
      const keys=element("div","craftPadKeys")
      for(const key of "123456789C0⌫")keys.append(btn(key,"",()=>{
        if(key==="C")draft=""
        else if(key==="⌫")draft=draft.slice(0,-1)
        else if(replace||draft.length<4)draft=String(Number((replace?"":draft)+key))
        replace=false;sync()
      }))
      const actions=element("div","craftPadActions")
      actions.append(btn(tr("Cancel"),"",()=>shade.remove()))
      if(index+1<this.slots.length)actions.append(next)
      actions.append(confirm)
      pad.append(title,field,keys,actions);shade.append(pad);host.append(shade)
    }
  }
}
