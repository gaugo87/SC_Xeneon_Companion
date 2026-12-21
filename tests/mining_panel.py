"""Exercise the Mining view with a synthetic local catalogue. No game connection."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB


MINING = r"""
const original = __TAURI__.core.invoke;
window.loads = [];
const ore = (name, base, rocks, provider, tier='primary') => ({
  provider, name, mode: 'SpaceShip_Mineables', base, rocks, rs: base * rocks, tier
});
__TAURI__.core.invoke = async (method, args) => {
  if (method === 'last_place') return window.logHint || null;
  if (method !== 'mining') return original(method, args);
  loads.push(args.channel);
  return {
    build: args.expected,
    deposits: [
      ore('Torite (Ore)', 3900, 1, 'a'), ore('Torite (Ore)', 3900, 3, 'a'),
      ore('Torite (Ore)', 3900, 2, 'b'), ore('Gold (Ore)', 3900, 1, 'b', 'low'),
      ore('Gold (Ore)', 3200, 1, 'b', 'substantial'), ore('Gold (Ore)', 3200, 2, 'b', 'substantial'),
      ore('Gold (Ore)', 3570, 1, 'b', 'low'), ore('Gold (Ore)', 3585, 1, 'a'),
      ore('Borase (Ore)', 3600, 1, 'b', 'low'), ore('Ice (Raw)', 4300, 1, 'b'),
      ore('Tungsten (Ore)', 3400, 1, 'b', 'substantial')
    ],
    sites: [
      {provider:'a', record:'StarMapObject.A', name:'Levski', system:'Nyx', relation:'nearby'},
      {provider:'b', record:'StarMapObject.B', name:'Moon', system:'Nyx', relation:'surface'}
    ]
  };
};
sample.frame.actor.state.location = {hierarchy:[{display_name:'Nyx'}]};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + MINING)
        page.goto((dist / "index.html").as_uri())

        def tap(label):
            page.get_by_role("button", name=label, exact=True).evaluate("""e => {
              const box = e.getBoundingClientRect();
              const x = (box.x + box.width/2) / innerWidth;
              const y = (box.y + box.height/2) / innerHeight;
              window.panelTap(1,true,x,y); window.panelTap(1,false,x,y);
            }""", timeout=2500)

        tap("Mining")
        ore_names = page.locator(".mineOreHead strong")
        expect(ore_names).to_have_text(["Borase", "Gold", "Ice", "Torite", "Tungsten"])
        gold = page.get_by_role("button", name="Gold · Ship")
        expect(gold.locator('[data-tier=low]')).to_have_count(2)
        expect(gold.locator('[data-tier=substantial]')).to_have_count(2)
        expect(gold.locator('[data-tier=primary]')).to_have_count(1)
        tap("Primary only")
        expect(gold).to_contain_text("3585")
        expect(gold).not_to_contain_text("3200")
        tap("Gold · Ship")
        expect(page.locator(".mineGrid button")).to_have_count(1)
        expect(page.locator(".mineSites .minePlace")).to_contain_text(["Levski"])
        tap("‹  Back")
        tap("Primary only")
        tap("Gold · Ship")
        expect(page.locator(".mineGrid [data-tier=low]")).to_have_count(2)
        assert page.locator(".mineGrid").evaluate("el=>el.offsetHeight===141&&el.firstChild.offsetHeight===33")
        # A tap on the multiple selects the family, not just one cell.
        rows = page.locator(".mineGrid button")
        expect(rows).to_have_count(4)
        multi = page.get_by_role("button", name="RS 3200", exact=True)
        multi.locator("span").nth(1).evaluate("""e=>{
          const r=e.getBoundingClientRect(),x=(r.x+r.width/2)/innerWidth,y=(r.y+r.height/2)/innerHeight
          window.panelTap(1,true,x,y);window.panelTap(1,false,x,y)
        }""")
        expect(multi).to_have_attribute("aria-pressed","true")
        places=page.locator(".mineSites .minePlace")
        expect(places).to_contain_text(["Moon"])
        tap("RS 3570")
        expect(page.locator(".mineGrid .selected")).to_have_count(2)
        expect(places).to_have_count(1)
        tap("RS 3585")
        expect(places).to_contain_text(["Moon","Levski"])
        tap("Find site")
        expect(page.locator(".mineSuggestions .minePlace")).to_have_count(2)
        tap("Cancel search")
        tap("Nyx")
        expect(page.locator(".mineGrid .selected")).to_have_count(3)
        tap("RS 3200")
        tap("RS 3570")
        expect(places).to_contain_text(["Levski"])
        tap("RS 3585")
        expect(places).to_have_count(2)
        expect(page.locator(".mineGrid .selected")).to_have_count(0)
        tap("All systems")
        tap("‹  Back")
        tap("Search ore or RS")
        board = page.locator("#mine .mineKeys")
        expect(board).to_have_attribute("data-layout", "azerty")
        expect(board.locator("button").nth(10)).to_have_text("A")
        tap("A")
        page.evaluate("sample.qwerty=true")
        expect(board).to_have_attribute("data-layout", "qwerty")
        rows = board.evaluate("""el => {
          const lines = {};
          for (const b of el.querySelectorAll("button")) {
            const y = b.offsetTop;
            lines[y] = (lines[y] || "") + b.textContent;
          }
          return Object.values(lines);
        }""")
        assert rows[:3] == ["1234567890", "QWERTYUIOP", "ASDFGHJKL"], rows
        assert len(rows)==4 and rows[3].startswith("ZXCVBNM"), rows
        tap("Z")
        expect(page.locator("#mine .mineTyping")).to_contain_text("AZ")
        page.evaluate("sample.qwerty=false")
        expect(board).to_have_attribute("data-layout", "azerty")
        tap("Backspace")
        tap("Backspace")
        for char in "3900":
            tap(char)
        tap("Show matches  ·  2")
        expect(page.locator(".mineRsLine .hit")).to_have_count(2)
        tap("Primary only")
        expect(page.locator(".mineRsLine .hit")).to_have_count(1)
        expect(gold).to_have_count(0)
        tap("Primary only")
        tap("Torite · Ship")
        expect(page.locator(".minePlace")).to_have_count(1)
        tap("Nyx")
        expect(page.locator(".mineSystems .selected")).to_have_text("Nyx")
        expect(page.locator(".minePlace")).to_have_count(1)
        expect(page.locator(".minePlace")).to_contain_text("Levski")
        tap("All systems")
        tap("RS 3900")
        expect(page.locator(".minePlace")).to_contain_text(["Moon","Levski"])
        tap("RS 3900")
        expect(page.locator(".minePlace")).to_contain_text(["Moon","Levski"])
        tap("‹  Back")
        tap("Near me")
        expect(page.locator(".mineHelp")).to_contain_text("Nyx only")
        tap("Moon")
        expect(ore_names).to_have_text(["Borase", "Gold", "Ice", "Torite", "Tungsten"])
        tap("Primary only")
        expect(ore_names).to_have_text(["Ice", "Torite"])
        expect(page.locator(".mineArea")).to_contain_text("Moon")
        expect(gold).to_have_count(0)
        tap("Near me")
        tap("Levski")
        expect(page.locator(".minePrimary")).to_have_attribute("aria-pressed","true")
        expect(gold).to_contain_text("3585")
        expect(page.locator(".mineOre")).to_have_count(2)
        tap("Primary only")
        torite = page.get_by_role("button", name="Torite · Ship")
        expect(torite).to_contain_text("11700")
        expect(torite.locator("[data-estimated]")).to_contain_text("7800")
        expect(torite).not_to_contain_text("15600")
        expect(page.locator("#tabStrip button")).to_have_count(6)
        expect(page.locator("#connectionPanel")).to_be_hidden()
        tap("Toggle connection panel")
        expect(page.locator("#connectionPanel")).to_be_visible()
        expect(page.locator("#settings")).to_have_attribute("aria-expanded", "true")
        expect(page.locator("#mine")).to_be_hidden()
        page.evaluate("sample.frame.actor.state.locomotion = 1")
        page.wait_for_selector("#root.foot", timeout=2500)
        tap("Toggle connection panel")
        expect(page.locator("#connectionPanel")).to_be_hidden()
        expect(page.locator("#settings")).to_have_attribute("aria-expanded", "false")
        expect(page.locator(".mineArea")).to_contain_text("Levski")
        page.evaluate("""window.logHint = {name:'Old port',system:'Nyx',site:'StarMapObject.B',
            observed:'2026-01-02 10:17:23',moved:false}""")
        tap("Near me")
        expect(page.locator(".mineHelp").first).to_contain_text("10:17 UTC")
        tap("Log · Moon")
        expect(page.locator(".mineArea")).to_contain_text("Moon")
        page.evaluate("window.logHint.moved=true")
        tap("Near me")
        expect(page.locator(".mineHelp").first).to_contain_text("Left area")
        expect(page.get_by_role("button", name="Log · Moon")).to_have_count(0)
        tap("Cancel search")
        page.evaluate("window.logHint.system='Stanton'")
        tap("Near me")
        expect(page.locator(".mineHelp").first).to_contain_text("Nyx only")
        tap("Cancel search")
        page.evaluate("""sample.frame.actor.state.location.hierarchy.push(
           {id:'B', display_name:'Localized name'}
        )""")
        page.wait_for_timeout(350)
        tap("Near me")
        expect(page.locator(".mineArea")).to_contain_text("Moon")
        # Gold is primary elsewhere and has two local grades. Use the best local one.
        nearby = ["Ice", "Torite", "Gold", "Tungsten", "Borase"]
        expect(ore_names).to_have_text(nearby)
        def place(*nodes):
            page.evaluate("nodes => sample.frame.actor.state.location.hierarchy=nodes", list(nodes))
            page.wait_for_timeout(350)

        nyx = {"id":"NyxSolarSystem","display_name":"Nyx System"}
        place(nyx)
        tap("Near me")
        expect(page.locator(".mineArea")).to_contain_text("Moon")
        expect(page.locator(".mineCaption")).to_contain_text("Last known area")
        expect(ore_names).to_have_text(nearby)
        tap("Choose area")
        tap("Levski")
        tap("Near me")
        expect(page.locator(".mineArea")).to_contain_text("Moon")
        place(nyx, {"id":"A","display_name":"Levski"})
        tap("Near me")
        expect(page.locator(".mineArea")).to_contain_text("Levski")
        expect(page.locator(".mineCaption")).not_to_contain_text("Last known area")
        place({"id":"PyroSolarSystem","display_name":"Pyro System"})
        tap("Near me")
        expect(page.locator(".mineHelp").first).to_contain_text("Pyro only")
        tap("Cancel search")
        assert page.evaluate("loads") == ["LIVE"]
        page.reload()
        tap("Mining")
        expect(page.locator(".mineOre")).to_have_count(5)
        place(nyx)
        tap("Near me")
        expect(page.locator(".mineArea")).to_contain_text("Levski")
        expect(page.locator(".mineCaption")).to_contain_text("Last known area")
        page.evaluate("sample.game_build = 'mismatched'")
        expect(page.locator("#mine")).to_contain_text("Update the LIVE catalogue")
        expect(page.locator(".mineOre")).to_have_count(0)
        assert page.evaluate("loads") == ["LIVE"]
        assert not page.evaluate("commands")
        assert not errors, errors
        browser.close()
    print("Ore search, RS collisions, area, context, build isolation and no game actions passed.")


if __name__ == "__main__":
    main()
