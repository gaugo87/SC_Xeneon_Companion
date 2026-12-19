// Optional INI texts are for display only. Keep the original objectives for
// matching brief variables, tracking progress and grouping journal events.
namespace ObjectiveText {
  type Index={pairs:[string,string,string][],families:Record<string,string>,scopes:Record<string,string[]>}
  type Template={parts:string[],slots:string[]}
  type Pattern=Template&{key:string,translation:Template,specificity:number}
  let index:Index|undefined,context="",generation=0,build=""
  const fixed=new Map<string,Pattern[]>(),dynamic:Pattern[]=[]
  const cache=new Map<string,string>()
  const token=/~mission\(([\w.]+)(?:\|[^)]*)?\)|%(?:ls|[sdiu])/gi
  const plain=GameText.label

  function split(text:string){
    const parts:string[]=[],slots:string[]=[]
    let pos=0,ordinal=0
    for(const match of text.matchAll(token)){
      parts.push(text.slice(pos,match.index))
      slots.push(match[1]?.toLowerCase()??"%"+ordinal++)
      pos=match.index!+match[0].length
    }
    parts.push(text.slice(pos))
    return {parts,slots}
  }
  function compile([name,source,target]:Index["pairs"][number]){
    const raw=plain(source),local=plain(target)
    if(!raw||!local||/[<>\u0001\u0002]/.test(local))return
    const {parts,slots}=split(raw),translated=split(local)
    // Translations may reorder arguments, but must preserve every value.
    if(slots.length>12||slots.length!==translated.slots.length||
      [...slots].sort().join("|")!==[...translated.slots].sort().join("|")||
      [...parts,...translated.parts].some(p=>/~\w+\(/.test(p)))return
    const key=name.replace(/,(?:p|\d+)$/i,"")
    const specificity=parts.join("").trim().length
    if(!specificity)return
    const rule={key,parts,slots,translation:translated,specificity}
    if(slots.length)dynamic.push(rule)
    else{
      if(!fixed.has(raw))fixed.set(raw,[])
      fixed.get(raw)!.push(rule)
    }
  }

  // Match literal delimiters, never a regular expression derived from INI data.
  function fill(rule:Pattern,line:string){
    const {parts,slots,translation}=rule
    if(!slots.length)return translation.parts[0]
    if(!line.startsWith(parts[0])||!line.endsWith(parts[slots.length]))return
    let pos=parts[0].length
    const values=new Map<string,string>()
    for(const [i,name] of slots.entries()){
      const sep=parts[i+1]
      let end=line.length-sep.length
      if(i+1<slots.length){
        if(!sep.trim())return
        end=line.indexOf(sep,pos)
        if(end<0||end!==line.lastIndexOf(sep))return
      }
      if(end<=pos)return
      const value=line.slice(pos,end).trim()
      if(!value||values.has(name)&&values.get(name)!==value)return
      values.set(name,value)
      pos=end+sep.length
    }
    let result=translation.parts[0]
    translation.slots.forEach((name,i)=>{result+=values.get(name)!+translation.parts[i+1]})
    return result
  }

  function match(id:string,line:string){
    const family=index!.families[id.replace(/[{}]/g,"").toLowerCase()]??""
    const scope=index!.scopes[family]??[]
    const prefix=family.replace(/^ContractTemplate\./,"").split("_")[0].toLowerCase()
    // Prefer exact static lines, then the most literal template. Ties use
    // the contract's declared keys, its family, then shared travel strings.
    // Two different translations with equal evidence stay in the game language.
    let best=-1,result:string|undefined
    for(const rule of fixed.get(line)??dynamic){
      const value=fill(rule,line)
      if(!value)continue
      const related=!!prefix&&rule.key.startsWith(prefix+"_")
      const priority=scope.includes(rule.key)?3:related?2:rule.key.startsWith("travelobjective_")?1:0
      const score=rule.specificity*10+priority*2+Number(rule.key.includes("_short"))
      if(score>best){best=score;result=value}
      else if(score===best&&result!==value)result=undefined
    }
    return result
  }

  // Some HUD counters arrive as literal format strings even in the game log.
  // Never substitute the count of completed contract steps for a wave counter.
  const unfilled=/%(?:ls|[sdiu])\b/gi
  function readable(text:string){
    const label=plain(text)
    if(!label.includes("%"))return label
    if(/^Vagues (?:vaincues|détruites)\s*:\s*%ls$/i.test(label))return "Repousser les vagues ennemies"
    if(/^Waves (?:Defeated|Destroyed)\s*:\s*%ls$/i.test(label))return "Repel enemy waves"
    return label.replace(unfilled,"—")
  }

  export function display(text:string,id:string,version:string){
    if(!index||!text||version!==build||text.length>2048)return readable(text)
    const key=id+"\0"+text
    if(!cache.has(key)){
      if(cache.size>=2048)cache.clear()
      cache.set(key,readable(match(id,plain(text))??text))
    }
    return cache.get(key)!
  }

  export function update(v:Snapshot,channel:Channel,version:string|null){
    const expected=version&&(!v.channel||v.game_build===version)?version:""
    const next=[channel,expected,v.brief_revision].join("/")
    if(next===context)return
    context=next;build=expected
    const serial=++generation
    const redraw=()=>{
      if(!get("journal").hidden)Journal.draw()
      if(!get("missions").hidden)Missions.draw()
    }
    const previous=index
    index=undefined;fixed.clear();dynamic.length=0;cache.clear()
    if(previous)redraw()
    if(!expected)return
    invoke<Index|null>("objective_texts",{channel,expected}).then(data=>{
      if(serial!==generation||!data?.pairs?.length)return
      data.pairs.forEach(compile)
      index=data
      redraw()
    }).catch(()=>{}) // An absent or older cache leaves the original text visible.
  }
}
