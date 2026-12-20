// The pulse follows live heart rate. Lung movement illustrates the O2 reserve
// and never represents a measured respiratory rate.
namespace Dials {
  const lungs='<path class="lobes" d="M9.8 7.3C9.8 5.7 8.6 5.1 7.5 6.2C4.3 9.5 2.8 14.8 2.8 18.9C2.8 20.7 3.8 21.3 5.6 20.8L8 20.1Q9.8 19.5 9.8 17.5Z M14.2 7.3C14.2 5.7 15.4 5.1 16.5 6.2C19.7 9.5 21.2 14.8 21.2 18.9C21.2 20.7 20.2 21.3 18.4 20.8L16 20.1Q14.2 19.5 14.2 17.5Z"/>'+
    '<path d="M12 2V9L6.9 14.4M12 9L17.1 14.4"/>'
  const breeze=["M3 8h9a3 3 0 1 0-3-3","M2 12h17a3 3 0 1 0-3-3","M5 16h10a3 3 0 1 1-3 3"]
  const air='<path class="airflow" d="'+breeze.join("")+'"/><g class="wind">'+
    breeze.map(d=>'<path d="'+d+'"/>').join("")+'</g>'+
    '<g class="blocked"><path d="M3 2 21 22" stroke="#071626" stroke-width="4"/><path d="M3 2 21 22" stroke-width="2"/></g>'
  const peace='<g class="inside"><path fill="currentColor" fill-opacity=".13" d="M12 2 3 6v5q1 7 9 11 8-4 9-11V6Z"/>'+
    '<path d="m7.8 11.6 3.1 3.2 5.6-6.1" stroke-width="1.8"/></g>'+
    '<path class="outside" d="M10 2.9 3 6v5q.7 5.8 6.7 9.5M14 2.9 21 6v5q-.7 5.8-6.7 9.5M7.5 11.5h9m-3.5-3.8 3.8 3.8-3.8 3.8"/>'
  // Eight 40-unit periods give both wave layers room to move behind the
  // fixed edge of the fill. Only --level determines the occupied width.
  const surface="M0 4"+"c8 -4 12 -4 20 0s12 4 20 0".repeat(8)+"V16H0Z"
  const water='<i aria-hidden="true"><svg viewBox="0 0 320 14" preserveAspectRatio="none">'+
    '<path d="'+surface+'"/><path d="'+surface+'"/></svg><b></b><b></b><b></b></i>'
  // Successive gaps in the outline and their displaced pixels, in the
  // emblem's 24 × 24 viewBox. A given health level always looks the same.
  const chips=[
    [15,2,2,3,16.5,1.4,1.4],[13,1,2,3,14,5,1],[13,4,3,2,20.7,6.8,1.4],[19,8,4,2,17.7,3.8,1],
    [17,9,3,3,19,10.5,1.5],[14,6,3,3,21.5,9,1],[20,12,3,2,13,2.2,1.3],[13,20,3,2,15,19.5,1.3],
    [11,2,2,2,21,13.2,1.2],[14,17,3,3,11.3,1,1],[18,13,4,3,13.2,8.5,1.3],[12,7,3,2,16.4,16.9,1.3],
    [8,2,3,3,9.2,3.2,1],[2,8,2,3,4.4,7,1],[11,19,3,3,12.5,21.5,1],[16,12,3,4,17.6,14,1.5],
    [12,14,4,4,17.3,10,1.2],[8,6,2,2,6,16.8,1.2],[2,13,3,3,22,5,1.3],[18,16,2,2,15,6.5,1.5]
  ]
  let lostPixels=0
  function healthIcon(el:HTMLElement,percent:number){
    const count=Math.ceil((100-percent)*chips.length/100)
    if(count===lostPixels)return
    lostPixels=count
    const icon=el.querySelector(".emblem")!
    const cross=personal[0][2]
    if(!count){icon.innerHTML=svg(cross);return}
    const rect=(x:number,y:number,w:number,h:number)=>'<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'"/>'
    const damage=chips.slice(0,count)
    icon.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true">'+
      '<mask id="healthChips" stroke="none"><rect width="24" height="24" fill="white"/><g fill="black">'+
      damage.map(([x,y,w,h])=>rect(x,y,w,h)).join("")+'</g></mask>'+
      '<path d="'+cross+'" mask="url(#healthChips)" stroke-linejoin="miter"/>'+
      '<g fill="currentColor" stroke="none">'+damage.map(([,,,,x,y,size])=>rect(x,y,size,size)).join("")+'</g></svg>'
  }
  const personal=[
    ["health","#58e4bf","M9 3h6v6h6v6h-6v6H9v-6H3V9h6Z"],
    ["oxygen","#78ddff",lungs],
    ["water","#5cb9ff","M12 2C10 6 5 10 5 15a7 7 0 0 0 14 0C19 10 14 6 12 2ZM5 15q3-2 7 0t7 0"],
    ["food","#b1df8d","M12 22V10m0 1q-5-5 0-10 5 5 0 10Zm0 5Q5 16 4 8q7 1 8 8Zm0 5q-7 0-8-6 7 1 8 6Zm0-5q7 0 8-8-7 1-8 8Zm0 5q7 0 8-6-7 1-8 6Z"],
    ["pulse","#7ff4ff","M12 21C9 18 2 13 2 8a5.5 5.5 0 0 1 10-3 5.5 5.5 0 0 1 10 3c0 5-7 10-10 13ZM3 12h5l2-4 3 8 2-4h6"],
    ["temp","#ffcb91","M9 14V5a3 3 0 0 1 6 0v9a5 5 0 1 1-6 0ZM12 9v9m6-13h3m-3 4h2m-2 4h3"],
    ["air","#63e9dc",air],
    ["peace","#83d6ff",peace]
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
  const snow="M12 1v22M9 4l3 3 3-3M9 20l3-3 3 3M2.5 6.5l19 11M2.5 17.5l19-11M3 10.5l4-1-1-4m12 13-1-4 4-1m0-3-4-1 1-4m-12 13 1-4-4-1"
  const feetIcons=["M12 2v3m0 14v3M2 12h3m14 0h3M5 5l2 2m10 10 2 2M5 19l2-2M17 7l2-2M7 12a5 5 0 1 0 10 0 5 5 0 1 0-10 0",
    "M3 21h18","M2 19a10 10 0 1 1 20 0H2zm10-13v2M5 10l2 1m12-1-2 1",
    "M10.4 12a1.6 1.6 0 1 0 3.2 0 1.6 1.6 0 1 0-3.2 0M10 15.46a4 4 0 0 0 4 0L17.2 21a10.4 10.4 0 0 1-10.4 0ZM8 12a4 4 0 0 1 2-3.46L6.8 3a10.4 10.4 0 0 0-5.2 9Zm8 0a4 4 0 0 0-2-3.46L17.2 3a10.4 10.4 0 0 1 5.2 9Z",
    "M20 6H5a2 2 0 0 0-2 2v11h17v-5m0-4V6H6l10-4v4m5 4h-7v4h7Z"]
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
    lostPixels=0
    delete get("icon0").dataset.weather
    for(const i of [1,2])delete get("icon"+i).dataset.scale
    get("icon2").classList.remove("vacuum")
    delete get("iv3").parentElement!.dataset.radiation
    ;(foot?personal:ship).forEach(([kind,color,icon],i)=>{
      const el=get("g"+i)
      el.dataset.sensor=kind
      el.style.setProperty("--accent",color)
      el.classList.remove("negative")
      el.querySelector(".emblem")!.innerHTML=kind==="oxygen"||kind==="air"||kind==="peace"?
        '<svg viewBox="0 0 24 24" aria-hidden="true">'+icon+'</svg>':svg(icon)
      const track=el.querySelector<HTMLElement>(".track")!
      track.innerHTML=kind==="pulse"?pulse:kind==="temp"?"<b></b>":kind==="water"?water:"<i></i>"
    })
    for(let i=0;i<6;i++){
      const path=(foot?feetIcons:flightIcons)[i]
      get("icon"+i).innerHTML=path?svg(path):""
      get("tape"+i).replaceChildren()
      get("tape"+i).removeAttribute("data-value")
    }
  }
  export function ambient(temp?:number){
    const icon=get("icon0")
    const weather=!valid(temp)?"unknown":temp<0?"snow":"sun"
    if(icon.dataset.weather!==weather){
      icon.dataset.weather=weather
      icon.innerHTML=svg(weather==="snow"?snow:feetIcons[0])
    }
    return num(temp,1)
  }
  // Only the symbols are scaled. A 1 G arrow is full length and 1 atm
  // points straight up. The readouts always retain the actual measurements.
  export function conditions(gravity?:number,pressure?:number){
    const g=get("icon1"),p=get("icon2")
    const force=valid(gravity)?Math.max(0,Math.min(1,gravity)) : undefined
    const scale=force===undefined?"":force===0?"0":String(Math.max(1,Math.round(force*12)))
    if(g.dataset.scale!==scale){
      g.dataset.scale=scale
      g.innerHTML=svg(!scale?"M5 12h14":feetIcons[1]+(scale==="0"?"":"M12 "+(14-Number(scale))+"V17m-5-5 5 5 5-5"))
    }
    const degrees=valid(pressure)?Math.round(84*(Math.max(0,Math.min(2,pressure))-1)):undefined
    const angle=degrees===undefined?"":String(degrees)
    if(p.dataset.scale!==angle){
      p.dataset.scale=angle
      p.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+feetIcons[2]+'"/>'+
        (degrees===undefined?"":'<path stroke-width="2.1" d="M12 15V8.5" transform="rotate('+angle+' 12 15)"/><circle cx="12" cy="15" r="1.25" fill="currentColor"/>')+'</svg>'
    }
    p.classList.toggle("vacuum",pressure===0)
  }
  // The SDK exposes an ambient rate without a physical unit. A small positive
  // reading must not look like a red zero after rounding to three decimals.
  export function radiation(rate?:number){
    const metric=get("iv3").parentElement!
    const state=!valid(rate)||rate<0?"unknown":rate>0?"detected":"clear"
    if(metric.dataset.radiation!==state)metric.dataset.radiation=state
    return state==="unknown"?"—":valid(rate)&&rate>0&&rate<.001?"<0.001":num(rate,3)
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
  // The HUD display presets are separate from the text notification thresholds.
  // Slots 1/2/3/5 are reused for ship instruments when personal dials are hidden.
  function alertLevel(i:number,level:string){
    const dial=get("g"+i),row=get("pv"+i).parentElement!
    for(const node of [dial,row]){
      const state=node===dial&&!context?"":level
      if(state===(node.dataset.vital??""))continue
      if(state)node.dataset.vital=state
      else delete node.dataset.vital
    }
  }
  export function reserveReading(i:1|2|3,fraction?:number){
    if(!valid(fraction)){alertLevel(i,"");return "—"}
    const [warn,critical]=i===1?[33,13]:[40,25]
    const value=Math.min(100,Math.max(0,fraction*100))
    alertLevel(i,value<=critical?"critical":value<=warn?"warning":"")
    if(i===1&&value>0&&value<1)return "<1"
    // Keep hydration truncated, but never round down across an alert boundary.
    const rounded=i===2?Math.floor(value+Number.EPSILON*100):Math.round(value)
    return String(rounded<value&&(rounded===critical||rounded===warn)?rounded+1:rounded)
  }
  export function bodyReading(temp?:number){
    if(!valid(temp)){alertLevel(5,"");return "—"}
    alertLevel(5,temp<34||temp>39?"critical":temp<36.5||temp>37.5?"warning":"")
    const shown=Number(num(temp,1))
    if((shown===34||shown===36.5)&&temp<shown)return num(shown-.1,1)
    if((shown===39||shown===37.5)&&temp>shown)return num(shown+.1,1)
    return num(shown,1)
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
    if(i===0&&context)healthIcon(el,valid(fraction)?Math.round(amount*100):100)
    if(i===0&&valid(fraction))el.style.setProperty("--condition",conditionColor(amount))
    const isBoost=el.dataset.sensor==="boost"
    if(i===1||i===2){
      const active=!!context&&amount>0&&get("n"+i).textContent!=="0"
      el.classList.toggle("flowing",active)
      if(i===1){
        const oxygen=active?String(Math.round(amount*100)):""
        if(oxygen!==el.dataset.breath){
          el.dataset.breath=oxygen
          // Change speed without jumping to a different phase as telemetry arrives.
          if(active){
            const cycle=1.6+6.4*amount
            el.querySelector(".lobes")?.getAnimations().forEach(a=>a.updatePlaybackRate(8/cycle))
          }
        }
      }
    }
    el.classList.toggle("low",valid(fraction)&&fraction<(isBoost?boostRed/100:.2))
    el.classList.toggle("critical",isBoost&&valid(fraction)&&fraction<boostBlink/100)
    el.classList.toggle("plain",!valid(fraction))
    el.classList.toggle("unknown",get("n"+i).textContent==="—")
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
