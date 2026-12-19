// Compare spoken search terms against the relevant catalogue, never against game actions.
// The check runs locally. Only an unresolved tie needs a short follow-up.
namespace Vocabulary {
  export type Match={value:string,choices?:string[]}
  const key=(s:string)=>s.normalize("NFD").toLowerCase().replace(/[^a-z0-9]/g,"")
  function edits(a:string,b:string){
    let prev=Array.from({length:b.length+1},(_,i)=>i),before=prev
    for(let i=1;i<=a.length;i++){
      const row=[i]
      for(let j=1;j<=b.length;j++){
        row[j]=Math.min(row[j-1]+1,prev[j]+1,prev[j-1]+Number(a[i-1]!==b[j-1]))
        if(i>1&&j>1&&a[i-1]===b[j-2]&&a[i-2]===b[j-1])row[j]=Math.min(row[j],before[j-2]+1)
      }
      before=prev;prev=row
    }
    return prev[b.length]
  }
  export function match(value:string,names:Iterable<string>,ore=false):Match{
    const query=key(value)
    if(!query||/^\d+$/.test(query))return {value}
    const options=new Map<string,string>()
    for(const name of names){
      if(!name)continue
      const k=key(name)
      if(k===query)return {value:name}
      if(k&&!options.has(k))options.set(k,name)
    }
    if(ore&&/^(thorite|totorite)$/.test(query)&&options.has("torite"))return {value:options.get("torite")!}
    // Preserve generic terms, partial names, model numbers, grades and RS signatures.
    if(query.length<5||query.length>64||[...options.keys()].some(k=>k.includes(query)))return {value}
    const max=query.length>=9?2:1, digits=query.replace(/\D/g,"")
    let best=max+1, choices:string[]=[]
    for(const [k,name] of options){
      if(Math.abs(k.length-query.length)>max||k.replace(/\D/g,"")!==digits)continue
      const distance=edits(k,query)
      if(distance>max||distance>best)continue
      if(distance<best){best=distance;choices=[]}
      choices.push(name)
    }
    if(choices.length===1)return {value:choices[0]}
    return choices.length?{value,choices:choices.slice(0,3).map(s=>s.slice(0,72))}:{value}
  }
}
