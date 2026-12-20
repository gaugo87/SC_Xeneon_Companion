"""Exercise the shortcut editor without a live game or saved user preferences."""
import json
import os
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from assist_feedback import STUB
from settings_panel import PREFS


def catalog():
    if path := os.environ.get("SCFC_CATALOG"):
        return json.loads(Path(path).read_text(encoding="utf-8-sig"))
    rows = {
        "normal": ["Power", "Engines", "Weapons", "Shields", "Gear", "Doors", "Light amp"],
        "station": ["Power", "Engines", "Gear", "Doors", "ATC", "Cargo ATC", "Docking"],
        "mining": ["Power", "Laser type", "Module", "Consum. 1", "Consum. 2", "Consum. 3", "Jettison"],
        "salvage": ["Power", "Engines", "Left", "Right", "Fracture", "Disintegrate", "All heads"],
        "refueling": ["Power", "Engines", "Weapons", "Shields", "Gear", "Doors", "Docking"],
    }
    groups = {"Ship systems": rows["normal"], "Station": rows["station"][4:],
              "Mining tools": rows["mining"][1:], "Salvage tools": rows["salvage"][2:],
              "Modes & scanning": ["Ping", "Scan"], "Emergency": ["Self-destruct"]}
    hold = {"Power": 1000, "Engines": 1000, "Jettison": 2000, "Self-destruct": 2000}
    return dict(rows=rows, defaults=rows, actions=[
        dict(label=k, group=g, hold=hold.get(k, 0)) for g, items in groups.items() for k in items
    ])


SCRIPT = r"""
__TAURI__.window.getCurrentWindow=()=>({label:'settings'});
const orig=__TAURI__.core.invoke;
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="inspection")return {version:"1",game:false,first:false,running:0,rows:{}};
  if(method==="shortcut_editor")return structuredClone(window.db);
  if(method==="save_shortcuts"){
    if(window.failSave)throw Error("read only");
    window.db.rows=structuredClone(args.rows);
    return;
  }
  return orig(method,args);
}
"""


def main():
    data = catalog()
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(viewport={"width": 570, "height": 646}, has_touch=True)
        page.set_default_timeout(3700)
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + PREFS + "window.db=" + json.dumps(data) + ";" + SCRIPT)
        page.goto((dist / "index.html").as_uri())
        slots = page.locator("#shortcutSlots button")
        tabs = page.locator("#shortcutModes button")
        search = page.locator("#shortcutSearch")

        def keys():
            return slots.evaluate_all("tiles=>tiles.map(t=>t.dataset.key)")

        def check_bounds():
            assert page.evaluate("""()=>document.getElementById('root').scrollHeight<=innerHeight+1
                && document.getElementById('root').scrollWidth<=innerWidth+1
                && [...document.querySelectorAll('#shortcutPage button')].every(b=>
                   b.scrollWidth<=b.clientWidth+1 && b.scrollHeight<=b.clientHeight+1)""")

        def preview(name):
            if out := os.environ.get("PREVIEW_DIR"):
                page.screenshot(path=str(Path(out) / f"SC-Xeneon-{name}.png"))

        page.locator("#openShortcuts").click()
        expect(tabs).to_have_count(5)
        tabs.nth(4).tap()
        assert keys() == data["defaults"]["refueling"]
        slots.nth(6).drag_to(slots.nth(1))
        assert keys()[1] == "Docking"
        page.locator("#shortcutReset").tap()
        assert keys()[-1] == "Docking"
        tabs.nth(0).tap()
        expect(slots).to_have_count(7)
        assert keys() == data["defaults"]["normal"]
        expect(page.locator("#shortcutCount")).to_have_text(str(len(data["actions"])))
        assert page.evaluate("""()=>[...document.querySelectorAll('#shortcutList svg path')].every(
            p=>p.getAttribute('d').startsWith('M')&&p.getTotalLength()>1)""")
        paths = page.locator("#shortcutList svg path").evaluate_all("nodes=>nodes.map(p=>p.getAttribute('d'))")
        assert len(set(paths)) == len(data["actions"]), len(set(paths))
        preview("shortcuts")
        check_bounds()
        search.fill("ping")
        ping = page.locator('#shortcutList button[data-key="Ping"]')
        ping.drag_to(slots.nth(6))
        assert keys()[-1] == "Ping"
        slots.nth(6).drag_to(slots.nth(1))
        assert keys()[1] == "Ping" and keys()[6] == "Engines"
        changed = keys()
        slots.nth(0).drag_to(page.locator("#shortcutHint"))
        assert keys() == changed and not page.locator(".shortcutGhost").count()
        tabs.nth(1).tap()
        assert keys() == data["defaults"]["station"]
        search.fill("scan")
        page.locator('#shortcutList button[data-key="Scan"]').tap()
        slots.nth(4).tap()
        expect(slots.nth(4)).to_have_attribute("data-key", "Scan")
        page.locator("#shortcutReset").tap()
        assert keys() == data["defaults"]["station"]
        tabs.nth(2).tap()
        assert keys() == data["defaults"]["mining"]
        page.locator("#shortcutGroup").select_option("Emergency")
        hold = page.locator('#shortcutList button[data-key="Self-destruct"]')
        assert "2s" in hold.get_attribute("title")
        source = hold.locator("i").bounding_box()
        target = slots.nth(3).bounding_box()
        session = page.context.new_cdp_session(page)
        for i in range(11):
            a = i / 10
            session.send("Input.dispatchTouchEvent", {
                "type": "touchMove" if i else "touchStart", "touchPoints": [{
                    "x": (1-a)*(source["x"]+50)+a*(target["x"]+30),
                    "y": (1-a)*(source["y"]+17)+a*(target["y"]+38)
                }]
            })
        session.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        expect(slots.nth(3)).to_have_attribute("data-key", "Self-destruct")
        tabs.nth(3).click()
        page.locator("#language").select_option("fr")
        expect(page.locator("#settingsTitle")).to_have_text("Raccourcis de pilotage")
        assert keys() == data["defaults"]["salvage"]
        check_bounds()
        preview("shortcuts-salvage-fr")
        tabs.nth(0).press("Enter")
        expect(tabs.nth(0)).to_have_attribute("aria-selected", "true")
        assert keys() == changed
        page.evaluate("window.failSave=true")
        page.locator("#shortcutSave").click()
        expect(page.locator("#shortcutHint")).to_contain_text("Impossible")
        assert page.evaluate("db.rows") == data["defaults"]
        page.evaluate("window.failSave=false")
        page.locator("#shortcutSave").click()
        expect(page.locator("#openShortcuts")).to_be_visible()
        saved = page.evaluate("db.rows")
        assert saved["normal"] == changed and saved["mining"][3] == "Self-destruct"
        assert saved["station"] == data["defaults"]["station"]
        assert saved["salvage"] == data["defaults"]["salvage"]
        page.locator("#openShortcuts").click()
        expect(slots).to_have_count(7)
        assert keys() == changed
        page.locator("#shortcutReset").click()
        assert keys() == data["defaults"]["normal"]
        page.locator("#shortcutBack").click()
        assert page.evaluate("db.rows") == saved
        assert not errors, errors
        assert page.evaluate("commands") == []
        browser.close()
        print("Five shortcut profiles, icons, mouse, touch, editor isolation, save, reset and cancellation passed.")


if __name__ == "__main__":
    main()
