"""Headless UI checks. Synthetic data only. No external API or game needed."""
import os
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
from assist_feedback import STUB

DATA = r"""
const old=__TAURI__.core.invoke
const now=Date.now()/1000
window.fetches=[]
const tables={
  commodities:[{name:"Torite (Ore)",id:1,is_raw:1,slug:"torite-ore"},{name:"Torite",id:2,is_raw:0,slug:"torite"}],
  ore:[{terminal_name:"Levski",price_sell:20,star_system_name:"Nyx",date_modified:now-80}],
  prices:["Nyx","Stanton","Pyro"].map((s,i)=>({
    id_terminal:i===2?4:i+1,id_commodity:2,commodity_name:"Torite",star_system_name:s,terminal_name:"Station "+i,price_sell:i+2,price_buy:i+1,date_modified:now-[10,86400,432000][i]
  })),
  vehicles:[{id:10,name:"Cargo",uuid:"v",scu:64}],
  terminals:[{id:1,name:"A",type:"commodity"},{id:2,name:"TDD - Trade and Development Division - Area 18",nickname:"TDD Area 18",city_name:"Area 18",star_system_name:"Stanton",type:"commodity"},{id:3,name:"IO North Tower - Area 18",city_name:"Area 18",star_system_name:"Stanton",type:"commodity"}],
  routes:[{code:"abc",id_commodity:2,commodity_name:"Torite",price_origin:8379,price_destination:11000,
    distance:113,scu_origin:200,scu_destination:61,origin_terminal_name:"A",destination_terminal_name:"B",
    origin_star_system_name:"Nyx",destination_star_system_name:"Pyro",id_terminal_destination:2}],
  commodities_prices_all:[{id_commodity:2,id_terminal:1,price_buy:8379,date_modified:now-10},
    {id_commodity:2,id_terminal:2,commodity_name:"Torite",price_sell:11000,date_modified:now-100000},
    {id_commodity:3,id_terminal:2,commodity_name:"Food",price_buy:40,scu_buy:150,date_modified:now-100},
    {id_commodity:4,id_terminal:3,commodity_name:"Water",price_sell:45,date_modified:now-100}],
  categories:[{id:23,section:"Systems",name:"Shield Generators"}],
  items_prices_all:[{id_category:23,item_uuid:"shield",item_name:"Palisade",id_item:1,price_buy:3000,terminal_name:"Shop",id_terminal:1},
    {id_category:23,item_uuid:"wrong",item_name:"Large",id_item:2,price_buy:2000,terminal_name:"Shop",id_terminal:1}],
  items:[{id:1,slug:"palisade"}]
}
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="mining")return {build:"1",deposits:[{name:"Torite (Ore)",mode:"SpaceShip_Mineables",base:3900,rocks:3,rs:11700}],sites:[]}
  if(method==="uex_catalog")return args.ship?[{kind:"Shield",min:1,max:1,restricted:false}]:
    {ships:[["Fixture","v","Cargo"]],items:[["shield","Shield",null,1,1,"Ind/1/A Palisade"],["wrong","Shield",null,3,1,"Ind/3/A Large"]]}
  if(method==="uex"){
    fetches.push(args.kind)
    if(args.kind==="routes"&&window.emptyOnce){
      window.emptyOnce=false
      return {data:null,issue:"empty",stamp:0,expires:0,until:Date.now()+550}
    }
    const issue=window.issue||""
    return {data:tables[args.kind]||[],issue,stamp:Date.now()-40000,expires:Date.now()+10000,until:Date.now()+1000}
  }
  if(method==="uex_browser"){window.browserArgs=args;return}
  if(method==="navigation_request")return window.req
  if(method==="navigation_result"){window.result=args.result;return}
  return old(method,args)
}
window.gotoView=(name,query="",opt={})=>{
  window.req={name,query,...opt}
  return window.companionNavigate(1)
}
"""

