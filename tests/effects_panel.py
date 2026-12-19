"""Synthetic telemetry tests for per-face shields and charge consumption."""
import os
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB


DATA = r"""
const old=__TAURI__.core.invoke;
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="model"&&args.seatClass){
    const image="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=="
    if(args.seatClass==="ARGO_ATLS_IKTI_SCItem_Seat_Driver")
      return {build:"1",seat_visuals:[{name:"Argo ATLS IKTI",image},{name:"Argo ATLS IKTI Rad",image}]}
    return {build:"1",seat_visuals:args.seatClass.startsWith("RSI_Ursa")?
      [{name:"RSI Ursa",image},{name:"RSI Ursa Medivac",image}]:[]}
  }
  if(method==="model")return {name:"Test",build:"1",flares:48,noise:5,
    image:"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='5' height='5'/%3E"};
  if(method==="startup")return false;
  return old(method,args);
}
sample.frame.vehicle.state.shields={level:1,faces:[1,1,1,1]};
sample.frame.weapons={countermeasures:[{kind:1,amount:48},{kind:2,amount:5}]};
window.setStock=(a,b)=>{sample.frame.weapons.countermeasures=[{kind:1,amount:a},{kind:2,amount:b}]};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + DATA)
        page.goto((dist / "index.html").as_uri())
        page.evaluate("""sample.frame.actor.state.location={hierarchy:['Nyx System','Nyx',"People's Service Station Theta"].map(display_name=>({display_name}))}""")
        expect(page.locator("#location span").last).to_have_text("People's Service Station Theta")
        assert page.locator("#location span").evaluate_all("spans=>spans.every(e=>e.scrollWidth<=e.clientWidth)")
        page.evaluate("sample.frame.actor.state.location.hierarchy[0].display_name='Long system name '.repeat(30)")
        page.wait_for_function("document.querySelector('#location span').textContent.startsWith('Long')")
        assert page.locator("#location span").last.evaluate("e=>e.scrollWidth<=e.clientWidth && e.getBoundingClientRect().right<document.getElementById('status').getBoundingClientRect().left")
        assert page.locator("#image").evaluate("e=>!e.style.filter")
        for health, mix in ((.71,.58),(.5,1),(.15,1)):
            page.evaluate("v=>{sample.frame.vehicle.state.health=v}",health)
            page.wait_for_function("v=>document.getElementById('hullBlend').getAttribute('k3')==String(v)",arg=mix)
            assert "hullTint" in page.locator("#image").evaluate("e=>e.style.filter")
            assert page.locator("#shieldField").evaluate("e=>getComputedStyle(e).filter")== "none"
            if health==.5:
                yellow=page.locator("#hullG").get_attribute("tableValues")
            if health==.15:
                page.wait_for_function("previous=>document.getElementById('hullG').getAttribute('tableValues')!==previous",arg=yellow)
        page.evaluate("sample.frame.vehicle.state.health=1")
        page.wait_for_function("!document.getElementById('image').style.filter")
        field = page.locator("#shieldField")
        expect(field).to_have_attribute("data-faces", "4")
        expect(field).to_have_attribute("data-state", "steady")
        expect(page.locator(".cmFlash")).to_have_count(0)
        expect(page.locator("#try0")).to_be_hidden()
        page.evaluate("sample.frame.vehicle.state.shields.faces[2]=0.22;setStock(45,4)")
        expect(page.locator("#g6 .cmSpent")).to_have_text("−3")
        expect(page.locator("#g7 .cmSpent")).to_have_text("−1")
        expect(page.locator("#g7 .cmFlash i")).to_have_count(3)
        expect(page.locator("#g6 .cmFlash i")).to_have_count(12)
        page.wait_for_function("""() => {
          const g=document.querySelector('#shieldField').getContext('2d')
          const left=g.getImageData(181,310,1,1).data, right=g.getImageData(851,310,1,1).data
          return g.canvas.dataset.state==='steady' && left[0]>left[2] && right[0]<right[2]
        }""", timeout=5000)
        page.evaluate("sample.frame.vehicle.state.shields.faces=[1,0.3];setStock(48,5)")
        expect(field).to_have_attribute("data-faces","2")
        expect(page.locator(".cmFlash")).to_have_count(0)
        page.evaluate("sample.session++;setStock(4,1);sample.frame.vehicle.state.shields={level:0.6}")
        expect(field).to_have_attribute("data-faces","1")
        expect(page.locator("#n6")).to_have_text("4")
        expect(page.locator(".cmFlash")).to_have_count(0)
        page.evaluate("delete sample.frame.weapons;delete sample.frame.vehicle.state.shields")
        expect(field).to_be_hidden()
        expect(page.locator("#n6")).to_have_text("—")
        page.evaluate("sample.frame.weapons={};setStock(2,0)")
        expect(page.locator("#n6")).to_have_text("2")
        expect(page.locator(".cmFlash")).to_have_count(0)
        page.evaluate("setStock(1,0)")
        expect(page.locator("#g6 .cmSpent")).to_have_text("−1")
        expect(page.locator(".cmFlash")).to_have_count(0, timeout=2200)
        page.evaluate("""sample.frame.vehicle.state.flight={instruments:{boost:{reserves:.2}}};
            sample.frame.actor.vitals={health:{current:10,max:100},heart_rate:100}""")
        page.evaluate("sample.frame.actor.vitals.thirst={current:31.85,max:100}")
        expect(page.locator("#pv2")).to_have_text("31")
        red, cyan = "rgb(255, 82, 94)", "rgb(127, 244, 255)"
        blue, yellow = "rgb(120, 186, 255)", "rgb(255, 220, 87)"
        rates = [(89.9, "89", blue), (90, "90", yellow), (99, "99", yellow), (100, "100", yellow), (170, "170", yellow),
                 (170.1, "171", red), (171, "171", red), (59, "59", blue)]
        for rate, label, color in rates:
            page.evaluate("v=>sample.frame.actor.vitals.heart_rate=v", rate)
            expect(page.locator("#pv4")).to_have_text(label)
            expect(page.locator("#pv4")).to_have_css("color", color)
            expect(page.locator("#pu4")).to_have_css("color", color)
        expect(page.locator("#n2")).to_have_css("color", red)
        expect(page.locator("#n2")).to_have_text("20")
        expect(page.locator("#g2")).to_have_css("animation-name", "none")
        expect(page.locator("#n0")).to_have_css("color","rgb(81, 230, 158)")
        page.evaluate("sample.frame.vehicle.state.flight.instruments.boost.reserves=.19;sample.frame.vehicle.state.health=.1")
        expect(page.locator("#n2")).to_have_css("color","rgb(255, 82, 94)")
        expect(page.locator("#g2")).to_have_css("animation-name","reserveWarning")
        expect(page.locator("#n0")).to_have_text("10")
        low = page.locator("#n0").evaluate("e => getComputedStyle(e).color")
        expect(page.locator("#pv0")).to_have_css("color",low)
        page.evaluate("sample.frame.vehicle.state.flight.instruments.boost.reserves=.20")
        expect(page.locator("#g2")).to_have_css("animation-name","none")
        for value, label, color, animation in [
            (.199, "<20", red, "reserveWarning"), (.20, "20", red, "none"),
            (.24, "24", red, "none"), (.249, "<25", red, "none"),
            (.25, "25", cyan, "none"), (1, "100", cyan, "none"),
        ]:
            page.evaluate("v=>sample.frame.vehicle.state.flight.instruments.boost.reserves=v", value)
            expect(page.locator("#n2")).to_have_text(label)
            expect(page.locator("#n2")).to_have_css("color", color)
            expect(page.locator("#g2 .emblem")).to_have_css("color", color)
            expect(page.locator("#g2")).to_have_css("animation-name", animation)
        page.evaluate("delete sample.frame.vehicle.state.flight.instruments.boost")
        expect(page.locator("#n2")).to_have_css("color", "rgb(140, 169, 190)")
        page.evaluate("sample.frame.vehicle.state.shields={level:.75}")
        expect(field).to_be_visible()
        page.evaluate("""Object.assign(sample.frame.actor.state, {crime:2,location:{jurisdiction:"UEE",hierarchy:[]}})
          sample.frame.vehicle.state.quantum={state:4,target:"Hurston",eta:101.3}""")
        expect(page.locator("#crime.wanted")).to_have_attribute("aria-label","CrimeStat level 2")
        expect(page.locator("#crime svg")).to_be_visible()
        for level in (0,1,2,3,4,5):
            page.evaluate("n=>sample.frame.actor.state.crime=n",level)
            expect(page.locator("#crime")).to_have_attribute("data-level",str(level))
            expect(page.locator("#crime svg")).to_be_visible()
            assert page.locator("#crime").evaluate("(e)=>e.classList.contains('high')") == (level>=3)
        expect(page.locator("#jurisdiction")).to_have_text("UEE")
        expect(page.locator("#qtTime")).to_have_text("01:42")
        expect(page.locator("#qtTarget")).to_be_visible()
        wake=page.locator("#qtWake")
        expect(wake).to_be_visible()
        expect(field).to_be_hidden()
        expect(wake).to_have_css("pointer-events","none")
        assert wake.evaluate("""c=>{
            const r=c.getBoundingClientRect()
            return r.top >= document.querySelector('#qtTarget').getBoundingClientRect().bottom &&
                   r.bottom <= document.querySelector('.countdown').getBoundingClientRect().top &&
                   !!(c.compareDocumentPosition(document.querySelector('#image')) & Node.DOCUMENT_POSITION_FOLLOWING)
        }""")
        # Sample only the particle layer. The ship, HUD and orbit are independent.
        assert wake.evaluate("""async c=>{
            const ctx=c.getContext("2d")
            const pixels=()=>ctx.getImageData(0,0,c.width,c.height).data
            const a=pixels()
            await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))
            const b=pixels()
            return b.some((v,i)=>i%4===3 && v>0) && a.some((v,i)=>v!==b[i])
        }""")
        page.emulate_media(reduced_motion="reduce")
        expect(wake).to_be_hidden()
        expect(page.locator("#qtTime")).to_have_text("01:42")
        page.emulate_media(reduced_motion="no-preference")
        expect(wake).to_be_visible()
        page.evaluate("delete sample.frame.vehicle.state.quantum.eta")
        expect(page.locator("#qtTime")).to_have_text("—")
        expect(wake).to_be_visible()
        for state in (5,3):
            page.evaluate("state=>sample.frame.vehicle.state.quantum.state=state",state)
            expect(page.locator("#transit")).to_be_hidden()
            expect(wake).to_be_hidden()
            expect(field).to_be_visible()
        page.evaluate("sample.frame.vehicle.state.quantum.state=4")
        expect(wake).to_be_visible()
        page.evaluate("delete sample.frame.vehicle.state.quantum")
        expect(wake).to_be_hidden()
        expect(field).to_be_visible()
        page.evaluate("""sample.frame.vehicle.state.quantum={state:2}
          sample.frame.vehicle.state.signals={missile:5,radar:3,cooling:4,shields:1,power:2}""")
        expect(page.locator("#transit")).to_be_hidden()
        expect(page.locator("#threat")).to_contain_text("Missile incoming")
        expect(page.locator(".lamp")).to_have_count(2)
        assert page.locator("#crime").evaluate("e => e.getBoundingClientRect().left > document.querySelector('#threat').getBoundingClientRect().right")
        page.evaluate("sample.frame.vehicle.state.signals={shields:4,weapons:4,power:4,radar:4,cooling:4,drive:3,thrusters:4}")
        expect(page.locator(".lamp")).to_have_count(7)
        bounds=page.locator("#warnings").bounding_box()
        for side in ("shields","weapons"):
            lamp=page.locator(f".lamp[data-signal={side}]").bounding_box()
            assert lamp["y"] > bounds["y"] + bounds["height"] * .75
            assert (lamp["x"] < bounds["x"] + bounds["width"]/2) == (side=="shields")
        page.evaluate("delete sample.frame.vehicle.state.signals;delete sample.frame.actor.state.crime")
        expect(page.locator("#threat")).to_be_hidden()
        expect(page.locator("#crime")).to_be_hidden()
        expect(page.locator("#warnings")).to_be_hidden()
        page.evaluate("sample.injuries=[0,0,0,2,1,0];sample.frame.actor.state.locomotion=1;setStock(0,0)")
        page.evaluate("sample.frame.actor.state.crime=0")
        expect(page.locator("#crime.clear svg")).to_be_visible()
        for current, maximum, result in [(31.85,100,"31"), (29,100,"29"), (32,100,"32"),
                                         (0,100,"0"), (1,1,"100"), (1,0,"—"), (15.99,50,"31")]:
            page.evaluate("g=>sample.frame.actor.vitals.thirst=g", {"current":current,"max":maximum})
            expect(page.locator("#n2")).to_have_text(result)
            expect(page.locator("#pv2")).to_have_text(result)
        expect(page.locator("#u2")).to_have_text("%")
        page.evaluate("delete sample.frame.actor.vitals.thirst")
        expect(page.locator("#n2")).to_have_text("—")
        expect(page.locator("#pv2")).to_have_text("—")
        expect(page.locator(".injury")).to_have_count(2)
        expect(page.locator(".injury.tier1")).to_contain_text("Left leg")
        page.evaluate("sample.injuries=[0,0,0,0,0,0]")
        expect(page.locator("#injuries")).to_be_hidden()
        for rate, label, color in rates:
            page.evaluate("v=>sample.frame.actor.vitals.heart_rate=v", rate)
            expect(page.locator("#n4")).to_have_text(label + " bpm")
            expect(page.locator("#n4")).to_have_css("color", color)
            expect(page.locator("#g4 .emblem")).to_have_css("color", color)
            expect(page.locator("#g4 .trace")).to_have_css("stroke", color)
        page.evaluate("sample.frame.actor.vitals.heart_rate=100")
        expect(page.locator("#n4")).to_have_css("color", yellow)
        page.evaluate("delete sample.frame.actor.vitals.heart_rate")
        expect(page.locator("#n4")).to_have_css("color", "rgb(140, 169, 190)")
        expect(page.locator("#g4 .trace")).to_be_hidden()
        expect(page.locator("#g6")).to_have_attribute("data-sensor","air")
        expect(page.locator(".cmSpent")).to_have_count(0)
        expect(page.locator("#n0")).to_have_css("color",low)
        page.evaluate("sample.frame.actor.vitals.health.current=50")
        expect(page.locator("#n0")).to_have_css("color","rgb(255, 203, 87)")
        page.evaluate("delete sample.frame.actor.vitals.health")
        expect(page.locator("#n0")).to_have_css("color","rgb(140, 169, 190)")
        # The LIVE rover seat can arrive with no vehicle block at all.
        page.evaluate("""() => {
          sample.controls=[]; sample.frame.actor.state.locomotion=3;
          sample.frame.actor.state.seat_class='RSI_Ursa_Rover_SCItem_Seat_Pilot';
          window.lastShip=sample.frame.vehicle; delete sample.frame.vehicle;
        }""")
        expect(page.locator("#name")).to_have_text("RSI Ursa")
        expect(page.locator("#mode")).to_have_text("From seat")
        expect(page.locator("#image")).to_be_visible()
        expect(page.locator("#missing")).to_be_empty()
        expect(page.locator("#shieldField")).to_be_hidden()
        expect(page.locator("#g6")).to_have_attribute("data-sensor", "air")
        expect(page.locator("#quick")).to_be_hidden()
        assert not page.locator("#image").evaluate("e=>e.style.filter")
        expect(page.locator("#seatVisual")).to_have_text("Model 1/2 ›")
        page.locator("#seatVisual").evaluate("""e=>{
          const b=e.getBoundingClientRect(),x=(b.x+b.width/2)/innerWidth,y=(b.y+b.height/2)/innerHeight;
          panelTap(81,true,x,y);panelTap(81,false,x,y)
        }""")
        expect(page.locator("#name")).to_have_text("RSI Ursa Medivac")
        page.evaluate("sample.session++")
        expect(page.locator("#name")).to_have_text("RSI Ursa")
        page.evaluate("""() => {
          sample.role='Standby'
          sample.frame.actor.state.crew_role=0
          sample.frame.actor.state.seat_class='ARGO_ATLS_IKTI_SCItem_Seat_Driver'
        }""")
        expect(page.locator("#name")).to_have_text("Argo ATLS IKTI")
        expect(page.locator("#context")).to_have_text("Driver")
        expect(page.locator("#device")).to_have_text("Driver")
        expect(page.locator("#quick")).to_be_hidden()
        expect(page.locator("#image")).to_be_visible()
        page.evaluate("sample.role='Crew'; sample.frame.actor.state.crew_role=3; sample.session++")
        page.wait_for_function("view.role==='Crew'")
        expect(page.locator("#context")).to_have_text("Driver")
        expect(page.locator("#name")).to_have_text("Argo ATLS IKTI")
        page.evaluate("sample.role='Standby'; sample.frame.actor.state.crew_role=0; sample.frame.actor.state.seat_class='Unknown_Seat_Driver'")
        expect(page.locator("#context")).to_have_text("Standby")
        expect(page.locator("#image")).to_be_hidden()
        expect(page.locator("#seatVisual")).to_be_hidden()
        page.evaluate("sample.frame.actor.state.seat_class='RSI_Ursa_Rover_SCItem_Seat_Pilot'; sample.frame.vehicle=window.lastShip")
        expect(page.locator("#name")).to_have_text("Test")
        expect(page.locator("#seatVisual")).to_be_hidden()
        page.evaluate("sample.frame.actor.state.locomotion=1")
        expect(page.locator("#name")).to_have_text("Vitals")
        expect(page.locator("#seatVisual")).to_be_hidden()
        assert not page.evaluate("commands")
        assert not errors, errors
        browser.close()
    print("Shield layouts, charge tint, bursts, restock, reset and signal loss passed.")


if __name__ == "__main__":
    main()
