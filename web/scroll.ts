// The non-activating Windows surface forwards coordinates to this view.
// Each menu owns its scroll offset. Only long uniform lists are windowed.
namespace PanelScroll {
  type Offset={key:string,top:number}
  type Menu={box:HTMLElement,bar:HTMLElement,thumb:HTMLElement,update:()=>void}
  type Drag={menu:Menu,id:number,x:number,y:number,top:number,bar:boolean,
    moved:boolean,last:number,time:number,velocity:number}
  const menus=new WeakMap<Element,Menu>()
  const positions=new Map<string,Offset>()
  let strip:{id:number,box:HTMLElement,x:number,left:number,moved:boolean}|undefined
  let drag:Drag|undefined,glide=0
  const unit=()=>Math.min(innerWidth/2560,innerHeight/720)
  const max=(box:HTMLElement)=>Math.max(0,box.scrollHeight-box.clientHeight)
  function stop(){
    if(glide)cancelAnimationFrame(glide)
    glide=0
  }
  export function forget(...slots:string[]){
    for(const slot of slots)positions.delete(slot)
  }
  export function list<T>(slot:string,key:string,content:HTMLElement,items:T[],
    create:(item:T)=>HTMLElement,pitch=0){
    const wrap=LeftPanel.element("div","touchMenu")
    const box=LeftPanel.element("div","touchList")
    box.setAttribute("role","region")
    box.setAttribute("aria-label",tr(slot))
    const bar=LeftPanel.element("div","touchTrack")
    const thumb=LeftPanel.element("div","touchThumb")
    bar.setAttribute("aria-hidden","true")
    bar.append(thumb)
    box.append(content);wrap.append(box,bar)
    const old=positions.get(slot)
    const offset=old?.key===key?old:{key,top:0}
    positions.set(slot,offset)
    const virtual=pitch>0&&items.length>60
    let start=-1,end=-1
    if(virtual){
      content.classList.add("windowed")
      content.style.height=(items.length*pitch-5)+"rem"
    }else{
      for(const row of items)content.append(create(row))
    }
    const update=()=>{
      if(!wrap.isConnected||!box.clientHeight)return
      const top=box.scrollTop,h=box.clientHeight
      offset.top=top
      if(virtual){
        const rowPx=pitch*unit()
        const a=Math.max(0,Math.floor(top/rowPx)-6)
        const b=Math.min(items.length,Math.ceil((top+h)/rowPx)+6)
        if(a!==start||b!==end){
          const fragment=document.createDocumentFragment()
          for(let i=a;i<b;i++){
            const item=create(items[i])
            item.style.top=i*pitch+"rem"
            fragment.append(item)
          }
          content.replaceChildren(fragment)
          start=a;end=b
        }
      }
      const limit=max(box)
      const length=Math.min(h,Math.max(45*unit(),h*h/box.scrollHeight))
      bar.hidden=limit<=1
      if(!bar.hidden){
        thumb.style.height=length+"px"
        thumb.style.transform="translateY("+(h-length)*top/limit+"px)"
      }
    }
    const menu={box,bar,thumb,update}
    menus.set(wrap,menu)
    box.addEventListener("scroll",update,{passive:true})
    // Measure after the parent has laid out the header, filters and keyboard.
    queueMicrotask(()=>{
      if(!wrap.isConnected)return
      box.scrollTop=offset.top
      update()
    })
    return wrap
  }
  function lookup(target:Element|null){
    const wrap=target?.closest(".touchMenu")
    return wrap?menus.get(wrap):undefined
  }
  function scroll(menu:Menu,top:number){
    menu.box.scrollTop=top
    menu.update()
  }
  export function cancel(){
    drag?.menu.bar.classList.remove("active")
    drag=undefined;strip=undefined
  }
  export function begin(target:Element|null,id:number,x:number,y:number){
    const m=lookup(target),moving=!!glide
    stop()
    if(drag||strip){cancel();return true}
    const box=target?.closest<HTMLElement>("#tabStrip")
    if(box)strip={id,box,x,left:box.scrollLeft,moved:false}
    if(!m)return false
    const bar=m.bar.contains(target)
    if(bar&&!m.thumb.contains(target)){
      const rect=m.bar.getBoundingClientRect()
      const h=m.thumb.offsetHeight
      scroll(m,(y-rect.top-h/2)/Math.max(1,rect.height-h)*max(m.box))
    }
    drag={menu:m,id,x,y,top:m.box.scrollTop,bar,moved:bar||moving,
      last:y,time:performance.now(),velocity:0}
    if(bar)m.bar.classList.add("active")
    return drag.moved
  }
  export function move(id:number,x:number,y:number){
    if(strip&&strip.id===id){
      if(Math.abs(x-strip.x)>Math.max(5,9*unit()))strip.moved=true
      if(strip.moved)strip.box.scrollLeft=strip.left+strip.x-x
      return strip.moved
    }
    const d=drag
    if(!d||d.id!==id)return false
    if(!d.menu.box.isConnected||!d.menu.box.clientHeight){cancel();return true}
    if(!d.moved&&Math.hypot(x-d.x,y-d.y)<Math.max(5,9*unit()))return false
    d.moved=true
    const {box,bar,thumb}=d.menu
    const ratio=d.bar?max(box)/Math.max(1,bar.clientHeight-thumb.offsetHeight):-1
    scroll(d.menu,d.top+(y-d.y)*ratio)
    const now=performance.now()
    if(y!==d.last){
      const dt=now-d.time
      const speed=(d.last-y)/Math.max(9,dt)
      d.velocity=dt>120?0:d.velocity*0.35+0.65*speed
      d.last=y;d.time=now
    }
    bar.classList.add("active")
    return true
  }
  export function finish(id:number,x:number,y:number){
    if(strip){const moved=strip.id!==id||move(id,x,y);cancel();return moved}
    const d=drag
    if(!d)return false
    if(d.id!==id){cancel();return true}
    const moved=move(id,x,y)
    cancel()
    if(moved&&!d.bar&&performance.now()-d.time<85){
      let velocity=Math.max(-2.8*unit(),Math.min(2.8*unit(),d.velocity))
      let last=performance.now()
      const tick=(now:number)=>{
        glide=0
        const {box}=d.menu
        if(!box.isConnected||!box.clientHeight||Math.abs(velocity)<0.065*unit())return
        const dt=Math.max(1,Math.min(34,now-last));last=now
        const next=box.scrollTop+velocity*dt
        scroll(d.menu,next)
        velocity*=Math.exp(-dt/155)
        if(next>0&&next<max(box))glide=requestAnimationFrame(tick)
      }
      if(Math.abs(velocity)>0.2*unit())glide=requestAnimationFrame(tick)
    }
    return moved
  }
  export function wheel(target:Element|null,delta:number){
    const tabs=target?.closest<HTMLElement>("#tabStrip")
    if(tabs){tabs.scrollLeft-=delta*unit();return}
    const m=lookup(target)
    if(!m||drag)return
    stop()
    scroll(m,m.box.scrollTop-delta*unit())
  }
}