def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion/dev/desktop/dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        p = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        p.on("pageerror", lambda exc: errors.append(str(exc)))
        p.add_init_script(STUB + DATA)
        p.goto((dist / "index.html").as_uri())
        p.wait_for_selector("#tabMine")
        p.evaluate("gotoView('mining','Torite')")
        assert p.evaluate("result.signatures[0].rs") == 11700
        assert p.evaluate("fetches.length") == 0
        original = p.locator("article").bounding_box()
        assert abs(original["x"] - 2560 * .285) < 1
        assert abs(original["width"] - 2560 * .45) < 1
        assert abs(original["x"] + original["width"] - 2560 * .735) < 1
        click = lambda name: p.get_by_text(name, exact=True).last.click()
        p.locator("#mine .mineReturn .navLink", has_text="UEX · Prices").click()
        expect(p.locator(".uxLine")).to_contain_text(["Levski"])
        click("Refined")
        expect(p.locator(".uxLine strong")).to_have_text(["Station 2", "Station 1", "Station 0"])
        for cls in ["old","middle","recent"]:
            expect(p.locator(".uxLine .uxAge."+cls)).to_have_count(1)
        click("Buy")
        expect(p.locator(".uxLine strong")).to_have_text(["Station 0", "Station 1", "Station 2"])
        p.locator(".uxChoice",has_text="Nyx").click()
        expect(p.locator(".uxLine")).to_have_count(1)
        assert p.evaluate("fetches.length") == 3
        click("Browser")
        assert p.evaluate("browserArgs.slug") == "torite"
        p.locator("#growPanel").click()
        assert p.locator("article").bounding_box()==original
        wide = p.locator(".left.expanded")
        expect(wide).to_have_count(1)
        # Inside the extension, then outside on the ship, then on a real control.
        p.evaluate("panelTap(3,true,.42,.8);panelTap(3,false,.42,.8)")
        expect(wide).to_have_count(1)
        p.evaluate("panelTap(4,true,.60,.40);panelTap(4,false,.60,.40)")
        expect(wide).to_have_count(0)
        expect(p.locator(".uxLine strong")).to_have_text(["Station 0"])
        p.locator("#growPanel").click()
        expect(p.locator("#ctl-g-safe")).to_be_enabled()
        p.evaluate("tap('g-safe')")
        expect(wide).to_have_count(0)
        assert not p.evaluate("commands")
        p.locator("#growPanel").click()
        p.locator(".uxBack").click()
        expect(wide).to_have_count(1)
        expect(p.locator(".mineReturn")).to_contain_text("Torite")
        p.evaluate("window.emptyOnce=true;gotoView('routes','A',{to:'TDD Area 18',ship:'Cargo',budget:500000,expand:true})")
        expect(p.locator("#marketStatus")).to_contain_text("UEX returned no routes")
        expect(p.locator("button.uxRoute .uxGross")).to_have_text("+154,639")
        assert p.evaluate("fetches.filter(x=>x==='routes').length")==2
        p.locator("button.uxRoute").click()
        expect(p.locator(".uxDetail")).to_contain_text("59 / 64")
        expect(p.locator(".uxDetail .uxAge")).to_have_count(2)
        click("Browser")
        assert p.evaluate("browserArgs")==dict(section="routes",slug="abc")
        p.locator(".uxShipBar .uxField").last.click()
        click("Unlimited")
        expect(p.locator(".uxShipBar")).to_contain_text("Unlimited")
        expect(p.locator("button.uxRoute")).to_contain_text("61")
        p.evaluate("gotoView('routes','A',{ship:'Cargo',budget:0})")
        expect(p.locator("button.uxRoute")).to_have_count(0)
        expect(p.locator(".uxHint")).to_contain_text("Set your trading budget")
        p.evaluate("gotoView('routes','A',{ship:'Cargo'})")
        expect(p.locator("button.uxRoute")).to_contain_text("61")
        p.evaluate("gotoView('equipment')")
        expect(wide).to_have_count(1)
        p.locator("#growPanel").click()
        expect(wide).to_have_count(0)
        expect(p.locator(".uxShip")).to_have_text("All ships")
        expect(p.locator(".uxEquip strong")).to_have_text(["Large","Palisade"])
        click("Routes")
        expect(p.locator(".uxShip")).to_contain_text("Cargo")
        p.evaluate("gotoView('routes','A',{scu:12,budget:500000})")
        expect(p.locator(".uxShip")).to_have_text("No ship")
        expect(p.locator("button.uxRoute")).to_contain_text("12")
        p.evaluate("gotoView('equipment','',{ship:'Cargo',category:'Shield',family:'Industrial',grade:'A'})")
        expect(p.locator(".uxShip")).to_contain_text("Cargo")
        expect(p.locator(".uxEquip strong")).to_have_text(["Palisade"])
        p.evaluate("gotoView('equipment','Large')")
        expect(p.locator(".uxShip")).to_have_text("All ships")
        expect(p.locator(".uxShip")).to_have_attribute("aria-pressed","false")
        expect(p.locator(".uxEquip strong")).to_have_text(["Large"])
        p.evaluate("gotoView('equipment','',{ship:'Cargo'})")
        expect(p.locator(".uxEquip strong")).to_have_text(["Palisade"])
        p.locator(".inlineField").first.click()
        click("Industrial")
        p.locator(".inlineField").last.click()
        click("A")
        p.locator(".uxEquip").click()
        click("Browser")
        assert p.evaluate("browserArgs.slug")=="palisade"
        p.evaluate("gotoView('prices','Torite')")
        p.locator(".uxChoice",has_text="Stanton").click()
        click("Station 1")
        expect(p.locator(".uxStock strong")).to_have_text(["Torite"])
        click("Terminal sells")
        expect(p.locator(".uxStock strong")).to_have_text(["Food","Torite"])
        p.locator(".uxLink",has_text="Back").click()
        expect(p.locator(".uxChoice.picked")).to_have_text(["Refined","Sell","Stanton"])
        expect(p.locator(".uxPrice strong")).to_have_text(["Station 1"])
        p.locator(".uxSearch").click()
        p.evaluate("LeftPanel.interact('type','area18')")
        expect(p.locator(".uxSuggestion")).to_have_count(3)
        click("Area 18")
        expect(p.locator(".uxStock strong")).to_have_text(["Torite","Water"])
        p.locator("#growPanel").click()
        expect(p.locator(".uxSplit .uxVenue")).to_have_count(2)
        p.evaluate("gotoView('prices','TDD Area18',{buy:true})")
        expect(p.locator(".uxStock strong")).to_have_text(["Food","Torite"])
        p.evaluate("gotoView('prices','Area18')")
        expect(p.locator(".uxStock strong")).to_have_text(["Torite","Water"])
        p.evaluate("gotoView('equipment')")
        p.evaluate("sample.language='fr'")
        expect(p.locator(".uxFooter button")).to_have_text("Navigateur")
        expect(p.locator(".uxTab.picked")).to_have_text("Équipement")
        p.locator("#tabJournal").click()
        p.evaluate("""() => {
          const s=document.getElementById("tabStrip");s.style.maxWidth='320rem'
          panelTap(3,true,0.085,0.13);panelMove(3,0.04,0.13);panelTap(3,false,0.04,0.13)
        }""")
        assert p.evaluate("document.getElementById('tabStrip').scrollLeft>0")
        expect(p.locator("#journal")).to_be_visible()
        for issue, text in [("server","UEX rate limit"),("client","Companion rate limit")]:
            p.reload()
            p.wait_for_selector("#tabUEX")
            p.evaluate("issue='"+issue+"';gotoView('prices','Torite (Ore)')")
            expect(p.locator("#marketStatus")).to_contain_text(text)
            expect(p.locator("#marketStatus")).to_contain_text("Cached")
            expect(p.locator(".uxLine")).to_contain_text(["Levski"])
        assert not errors, errors
        assert not p.evaluate("commands")
        browser.close()
        print("UEX and local navigation passed")

if __name__ == "__main__":
    main()
