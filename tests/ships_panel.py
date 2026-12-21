"""Exercise the Ships panel with a simulated seat and a local stock catalogue."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright
from assist_feedback import STUB


SHIPS = r"""
const stock={key:"DRAK_Corsair",name:"Drake Corsair",role:"Expedition",scu:72,
  parts:[["body",15000,true],["wing",76000,false]],stock:{"Test gun":2},shields:120000,
  nav:1025,scm:190,boost:390,pitch:26,yaw:20,roll:44,energy:180,physical:156,em:null,ir:null};
window.lookupCount=0;
const fallback=__TAURI__.core.invoke;
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="model"&&args.className===stock.key)
    return {name:stock.name,build:"1",image:"data:image/svg+xml,"+encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="480" height="451"/>')};
  if(method==="ship_stats"){
    lookupCount++;
    return {ships:[stock,{...stock,key:"DRAK_Clipper_GS",name:"Drake Clipper",em:23743,ir:4529,csZ:24000},
        {...stock,key:"MISC_Hull_B",name:"MISC Hull B",energy:77,physical:67}],
      guns:{s5:{name:"Galdereen",energy:264.62,physical:0,pellets:1},
        klwe_laserrepeater_s1:{name:"CF-117 Bulldog Repeater",energy:47.15,physical:0,pellets:1},
        s3:{name:"Panther",energy:117.64,physical:0,pellets:1},
        multi:{name:"Physical",energy:0,physical:155,pellets:8},
        mixed:{name:"Mixed",energy:50,physical:150,pellets:1}}};
  }
  return fallback(method,args);
};
window.setGuns=(...keys)=>sample.frame.weapons={countermeasures:[],guns:keys.map(
  key=>({key,selected:true,ready:true,powered:true}))};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion/dev/desktop/dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + SHIPS)
        page.goto((dist / "index.html").as_uri())

        def tap(selector):
            page.locator(selector).evaluate("""e => {
                const b=e.getBoundingClientRect();
                const x=(b.x+b.width/2)/innerWidth,y=(b.y+b.height/2)/innerHeight;
                panelTap(1,true,x,y);panelTap(1,false,x,y);
            }""", timeout=2500)

        card = page.locator(".sgRight")
        tap("#tabShips")
        expect(page.locator(".sgShip")).to_have_count(3)
        expect(card).to_have_count(0)
        tap("#ships .mineInput")
        assert page.evaluate("LeftPanel.interact('type','corsair').shown")
        expect(page.locator(".sgShip")).to_have_count(1)
        tap(".sgShip")
        expect(page.locator(".sgHeader strong")).to_have_text("Drake Corsair")
        expect(page.locator(".sgVisual")).to_have_text("")
        projection = page.locator(".sgVisual img")
        expect(projection).to_be_visible()
        # The edge fade belongs to the projection, even in the wider pane.
        for _ in range(2):
            page.wait_for_function("""() => {
                const img = document.querySelector('.sgVisual img')
                return img.naturalHeight && Math.abs(img.width - img.height * img.naturalWidth / img.naturalHeight) < 1
            }""", timeout=2500)
            tap("#growPanel")
        expect(page.locator(".sgStock.sgLoadout small")).to_have_text("Stock guns")
        expect(page.locator(".sgValues strong")).to_have_text(["15,000","91,000","120,000"])
        expect(page.locator(".sgSig")).to_contain_text("EM — · IR — · CS Z —")
        expect(card).to_have_count(0)
        tap(".sgHeader button:last-child")
        expect(page.locator(".sgPart.vital")).to_contain_text("15,000")
        tap(".sgHeader button:first-child")
        tap(".sgLoadout")
        expect(page.locator(".sgPart")).to_contain_text("Test gun")
        tap(".sgHeader button:first-child")
        page.evaluate("setGuns('S5','S5','S5','S5')")
        expect(card.locator(".above")).to_contain_text("+84.62")
        expect(card.locator(".sgCaption")).to_have_text("Deflection check")
        expect(card.locator(".sgCaption svg")).to_have_count(0)
        assert page.evaluate("""() => {
            const title = el => {
                const s = getComputedStyle(el)
                return [s.fontSize, s.fontWeight, s.letterSpacing, s.color].join('/')
            }
            const headers = [...document.querySelectorAll('#ships .sgStock small, #ships .sgRight .sgCaption')]
            return headers.length === 3 && new Set(headers.map(title)).size === 1
        }""")
        def clears_marker():
            return card.locator(".sgScale").evaluate("""e =>
                e.querySelector('i').getBoundingClientRect().right >
                e.querySelector('b').getBoundingClientRect().left""")
        assert clears_marker()
        expect(card).to_contain_text("Your current ship’s weapons")
        expect(card.locator(".sgGun")).to_have_count(1)
        page.evaluate("sample.role='Crew';setGuns('S3','S3','S3','S3')")
        expect(card.locator(".below")).to_contain_text("-62.36")
        assert not clears_marker()
        expect(card).not_to_contain_text("Galdereen")
        result = page.evaluate("ShipGuide.navigate('Affiche-moi les caractéristiques du Corsair')")
        assert result["readyVolley"] == 470.56 and result["perProjectile"][0]["result"] == "Below"
        page.evaluate("setGuns('Multi','Mixed')")
        expect(card.locator(".sgGun")).to_have_count(2)
        expect(card.locator(".below")).to_contain_text("-1")
        expect(card.locator(".neutral")).to_contain_text("Unknown")
        expect(card.locator(".sgScale.unavailable")).to_have_count(1)
        expect(card.locator(".sgScale.unavailable i")).to_have_count(0)
        for field, temp, normal in [("age", 3000, 0), ("game_build", "2", "1")]:
            page.evaluate("([k,v])=>sample[k]=v", [field,temp])
            expect(card).to_have_count(0)
            page.evaluate("([k,v])=>sample[k]=v", [field,normal])
            expect(card).to_be_visible()
        page.evaluate("sample.frame.actor.state.locomotion=1")
        expect(card).to_have_count(0)
        data = page.evaluate("ShipGuide.navigate('DRAK_Clipper')")
        assert data["csZ"] == 24000 and data["em"] == 23743 and data["ir"] == 4529
        assert "estimates" in data["signatureBasis"]
        expect(page.locator(".sgSig")).to_contain_text("EM ≈23.7k · IR ≈4.5k · CS Z 24.0k")
        assert page.locator(".sgSig span").evaluate("e=>e.scrollWidth<=e.clientWidth")
        assert page.evaluate("ShipGuide.navigate('Drake')")["count"] == 2
        expect(page.locator(".sgShip")).to_have_count(2)
        expect(card).to_have_count(0)
        # A seated Ursa driver reports both weapons, but no vehicle state.
        page.evaluate("""() => {
            delete sample.frame.vehicle
            sample.role='Pilot'
            Object.assign(sample.frame.actor.state, {crew_role:1,locomotion:3,
                seat_class:'RSI_Ursa_Rover_SCItem_Seat_Pilot'})
            setGuns('KLWE_LaserRepeater_S1','KLWE_LaserRepeater_S1')
        }""")
        page.evaluate("ShipGuide.navigate('Hull B')")
        expect(card).to_contain_text("Current seat weapons")
        expect(card).to_contain_text("CF-117 Bulldog")
        expect(card.locator(".below")).to_contain_text("-29.85")
        result = page.evaluate("ShipGuide.navigate('Hull B')")
        assert result["perProjectile"][0]["count"] == 2
        assert result["perProjectile"][0]["result"] == "Below"
        assert result["readyVolley"] == 94.30
        page.evaluate("sample.age=2500")
        expect(card).to_have_count(0)
        page.evaluate("sample.age=0;setGuns()")
        expect(card).to_have_count(0)
        page.evaluate("setGuns('KLWE_LaserRepeater_S1')")
        expect(card).to_be_visible()
        page.evaluate("sample.frame.actor.state.locomotion=1")
        expect(card).to_have_count(0)
        expect(page.locator(".sgHeader strong")).to_have_text("MISC Hull B")
        assert page.evaluate("lookupCount===1 && commands.length===0")
        assert not errors, errors
        browser.close()
    print("Ships, stock statistics, seat weapons, per-shot deflection and stale data passed.")


if __name__ == "__main__":
    main()
