// All geometry is local. Only the pulse cadence, never a waveform, comes from the game.
namespace Dials {
  const personal=[
    ["health","#58e4bf","M9 3h6v6h6v6h-6v6H9v-6H3V9h6Z"],
    ["oxygen","#78ddff","M12 2v8m0-2-4 5m4-5 4 5M9 6C5 7 2 14 2 18c0 3 3 3 7 1V6ZM15 6c4 1 7 8 7 12 0 3-3 3-7 1Z"],
    ["water","#5cb9ff","M12 2C10 6 5 10 5 15a7 7 0 0 0 14 0C19 10 14 6 12 2ZM5 15q3-2 7 0t7 0"],
    ["food","#b1df8d","M12 22V10m0 1q-5-5 0-10 5 5 0 10Zm0 5Q5 16 4 8q7 1 8 8Zm0 5q-7 0-8-6 7 1 8 6Zm0-5q7 0 8-8-7 1-8 8Zm0 5q7 0 8-6-7 1-8 6Z"],
    ["pulse","#7ff4ff","M12 21C9 18 2 13 2 8a5.5 5.5 0 0 1 10-3 5.5 5.5 0 0 1 10 3c0 5-7 10-10 13ZM3 12h5l2-4 3 8 2-4h6"],
    ["temp","#ffcb91","M9 14V5a3 3 0 0 1 6 0v9a5 5 0 1 1-6 0ZM12 9v9m6-13h3m-3 4h2m-2 4h3"],
    ["air","#71ebdb","M3 8h9a3 3 0 1 0-3-3M2 12h17a3 3 0 1 0-3-3M5 16h10a3 3 0 1 1-3 3"],
    ["peace","#96c1ff","M12 2 3 6v5q1 7 9 11 8-4 9-11V6Z"]
  ]
  const ship=[
    ["hull","#76e9cd","m12 2 9 5v10l-9 5-9-5V7ZM3 7l9 5 9-5m-9 5v10M7 5l9 5"],
    ["shield","#76ceff","M12 2 3 5v6q1 7 9 11 8-4 9-11V5ZM12 6 7 8v3q1 4 5 7 4-3 5-7V8Z"],
    ["boost","#7ff4ff","m4 10 8-7 8 7m-16 5 8-7 8 7m-16 5 8-7 8 7"],
    ["life","#70e2cc","M4 8a9 9 0 0 1 16 0M4 16a9 9 0 0 0 16 0M2 12h5l2-4 3 9 3-11 2 6h5"],
    ["hydrogen","#6bd6ff","M7 5h10v16H7ZM9 2h6v3m-8 4h10M7 17h10M4 7v11m16-11v11"],
    ["quantum","#b09eff","m12 2 8 10-8 10-8-10Zm0 0-3 10 3 10 3-10Zm-8 10h16"],
    ["decoy","#ffce8b","M12 3v4m-2 3H6m8 0h4m-8-3L7 4m7 3 3-3m-5 9v8m-3-8-5 6m11-6 5 6"],
    ["noise","#88baff","M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14M8 8a6 6 0 0 0 0 8m8-8a6 6 0 0 1 0 8M12 10a2 2 0 1 0 0 4 2 2 0 1 0 0-4Z"]
  ]
  const feetIcons=["M12 2v3m0 14v3M2 12h3m14 0h3M5 5l2 2m10 10 2 2M5 19l2-2M17 7l2-2M7 12a5 5 0 1 0 10 0 5 5 0 1 0-10 0",
    "M12 2v14m-6-6 6 6 6-6M3 20h18","M3 18a10 10 0 1 1 18 0ZM12 14l5-6M6 12h1m5-7v2m6 5h1","M20 6H5a2 2 0 0 0-2 2v11h17v-5m0-4V6H6l10-4v4m5 4h-7v4h7Z"]
  const flightIcons=["M3 17a10 10 0 1 1 18 0M12 14l6-6M6 19h12","m2 19 6-8 4 5 3-4 7 7H2ZM12 2v8M9 7l3 3 3-3",
    "M12 3v18M6 9l6-6 6 6M6 15l6 6 6-6","M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20Zm5 5-3 7-7 3 3-7Z",
    "M3 3v15h18M7 13h3l3-6 4 7 4-5","M2 18l7-9 3 4 4-9 6 14H2ZM15 4h4"]
  let context:boolean|undefined
  const beat="h13q4-6 8 0h8l3 3 4-15 5 23 4-11h11q7-10 14 0h20"
  const pulse='<svg class="trace" viewBox="0 0 270 28" aria-hidden="true" preserveAspectRatio="none"><path d="M0 15'+beat.repeat(4)+'"/></svg>'
  export function configure(foot:boolean){
    if(foot===context)return
    get("g4").classList.remove("beating")
    context=foot
    ;(foot?personal:ship).forEach(([kind,color,icon],i)=>{
      const el=get("g"+i)
      el.dataset.sensor=kind
      el.style.setProperty("--accent",color)
      el.querySelector(".emblem")!.innerHTML=svg(icon)
      const track=el.querySelector<HTMLElement>(".track")!
      track.innerHTML=kind==="pulse"?pulse:kind==="temp"?"<b></b>":"<i></i>"
    })
    for(let i=0;i<6;i++){
      const path=(foot?feetIcons:flightIcons)[i]
      get("icon"+i).innerHTML=path?svg(path):""
      get("tape"+i).replaceChildren()
      get("tape"+i).removeAttribute("data-value")
    }
  }
  // Apply colour only to the ship image. The low end of the ramp stays navy
  // for the embedded grid. Bright edges keep their luminance and highlights.
  export const hullFilter=`<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>
    <filter id="hullTint" color-interpolation-filters="sRGB" x="0%" y="0%" width="100%" height="100%">
      <feColorMatrix type="matrix" values=".10 .58 .32 0 0 .10 .58 .32 0 0 .10 .58 .32 0 0 0 0 0 1 0"/>
      <feComponentTransfer result="tint">
        <feFuncR id="hullR" type="table"/><feFuncG id="hullG" type="table"/><feFuncB id="hullB" type="table"/>
      </feComponentTransfer>
      <feComposite id="hullBlend" operator="arithmetic" in="SourceGraphic" in2="tint" k2="1" k3="0"/>
    </filter>
  </defs></svg>`
  let previousHull=-1
  export function hull(value?:number){
    const percent=valid(value)?Math.round(Math.max(0,Math.min(1,value))*100):100
    if(percent===previousHull)return
    previousHull=percent
    const image=get("image")
    if(percent===100){image.style.removeProperty("filter");return}
    const mix=Math.min(1,(100-percent)/50)
    const heat=Math.min(1,Math.max(0,(50-percent)/35))
    const yellow=[1,.81,.19],red=[1,.16,.18]
    const ramps=[[.008,.032],[.019,.084],[.039,.17]]
    for(const [i,channel] of ["R","G","B"].entries()){
      const c=yellow[i]+heat*(red[i]-yellow[i])
      const row=[...ramps[i],c*.36,c*.55,c*.72,c*.89,c,c*.72+.28,c*.32+.68]
      get("hull"+channel).setAttribute("tableValues",row.join(" "))
    }
    const blend=get("hullBlend")
    blend.setAttribute("k2",String(1-mix));blend.setAttribute("k3",String(mix))
    image.style.filter="url(#hullTint)"
  }
  function conditionColor(value:number){
    const stops=[[255,63,76],[255,121,68],[255,203,87],[177,228,108],[81,230,158]]
    const scaled=value*4,index=Math.min(3,Math.floor(scaled))
    const rgb=stops[index].map((v,i)=>Math.round(v+(stops[index+1][i]-v)*(scaled-index)))
    return "rgb("+rgb.join(",")+")"
  }
  export function hydrationPercent(fraction?:number){
    if(!valid(fraction))return "—"
    // Preserve exact integer readings such as 29/100 despite binary rounding.
    return String(Math.floor((Math.min(1,Math.max(0,fraction))+Number.EPSILON)*100))
  }
  const boostRed=25,boostBlink=20
  // Keep the displayed integer on the same side of each threshold as the reading.
  export function boostPercent(fraction:number){
    const percent=fraction*100
    const limit=percent<boostBlink?boostBlink:boostRed
    return percent<limit&&Math.round(percent)===limit?"<"+limit:num(percent)
  }
  export function pulseReading(rate?:number){
    const data=get("root").dataset
    if(!valid(rate)){
      delete data.pulse
      return "—"
    }
    const tone=rate<90?"normal":rate<=170?"medium":"high"
    if(data.pulse!==tone)data.pulse=tone
    // Keep a fractional reading on the same side of each threshold as its colour.
    return num(rate<90?Math.min(rate,89):rate>170?Math.max(rate,171):rate)
  }
  let boostKey="",reserve:number|undefined,lastBoost=0,boostTimer=0
  export function boost(ship:string,amount?:number){
    const el=get("g2"),now=performance.now()
    const previous=reserve
    reserve=amount
    const reset=!ship||ship!==boostKey||now-lastBoost>1100
    boostKey=ship;lastBoost=now
    if(reset||!valid(previous)||!valid(amount)){
      clearTimeout(boostTimer)
      delete el.dataset.flow
      return
    }
    if(previous===amount)return
    el.dataset.flow=amount<previous?"drain":"refill"
    clearTimeout(boostTimer)
    boostTimer=window.setTimeout(()=>{delete el.dataset.flow},550)
  }
  export function pilotHealth(value?:number){
    const color=valid(value)?conditionColor(Math.max(0,Math.min(value,1))):""
    get("pv0").style.color=color
    get("pu0").style.color=color
  }
  export function level(i:number,fraction?:number,count?:number,stock?:number){
    const el=get("g"+i)
    const amount=valid(fraction)?Math.max(0,Math.min(1,fraction)):0
    el.style.setProperty("--level",100*amount+"%")
    if(i===0&&valid(fraction))el.style.setProperty("--condition",conditionColor(amount))
    const isBoost=el.dataset.sensor==="boost"
    el.classList.toggle("low",valid(fraction)&&fraction<(isBoost?boostRed/100:.2))
    el.classList.toggle("critical",isBoost&&valid(fraction)&&fraction<boostBlink/100)
    el.classList.toggle("plain",!valid(fraction))
    el.classList.toggle("unknown",get("n"+i).textContent==="—")
    el.classList.toggle("negative",["NO","OFF","NON"].includes(get("n"+i).textContent||""))
    const pieces=!context&&i>=6&&!valid(count)&&valid(stock)&&stock>0&&stock<=96?stock:0
    el.classList.toggle("units",pieces>0)
    if(pieces){
      el.style.setProperty("--pieces",String(pieces))
      el.style.setProperty("--pitch",100/pieces+"%")
    }
    if(valid(count)&&count>0)el.style.setProperty("--step",100/Math.min(96,count)+"%")
    else el.style.removeProperty("--step")
  }
  // A lower, consecutive reading is evidence of consumption. Never animate a
  // command request, the first reading after a gap, or a switch to another ship.
  let previous:number[]=[]
  let identity="",seen=0
  const stopFx:(()=>void)[]=[]
  function burst(i:number,spent:number){
    stopFx[i]?.()
    const el=get("g"+(6+i))
    const flash=LeftPanel.element("div","cmFlash")
    flash.setAttribute("aria-hidden","true")
    const rays=i?3:12
    for(let n=0;n<rays;n++){
      const spark=LeftPanel.element("i","")
      spark.style.setProperty("--angle",n*30+"deg")
      spark.style.setProperty("--delay",(i?n*135:(n%3)*53)+"ms")
      flash.append(spark)
    }
    const change=LeftPanel.element("b","cmSpent","−"+spent)
    get("n"+(6+i)).before(change)
    el.append(flash)
    const timeout=setTimeout(stop,1260)
    function stop(){
      clearTimeout(timeout)
      flash.remove();change.remove()
      stopFx[i]=()=>{}
    }
    stopFx[i]=stop
  }
  export function countermeasures(ship:string,decoys?:number,noise?:number){
    const now=performance.now()
    const reset=!ship||ship!==identity||now-seen>1100
    const values=[decoys,noise]
    for(let i=0;i<2;i++){
      const value=values[i],old=previous[i]
      if(reset||!valid(value)||value<0||!Number.isInteger(value)){
        stopFx[i]?.()
      }else if(Number.isFinite(old)&&value<old){
        burst(i,old-value)
      }else if(value>old)stopFx[i]?.()
      previous[i]=valid(value)&&Number.isInteger(value)&&value>=0?value:NaN
    }
    identity=ship;seen=now
  }
  export function vitals(rate?:number,temp?:number){
    const beat=get("g4")
    const live=valid(rate)&&rate>0&&rate<=600
    beat.classList.toggle("beating",live)
    if(live&&beat.dataset.rate!==String(rate)){
      beat.dataset.rate=String(rate)
      beat.style.setProperty("--period",60/rate+"s")
    }
    // Temperature strip is a display scale of 30–44 °C. Always show the actual number.
    get("g5").style.setProperty("--temp",valid(temp)?Math.min(100,Math.max(0,(temp-30)*100/14))+"%":"0%")
  }
  const compass=["N","NE","E","SE","S","SW","W","NW"]
  export function flight(values:(number|undefined)[]){
    const gSpan=Math.max(5,...values.slice(4).map(n=>valid(n)?Math.ceil(Math.abs(n)/5)*5:0))
    values.forEach((value,i)=>{
      const tape=get("tape"+i)
      const span=i>=4?gSpan:0
      const key=valid(value)?value.toFixed(2)+"/"+span:""
      if(tape.dataset.value===key)return
      tape.dataset.value=key
      if(!valid(value)){tape.replaceChildren();return}
      let art=""
      if(i===3){
        const angle=(value%360+360)%360
        for(let tick=Math.floor(angle/5)-9;tick<=Math.floor(angle/5)+10;tick++){
          const x=(90+(tick*5-angle)*2).toFixed(2)
          if(tick%9===0&&Number(x)>10&&Number(x)<170)art+='<text x="'+x+'" y="19">'+compass[(tick/9+8)%8]+'</text>'
          else art+='<path d="M'+x+' 21v-'+(tick%3?5:10)+'"/>'
        }
        art+='<path class="needle" d="M85 0h10l-5 7Z"/>'
      }else if(i===0||i===1){
        // Moving speed and radar altitude scales. Neither requires a guessed maximum.
        const unit=i===0?5:20
        const base=Math.floor(value/unit)
        for(let j=-10;j<=11;j++){
          const t=base+j
          if(t<0&&value>=0)continue
          const x=(90+(t-value/unit)*9).toFixed(1)
          art+='<path d="M'+x+' 21v-'+(t%5?6:14)+'"/>'
        }
        art+=i===0?'<path class="needle" d="M85 0h10l-5 7Z"/>':'<path class="needle" d="M90 1v18m-5-5 5 5 5-5M60 21h60"/>'
      }else{
        const extent=i===2?Math.max(10,Math.ceil(Math.abs(value)/10)*10):span
        const x=90+value/extent*85
        art='<path d="M5 13h170M90 2v20M5 7v12m42.5-9v6m85 0v-6M175 7v12"/>'
        art+='<path class="scaleFill" d="M90 13H'+x+'"/>'
        if(i===2)art+='<path class="needle" d="M1 1l4 4 4-4M171 5l4-4 4 4"/>'
        if(i===5)art+='<path class="needle" d="M'+x+' 2v20"/>'
      }
      tape.innerHTML='<svg viewBox="0 0 180 24" aria-hidden="true">'+art+'</svg>'
    })
  }
}
