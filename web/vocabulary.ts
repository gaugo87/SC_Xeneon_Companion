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
  // Search ship names only. Model numbers, generation markers and short variant
  // codes must match exactly. Spoken word order and catalogue punctuation can vary.
  function shipWords(s:string):string[]{
    const roman=["i","ii","iii","iv","v","vi","vii","viii","ix","x"]
    const name=s.normalize("NFD").toLowerCase().replace(/[\p{M}.'’]/gu,"")
      .replace(/\b(?:mk|mark)\s*([ivx]+|\d+)\b/g,(_,n:string)=>" mk"+(roman.indexOf(n)+1||n)+" ")
    return name.match(/mk\d+|[a-z]+|\d+/g)??[]
  }
  function sound(word:string){
    return word.replace(/ph/g,"f").replace(/th/g,"t").replace(/c(?=[eiy])/g,"s")
      .replace(/ch/g,"sh").replace(/qu|ck|c/g,"k").replace(/au/g,"o")
      .replace(/ou/g,"u").replace(/[ae]n/g,"an").replace(/y/g,"i").replace(/(.)\1+/g,"$1")
  }
  function similarity(a:string,b:string){
    if(a===b)return 1
    if(Math.min(a.length,b.length)<4||/\d/.test(a+b))return 0
    const p=sound(a),q=sound(b)
    const cost=Math.min(edits(a,b)/Math.max(a.length,b.length),edits(p,q)/Math.max(p.length,q.length))
    // Sharing the opening syllable helps separate similar-sounding endings.
    return 1-cost*(p.slice(0,3)===q.slice(0,3) ? .78 : 1)
  }
  export function ships<T extends {name:string,key:string}>(request:string,rows:T[],spoken:boolean){
    const terms=shipWords(request),id=key(request)
    if(!terms.length||request.length>100)return []
    const exact=rows.filter(s=>key(s.name)===id||key(s.key)===id)
    if(exact.length)return exact
    const code=rows.filter(s=>{
      const base=s.key.replace(/_GS$/,"")
      return key(base)===id||key(base.slice(base.indexOf("_")+1))===id
    })
    if(code.length)return code
    const ranked:{row:T,score:number,complete:boolean}[]=[]
    for(const row of rows){
      const words=shipWords(row.name),brand=words[0]
      if(words.length<terms.length)continue
      // Consume exact tokens first so a near match cannot steal a model code.
      const pending=terms.filter(t=>{
        const i=words.indexOf(t)
        if(i<0)return true
        words.splice(i,1)
        return false
      })
      if(pending.length&&!spoken)continue
      let score=1
      for(const token of pending){
        const scores=words.map(w=>similarity(token,w)),best=Math.max(...scores)
        score=Math.min(score,best)
        if(score<.69)break
        words.splice(scores.indexOf(best),1)
      }
      if(score<.69)continue
      const complete=!words.length||words.length===1&&words[0]===brand&&
        (brand===key(row.key.split("_")[0])||catalogueBrands.has(row.name.split(" ")[0].toLowerCase()))
      ranked.push({row,score,complete})
    }
    if(!ranked.length)return []
    ranked.sort((a,b)=>b.score-a.score||Number(b.complete)-Number(a.complete))
    const best=ranked[0]
    // A close tie stays selectable. Never pick an arbitrary variant by list order.
    return ranked.filter(x=>best.score-x.score<.08&&(!best.complete||x.complete)).map(x=>x.row)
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
