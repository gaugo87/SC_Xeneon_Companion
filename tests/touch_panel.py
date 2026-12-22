"""Check menu gestures and the log-derived outfit independently of the game."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB
from mining_panel import MINING


PANEL = r"""
const prior = __TAURI__.core.invoke;
window.outfitReady = false;
window.outfitRequests = 0;
const many = Array.from({length:250}, (_,i) => ({
  id:'plan'+i,name:'Plan '+String(i).padStart(3,'0'), product:'product'+i,
  tier:0, missions:0,standard:false,seconds:10
}));
__TAURI__.core.invoke = async (method,args) => {
  if(method==='blueprints')return {patch:null,plans:many};
  if(method==='outfit'){
    window.outfitRequests++;
    if(window.waitForOutfit)return new Promise(resolve=>window.releaseOutfit=resolve);
    if(window.outfitError)throw Error('Temporary read failure');
    return {revision:'demo',observed:'2026-01-01 10:12:34',partial:false,
      image: window.outfitReady ? 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==' : null};
  }
  return prior(method,args);
};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + MINING + PANEL)
        page.goto((dist / "index.html").as_uri())

        def tap(label):
            page.get_by_role("button", name=label, exact=True).evaluate("""e => {
              const box = e.getBoundingClientRect();
              const x = (box.x + box.width/2) / innerWidth;
              const y = (box.y + box.height/2) / innerHeight;
              window.panelTap(1,true,x,y); window.panelTap(1,false,x,y);
            }""", timeout=2500)

        page.evaluate("""sample.frame=demo();sample.frame.weapons.countermeasures[0].amount=12;
            sample.frame.vehicle.state.flight.instruments.heading=359.6""")
        expect(page.locator("#iv3")).to_have_text("000")
        expect(page.locator("#tape3")).to_contain_text("N")
        expect(page.locator(".tape svg")).to_have_count(6)
        expect(page.locator("#g6.units")).to_have_count(1)
        speeds = page.evaluate("""() => [-0.5, -0.49, 0.01, -0.01, -0, 0.49, 0.5, null].map(rate => {
            view.frame.vehicle.state.flight.instruments.vertical_speed_indicator = rate;
            render();
            return [get("iv2").textContent, get("tape2").dataset.value];
        })""")
        assert [v for v, _ in speeds] == ["-1", "0", "0", "0", "0", "0", "1", "—"]
        assert all(tape == "0.00/0" for _, tape in speeds[1:6])
        tap("Expand panel")
        for tab in ["Contracts", "Mining", "Journal", "Blueprints"]:
            tap(tab)
            expect(page.locator(".left.expanded")).to_have_count(1)
        tap("Collapse panel")
        expect(page.locator(".left.expanded")).to_have_count(0)
        expect(page.locator(".bpEntry").first).to_be_visible()
        menu = page.locator("#plans .touchList")
        menu.evaluate("""box => {
          const r=box.getBoundingClientRect();
          const x=(r.left+50)/innerWidth, y=(r.top+43)/innerHeight;
          window.panelTap(3,true,x,y);
          window.panelMove(3,x,y-0.032);
          window.panelTap(3,false,x,y-0.032);
        }""")
        assert menu.evaluate("e=>e.scrollTop") > 10
        expect(page.locator(".bpLabel")).to_have_count(0)
        page.locator("#plans .touchTrack").evaluate("""bar => {
          const r=bar.getBoundingClientRect();
          const x=(r.left+10)/innerWidth, y=(r.bottom-2)/innerHeight;
          window.panelTap(4,true,x,y);window.panelTap(4,false,x,y);
        }""")
        expect(page.locator(".bpEntry").last).to_contain_text("Plan 249")
        assert menu.evaluate("e=>e.scrollHeight-e.scrollTop-e.clientHeight") < 2
        tap("Toggle connection panel")
        expect(page.locator("#connectionPanel")).to_be_visible()
        tap("Toggle connection panel")
        expect(page.locator("#plans")).to_be_visible()
        assert menu.evaluate("e=>e.scrollHeight-e.scrollTop-e.clientHeight") < 2
        tap("Toggle connection panel")
        tap("Mining")
        expect(page.locator("#connectionPanel")).to_be_hidden()
        tap("Blueprints")
        assert menu.evaluate("e=>e.scrollHeight-e.scrollTop-e.clientHeight") < 2
        page.evaluate("sample.frame.actor.state.locomotion=1")
        stamp = page.locator("#outfitStamp")
        page.wait_for_function("window.outfitRequests > 0", timeout=2500)
        expect(stamp).to_be_hidden()
        expect(page.locator("#g4.beating")).to_have_count(1)
        expect(page.locator(".trace")).to_be_visible()
        expect(page.locator(".tape svg")).to_have_count(0)
        page.evaluate("sample.frame.actor.vitals.heart_rate=120")
        expect(page.locator(".trace path")).to_have_css("animation-duration","0.5s")
        page.evaluate("delete sample.frame.actor.vitals.heart_rate")
        expect(page.locator(".trace")).to_be_hidden()
        expect(page.locator("#n4")).to_have_text("—")
        page.evaluate("sample.frame.actor.state.locomotion=3")
        expect(page.locator("#root.foot")).to_have_count(0)
        page.evaluate("window.outfitReady=true; sample.frame.actor.state.locomotion=1")
        expect(stamp).to_be_visible()
        expect(stamp).to_have_text("Last logged · 10:12 UTC")
        expect(page.locator("#wearBar, #wearPopup")).to_have_count(0)
        assert page.locator("#image").bounding_box()["height"] > 400
        assert stamp.bounding_box()["y"] >= page.locator("#image").bounding_box()["y"] + page.locator("#image").bounding_box()["height"] - 1
        page.evaluate("""sample.controls = Array.from({length:34}, (_,i) => ({
          label:'Gesture '+i, group:'Gestures', action:'gesture_'+i, lit:false, state:'', confirm_ms:0
        }))""")
        gestures = page.locator(".gestures button")
        expect(gestures).to_have_count(34)
        backgrounds = gestures.evaluate_all("""buttons => buttons.map(
            b => getComputedStyle(b, '::before').backgroundImage)""")
        assert len(set(backgrounds[::6])) == 6
        assert all(bg == backgrounds[i//6*6] for i, bg in enumerate(backgrounds))
        page.evaluate("sample.frame.actor.state.locomotion=3")
        expect(stamp).to_be_hidden()
        page.evaluate("window.waitForOutfit=true; sample.session++; sample.frame.actor.state.locomotion=1")
        page.wait_for_function("typeof window.releaseOutfit==='function'")
        expect(stamp).to_be_visible()
        expect(page.locator("#image")).to_have_attribute("src","data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==")
        page.evaluate("window.waitForOutfit=false;window.releaseOutfit(null);sample.frame.actor.state.locomotion=3")
        expect(stamp).to_be_hidden()
        page.evaluate("window.outfitError=true;sample.frame.actor.state.locomotion=1")
        expect(stamp).to_be_visible()
        page.evaluate("sample.outfit_epoch=2")
        expect(stamp).to_be_hidden()
        assert not errors, errors
        assert not page.evaluate("commands")
        browser.close()
    print("Scroll, cancellation, position, outfit fallback and seat changes passed.")


if __name__ == "__main__":
    main()
