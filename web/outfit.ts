// A timestamped observation, separate from live vitals and from the reference model.
namespace OutfitPanel {
  type Report={revision:string,observed:string,image?:string|null,partial:boolean}
  let key="",serial=0,busy=false,next=0,visible=false,report:Report|undefined
  export function paint(){
    const stamp=get("outfitStamp")
    const time=report?.observed.slice(11,16)
    stamp.hidden=!visible||!report?.image
    stamp.textContent=stamp.hidden?"":(report?.partial?tr("Partial outfit · "):"")+tr("Last logged")+(time?" · "+time+" UTC":"")
  }
  // Keep the last decoded observation in memory across seat and operator changes.
  // The host changes the epoch on player change or disconnect, without exposing a name.
  export function update(onFoot:boolean,channel:Channel,build:string|null,epoch:number,off:boolean,aboard:boolean){
    const id=build?[channel,build,epoch,off].join("|"):""
    const changed=id!==key
    if(changed){
      key=id;serial++;next=0;busy=false;report=undefined
    }
    const display=onFoot&&!!id
    if(display&&!visible)next=0
    if(display!==visible||changed){visible=display;paint()}
    const prefetch=aboard&&!off&&!report?.image
    if(id&&(visible||prefetch)&&!busy&&performance.now()>=next){
      busy=true
      const token=++serial
      invoke<Report|null>("outfit",{channel,expected:build,previous:report?.revision??""}).then(async value=>{
        if(token!==serial||!value)return
        if(value.image){
          const ready=new Image()
          ready.src=value.image
          await ready.decode()
          if(token!==serial)return
        }
        report=value
        if(visible){paint();render()}
      }).catch(()=>{
        // A temporary log read or decode failure does not invalidate the last observation.
      }).finally(()=>{
        if(token===serial){busy=false;next=performance.now()+(off||!visible?30000:5000)}
      })
    }
    if(!visible)return undefined
    return report?.image
  }
}
