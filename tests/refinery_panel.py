"""Synthetic game frames and OCR results. No game, personal logs or UEX connection."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright
from assist_feedback import STUB
from mining_panel import MINING
from settings_panel import PREFS
from uex_panel import DATA


FRAMES = r"""
const bridge=__TAURI__.core.invoke
sample.frame.actor.state.location.hierarchy.push({display_name:"Levski"})
window.events=[]
window.popups=[]
window.captures=[]
window.scanRS="◇ 3 400"
window.alertNow=null
window.renewals=0
window.settingsChange=changes=>{
 const key="mining.scans.v1"
 localStorage[key]=JSON.stringify({...JSON.parse(localStorage.getItem(key)||"{}"),...changes})
 window.dispatchEvent(new StorageEvent("storage",{key}))
}
sample.frame.actor.state.uec_balance=10000
tables.refineries_yields=[-3,8,null].map((value,i)=>({value,commodity_name:"Gold (Ore)",
  city_name:["ARC-L4","Levski","Other"][i],star_system_name:"Nyx",date_modified:now}))
tables.terminals[0].city_name="Levski"
tables.terminals[0].star_system_name="Nyx"
const pixel='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII='
__TAURI__.core.invoke=async(method,args)=>{
 if(method==="mining"){
   const data=await bridge(method,args)
   data.miners=["Fixture"]
   data.deposits.push(ore('Lindinium (Ore)',3400,1,'a'))
   data.deposits.push(ore('Tungsten (Ore)',3400,1,'a','substantial'))
   for(const [name,base] of [["Iron (Ore)",4270],["Ice (Raw)",4300]])
     for(const count of [1,4,5,6])data.deposits.push(ore(name,base,count,"a"))
   return data
 }
 if(method==="refinery_events")return structuredClone(events)
 if(method==="dismiss_alert"){window.alertNow=null;return}
 if(method==="show_alert"){
   if(args.signature&&window.alertNow?.signature===args.signature)window.renewals++
   else popups.push({...args,frameNumber:captures.length})
   window.alertNow=args
   return
 }
 if(method==="scan_game"){
   if(!["preview","signal"].includes(args.kind))throw Error("Unexpected terminal capture")
   captures.push(args.kind)
   const lines=[window.scanRS]
   const passes=args.kind==='signal'&&window.variants?window.variants:[lines]
   return {size:[1920,1080],at:Date.now(),image:args.kind==='signal'?null:pixel,
     passes:passes.map(pass=>pass.map((text,i)=>({text,x:12,y:i*25})))}
 }
 return bridge(method,args)
}
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.set_default_timeout(5000)
        page.add_init_script(STUB + DATA + MINING + FRAMES)
        page.goto((dist / "index.html").as_uri())

        def snap(selector,name):
            if out := os.environ.get("PREVIEW_DIR"):
                page.locator(selector).screenshot(path=str(Path(out) / (name+".png")))

        def tap(name):
            page.get_by_role("button", name=name, exact=True).evaluate("""b=>{
                const r=b.getBoundingClientRect(),x=(r.x+r.width/2)/innerWidth,y=(r.y+r.height/2)/innerHeight
                window.panelTap(1,true,x,y);window.panelTap(1,false,x,y)
            }""")

        tap("Mining")
        tap("Gold · Ship")
        snap("#mine","mineral")
        tap("UEX · Refineries")
        expect(page.locator(".uxList .uxYield")).to_have_count(3)
        expect(page.locator(".uxList .uxYield").first).to_contain_text("+8 %")
        expect(page.locator(".uxList .uxYield").last).to_contain_text("—")
        snap("#market","refineries")
        tap("Routes")
        expect(page.locator(".uxRoute")).not_to_have_count(0)
        expect(page.locator(".uxShipBar + .uxBar .uxField").first).to_contain_text("Last known area")
        page.evaluate("sample.frame.actor.state.location.hierarchy.pop()")
        tap("← Mining")
        expect(page.locator(".mineGrid")).to_be_visible()
        tap("‹  Back")
        expect(page.get_by_role("button",name="Refinery orders",exact=True)).to_have_count(0)
        page.evaluate("""events.push([new Date().toISOString(),"Levski",1])""")
        expect(page.locator("#scanNotice")).to_contain_text("Levski")
        expect(page.locator("#scanNotice")).to_have_count(0,timeout=6500)
        assert "signal" not in page.evaluate("captures")
        page.evaluate("settingsChange({enabled:true,detached:true})")
        page.wait_for_function("popups.length===1",timeout=8500)
        assert page.evaluate("popups[0].title")=="Lindinium ×1"
        assert page.evaluate("popups[0].signature")==3400
        assert page.evaluate("popups[0].detail")=="Tungsten"
        page.wait_for_function("renewals>=1")
        assert page.evaluate("popups.length")==1
        # A conflicting pair is never announced. Agreement across the two
        # contrasts needs just one frame, even after re-acquiring a contact.
        page.evaluate("""window.variants=[["3400"],["3600"]];captures.length=0""")
        page.wait_for_function("captures.length>=4")
        assert page.evaluate("popups.length")==1
        page.evaluate("""window.variants=[["◇ 3 400"],["3400"]];captures.length=0""")
        page.wait_for_function("popups.length===2")
        assert page.evaluate("popups[1].frameNumber")==1, page.evaluate("popups")
        # Even stable readings with thousands separators must stay silent
        # when the local catalogue cannot identify a unique primary ore.
        for unknown in ["99999","99,999","99 999","99.999"]:
            page.evaluate("v=>{window.variants=[[v],[v]];captures.length=0}",unknown)
            page.wait_for_function("captures.length>=4")
            assert page.evaluate("popups.length")==2
        page.evaluate("""window.variants=[["3400","3400"],[]];captures.length=0""")
        page.wait_for_function("popups.length===3")
        assert page.evaluate("popups[2].frameNumber")==2, page.evaluate("popups")
        for i,(signal,title) in enumerate([("8,540","Iron ×2?"),("12,900","Ice ×3?"),
                                          ("17,080","Iron ×4")],4):
            page.evaluate("v=>{window.variants=[[v],[v]];captures.length=0}",signal)
            page.wait_for_function(f"popups.length==={i}",timeout=3000)
            msg=page.evaluate("popups.at(-1)")
            assert msg["title"]==title and msg["signature"]==int(signal.replace(",","")) and not msg["detail"],msg
            assert msg["frameNumber"]==1
        page.evaluate('window.variants=[["8,540"],["8540"]];settingsChange({detached:false,wallet:true})')
        notice=page.locator("#scanNotice.ore")
        expect(notice.locator("strong")).to_have_text("Iron ×2?")
        expect(notice.locator("small")).to_have_text("RS 8540")
        expect(notice.locator("span")).to_have_count(0)
        assert notice.evaluate("""n=>{
            const [a,b]=n.children
            return b.offsetTop>=a.offsetTop+a.offsetHeight &&
              parseFloat(getComputedStyle(b).fontSize)<parseFloat(getComputedStyle(a).fontSize)
        }""")
        snap("#scanNotice","iron-rs")
        page.evaluate("""window.variants=[["3,400"],["3400"]]""")
        expect(notice.locator("strong")).to_have_text("Lindinium ×1")
        expect(notice.locator("small")).to_have_text("RS 3400")
        expect(notice.locator("span")).to_have_text("Tungsten")
        snap("#scanNotice","lindinium-rs")
        # A detached pin can be an OCR word "2" or "9". Never display the
        # concatenated six-digit reading as a rock.
        page.evaluate("""window.variants=[["2 17,080"],["9 17,080"]]""")
        expect(notice.locator("strong")).to_have_text("Iron ×4")
        expect(notice.locator("small")).to_have_text("RS 17080")
        expect(notice.locator("span")).to_have_count(0)
        # Keep the ore on top beyond the old three-second expiry.
        page.evaluate('sample.frame.actor.state.uec_balance+=1250')
        page.wait_for_timeout(350)
        page.evaluate('events.push([new Date().toISOString(),"ARC-L1",2])')
        page.wait_for_timeout(3500)
        expect(notice.locator("small")).to_have_text("RS 17080")
        page.evaluate('window.variants=[["910,800"],["910,800"]];captures.length=0')
        page.wait_for_function("captures.length>=4")
        expect(notice).to_have_count(0)
        alert=page.locator("#scanNotice")
        expect(alert).to_contain_text("+1,250 aUEC")
        expect(alert).to_contain_text("ARC-L1",timeout=6500)
        expect(alert).to_contain_text("2 Refinery orders completed")
        page.evaluate("sample.frame.actor.state.uec_balance-=25")
        expect(alert).to_contain_text("−25 aUEC",timeout=6500)
        # Alert already in progress resumes after the pinned rock.
        page.evaluate('window.variants=[["3,400"],["3400"]]')
        expect(notice).to_contain_text("Lindinium")
        page.evaluate('window.variants=[["99,999"],["99,999"]]')
        expect(alert).to_contain_text("−25 aUEC")
        page.evaluate("settingsChange({wallet:false,refinery:false,errors:true})")
        expect(alert).to_have_count(0)
        page.evaluate('sample.session++; sample.frame.actor.state.uec_balance=4000; events.push([new Date().toISOString(),"Muted",1])')
        page.wait_for_timeout(2200)
        expect(alert).to_have_count(0)
        page.evaluate('sample.status="Signal lost"')
        expect(alert).to_contain_text("Signal lost")
        page.evaluate('sample.status="Connected";settingsChange({errors:false})')
        expect(alert).to_have_count(0)
        for change in ["sample.frame.vehicle.state.class_name='Freighter'",
                       "sample.frame.vehicle.state.class_name='Fixture';sample.frame.actor.state.locomotion=1",
                       "sample.frame.actor.state.locomotion=3;sample.focus=false"]:
            page.evaluate(change)
            page.wait_for_timeout(350)
            start=page.evaluate("captures.length")
            page.wait_for_timeout(600)
            assert page.evaluate("captures.length")==start
        page.evaluate("sample.focus=true;sample.frame.vehicle.state.signals={radar:3}")
        expect(page.locator("#shipPulse.echo")).to_be_attached()
        snap(".scan","echo")
        page.wait_for_timeout(1650)
        expect(page.locator("#shipPulse.echo")).to_have_count(0)
        page.evaluate("sample.frame.vehicle.state.signals={radar:4,missile:5}")
        expect(page.locator("#shipPulse.incoming")).to_be_attached()
        snap(".scan","incoming")
        page.evaluate("sample.frame.vehicle.state.signals={radar:3}")
        page.wait_for_timeout(350)
        expect(page.locator("#shipPulse.echo")).to_have_count(0)
        settings=browser.new_page(viewport={"width":570,"height":646})
        settings.on("pageerror",lambda e: errors.append(str(e)))
        settings.add_init_script(STUB+DATA+MINING+FRAMES+PREFS+"__TAURI__.window.getCurrentWindow=()=>({label:'settings'});")
        settings.goto((dist/"index.html").as_uri())
        settings.locator("#openNotifications").click()
        expect(settings.locator("#alertPrefs")).to_be_visible()
        expect(settings.locator("#rfrefinery")).to_have_attribute("aria-checked","true")
        expect(settings.locator("#rfwallet")).to_have_attribute("aria-checked","false")
        for code in ["fr","de","es","zh-CN","en"]:
            settings.locator("#language").select_option(code)
            expect(settings.locator("html")).to_have_attribute("lang",code)
            assert settings.locator("#alertArea").evaluate("a=>a.getBoundingClientRect().bottom<=innerHeight")
            assert settings.evaluate("document.getElementById('root').scrollWidth<=innerWidth")
        settings.locator("#rfwallet").click()
        settings.locator("#alertBack").click()
        settings.reload()
        settings.locator("#openNotifications").click()
        expect(settings.locator("#rfwallet")).to_have_attribute("aria-checked","true")
        settings.locator("#openScans").click()
        expect(settings.locator("#rfPrefs")).to_be_visible()
        settings.locator("#rfPreview").click()
        expect(settings.locator("#scanRect")).to_be_visible(timeout=6000)
        pos=settings.locator("#scanRect").bounding_box()
        settings.mouse.move(pos["x"]+2,pos["y"]+2)
        settings.mouse.down()
        settings.mouse.move(pos["x"]+18,pos["y"]+18)
        settings.mouse.up()
        assert settings.evaluate("""JSON.parse(localStorage["mining.scans.v1"]).signal["1920x1080"][1]>.3""")
        assert not errors,errors
        browser.close()
    print("Refinery events, routes, OCR gating, notification queue, settings and calibration passed.")


if __name__=="__main__":
    main()
