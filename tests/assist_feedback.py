"""Exercise the compiled touch UI in headless Edge with an in-memory Tauri stub."""
import os
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


STUB = r"""
const assist = (label, action, state) => ({
  label, action, group: 'Flight assists', state, lit: state === 'ON', confirm_ms: 0
});
window.commands = [];
window.sample = {
  channel: 'LIVE', game_build: '1', ready: true, status: 'Connected', session: 1,
  role: 'Pilot', focus: true, age: 1, saved: [true, false], builds: ['1', '2'],
  controls: [
    assist('G-Safe', 'v_ifcs_toggle_gforce_safety', 'OFF'),
    assist('ESP', 'v_ifcs_toggle_esp', 'ON')
  ],
  frame: {
    game: {state: 3, menu_open: false},
    actor: {state: {crew_role: 1, locomotion: 3}},
    vehicle: {state: {class_name: 'Fixture', manufacturer: 'Example', health: 1}}
  }
};
window.__TAURI__ = {
  window: {getCurrentWindow: () => ({label: 'main'})},
  core: {invoke: async (method, args) => {
    switch (method) {
      case 'objective_texts': return window.objectiveIndex??null;
      case 'journal': return {current:"",events:[],scanning:false,missing:false,partial:false};
      case 'snapshot': return structuredClone(window.sample);
      case 'model': return {name: 'Fixture', build: '1'};
      case 'preview_controls': return [];
      case 'perform': window.lastIntent = args.key; window.commands.push(args.key.action); return;
      default: throw Error(method);
    }
  }}
};
window.tap = id => {
  const box = document.getElementById('ctl-' + id).getBoundingClientRect();
  const x = (box.x + box.width / 2) / innerWidth;
  const y = (box.y + box.height / 2) / innerHeight;
  window.panelTap(1, true, x, y);
  window.panelTap(1, false, x, y);
};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB)
        page.goto((dist / "index.html").as_uri())
        expect(page.locator("#ctl-g-safe")).to_be_enabled()
        feedback = page.locator("#feedback")
        # A local dashboard tap is independent of foreground, but it must
        # start and finish in the same context. All dispatch here is mocked.
        page.evaluate("sample.focus=false")
        expect(feedback).to_contain_text("Background")
        page.evaluate("""() => {
          const r = document.getElementById('ctl-g-safe').getBoundingClientRect()
          window.heldAt=[(r.x+r.width/2)/innerWidth,(r.y+r.height/2)/innerHeight]
          panelTap(1,true,...heldAt)
          sample.focus=true
        }""")
        expect(feedback).to_contain_text("Controls ready")
        page.evaluate("panelTap(1,false,...heldAt)")
        assert not page.evaluate("commands")
        page.evaluate("sample.focus=false;sample.ready=false;sample.frame.game.menu_open=true")
        expect(feedback).to_contain_text("Close the in-game menu")
        expect(page.locator("#ctl-g-safe")).to_be_disabled()
        page.evaluate("tap('g-safe')")
        assert not page.evaluate("commands")
        page.evaluate("sample.ready=true;sample.frame.game.menu_open=false")
        expect(feedback).to_contain_text("Background")
        for state in ("ON", "OFF"):
            page.evaluate("tap('g-safe')")
            expect(feedback).to_contain_text("Waiting for telemetry")
            assert page.evaluate("lastIntent.focus") is (state == "OFF")
            page.evaluate("""state => Object.assign(sample.controls[0], {
                state, lit: state === 'ON'
            })""", state)
            expect(feedback).to_have_text(f"G-Safe · {state} confirmed")
            if state == "ON":
                page.evaluate("sample.focus=true")
                page.wait_for_function("document.getElementById('focus').textContent==='Active'")

        page.evaluate("tap('esp')")
        expect(feedback).to_have_text("ESP · No change reported (ON)")
        page.evaluate("tap('esp')")
        expect(feedback).to_contain_text("Waiting for telemetry")
        page.evaluate("sample.controls[1].state = '—'")
        expect(feedback).to_have_text("ESP · Status unavailable")
        assert page.evaluate("window.commands") == [
            "v_ifcs_toggle_gforce_safety", "v_ifcs_toggle_gforce_safety",
            "v_ifcs_toggle_esp", "v_ifcs_toggle_esp",
        ]
        page.evaluate("""() => {
          window.setWorkRow = (op, names) => {
            sample.session++
            sample.frame.actor.state.operator_mode=op
            sample.controls=names.map((label,i)=>({
              group:"Quick",label,lit:false,state:i===0?"OFF":"",
              confirm_ms:label==="Jettison"?2000:0,action:"action-"+label
            }))
          }
          window.mineRow = ["Power","Laser type","Module","Consum. 1","Consum. 2","Consum. 3","Jettison"]
          window.salvageRow = ["Power","Engines","Left","Right","Fracture","Disintegrate","All heads"]
          window.flightRow = ["Power","Engines","Weapons","Shields","Gear","Doors","Light amp"]
          window.commands=[]
          setWorkRow(7,mineRow)
        }""")
        expect(page.locator("#controlsTitle")).to_have_text("Mining mode")
        expect(page.locator("#quick .workKey")).to_have_count(6)
        expect(page.locator("#ctl-jettison small")).to_have_text("Hold 2s")
        expect(page.locator("#journal")).to_be_visible()
        page.evaluate("""() => {
          const box=document.querySelector('#ctl-module').getBoundingClientRect()
          window.point=[(box.x+box.width/2)/innerWidth,(box.y+box.height/2)/innerHeight]
          panelTap(1,true,...point)
          setWorkRow(11,salvageRow)
        }""")
        expect(page.locator("#controlsTitle")).to_have_text("Salvage mode")
        expect(page.locator("#quick span")).to_have_text(["Power","Engines","HD L","HD R","FRA","DIS","All heads"])
        page.evaluate("panelTap(1,false,...point)")
        assert not page.evaluate("commands")
        page.evaluate("tap('left')")
        expect(feedback).to_contain_text("Request accepted")
        assert page.evaluate("commands")==["action-Left"]
        page.evaluate("sample.language='fr'")
        expect(page.locator("#controlsTitle")).to_have_text("Mode récupération")
        expect(page.locator("#quick span").last).to_have_text("Toutes têtes")
        page.evaluate("sample.language='en';setWorkRow(3,flightRow)")
        expect(page.locator("#quick span")).to_have_text(["Power","Engines","Weapons","Shields","Gear","Doors","Light amp"])
        expect(page.locator("#quick .workKey")).to_have_count(0)
        expect(page.locator("#journal")).to_be_visible()
        page.evaluate("setWorkRow(3,['Power','Engines','Gear','Doors','ATC','Cargo ATC','Docking'])")
        expect(page.locator("#ctl-atc")).to_be_visible()
        expect(page.locator("#ctl-light-amp")).to_have_count(0)
        assert page.evaluate("commands")==["action-Left"]
        page.evaluate("""() => {
          sample.role="Crew"
          setWorkRow(3,["Gimbal lock","Stagger","Single PIP","Lag PIP","PIP fade","PIP lines","UI scale"])
          sample.controls[5].state="ON";sample.controls[5].lit=true
          sample.controls.push({label:"Light amp",action:"v_light_amplification_on",group:"Seat controls",state:"OFF",lit:false,confirm_ms:0})
        }""")
        expect(page.locator("#controlsTitle")).to_have_text("Turret mode")
        expect(page.locator("#context")).to_have_text("Gunner")
        expect(page.locator("#quick button")).to_have_count(7)
        expect(page.locator("#quick #ctl-pip-lines small")).to_have_text("ON")
        expect(page.locator("#command #ctl-light-amp")).to_be_visible()
        page.evaluate("sample.language='fr'")
        expect(page.locator("#controlsTitle")).to_have_text("Mode tourelle")
        page.evaluate("tap('stagger')")
        expect(feedback).to_be_visible()
        assert page.evaluate("commands")==["action-Left","action-Stagger"]
        page.evaluate("sample.controls=[];sample.session++")
        expect(page.locator("#quick")).to_be_hidden()
        assert not errors, errors
        browser.close()
    print("Assists, contextual shortcuts, mode changes during touch and single dispatch passed.")


if __name__ == "__main__":
    main()
