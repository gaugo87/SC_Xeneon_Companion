"""Exercise the Mining view with a synthetic local catalogue. No game connection."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB


MINING = r"""
const original = __TAURI__.core.invoke;
window.loads = [];
const ore = (name, base, rocks, provider) => ({
  provider, name, mode: 'SpaceShip_Mineables', base, rocks, rs: base * rocks
});
__TAURI__.core.invoke = async (method, args) => {
  if (method === 'last_place') return window.logHint || null;
  if (method !== 'mining') return original(method, args);
  loads.push(args.channel);
  return {
    build: args.expected,
    deposits: [
      ore('Torite (Ore)', 3900, 1, 'a'), ore('Torite (Ore)', 3900, 3, 'a'),
      ore('Torite (Ore)', 3900, 2, 'b'), ore('Gold (Ore)', 3900, 1, 'b')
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
        expect(page.locator(".mineOre")).to_have_count(2)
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
        tap("Torite · Ship")
        expect(page.locator(".minePlace")).to_have_count(1)
        tap("Nyx")
        expect(page.locator(".mineSystems .selected")).to_have_text("Nyx")
        expect(page.locator(".minePlace")).to_have_count(1)
        expect(page.locator(".minePlace")).to_contain_text("Levski")
        tap("All systems")
        tap("RS 7800 ×2")
        expect(page.locator(".minePlace")).to_contain_text("Moon")
        tap("‹  Back")
        tap("Near me")
        expect(page.locator(".mineHelp")).to_contain_text("Nyx only")
        tap("Levski")
        expect(page.locator(".mineOre")).to_have_count(1)
        expect(page.locator(".mineOre")).to_contain_text("11700")
        expect(page.locator(".mineOre")).not_to_contain_text("7800")
        expect(page.locator("#tabStrip button")).to_have_count(5)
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
