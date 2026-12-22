"""Test the compiled blueprint UI on an isolated page with synthetic catalogue data."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB
from mining_panel import MINING


PLANS = r"""
const mineInvoke = __TAURI__.core.invoke;
const plan = {id:'sample1', tier:0, name:'<EM3>Test Drive</EM3>', product:'sample1',
              seconds:810, missions:7, standard:false};
const mat = name => ({name, quantity:0.35, unit:'standardCargoUnits', quality:100,
                      optional:false, choice:0});
const result = {
  materials:[mat('<em>Gold</em>'),mat('<EM3>[!]</EM3> Torite')], choices:[{take:1,options:2}], incomplete:false,
  sources:Array.from({length:7},(_,i)=>({title:'Opportunity '+i, giver:'Example', variants:2,
    pool:5, rank:'Applicant', once:false}))
};
result.sources[0].title='New Defense Contract: ~mission(TargetName) Elimination <EM4>[100 Rep] [BP]</EM4>';
result.sources[1].title='Pilot in Distress <EM4>[100 Rep] [BP]*</EM4>';
result.sources[2].title='<EM3>DIRECT</EM3> | ~mission(Location|name) > ~mission(Destination|name) <EM4>[-20/200 Rep]</EM4>';
result.sources[3].title='Wanted: Mira [HRT] &lt;em4&gt;[BP]&lt;/em4&gt;';
result.sources[4].title='~mission(Contractor|BlackBoxRecoverTitleVeryEasy)';
result.sources[5].title='Bounty <EM4>[50/100/175/400/425/500/1000/2000/4000/8000/16000 Rep] [BP]*</EM4>';
result.sources[6].title='Trial <img src=x> [test]';
result.sources[0].giver='<EM3>Example</EM3>';
result.sources[0].rank='<EM>Applicant</EM>';
__TAURI__.core.invoke = async (method,args) => {
  if(method==='journal')return {current:"current",scanning:false,missing:false,partial:false,
    hotfix_sessions:args.channel==="LIVE"?["old"]:[],
    events:args.channel==="LIVE"?(window.planLogs||[]).filter(e=>e.seq>args.after):[]};
  if(method==='blueprints')return {patch:window.gamePatch||'5.0.0',plans:window.gearPlans||[
    {...plan,added:window.noBaseline?null:!window.noAdditions},
    {...plan,name:'Standard',id:'sample2',missions:0,standard:true,added:window.noBaseline?null:false}
  ]};
  if(method==='blueprint_detail'){
    window.detailId=args.id
    if(args.id==='sample1')return window.craftFixture||result;
    return {...result,sources:[],incomplete:true};
  }
  return mineInvoke(method,args);
};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + MINING + PLANS)
        page.goto((dist / "index.html").as_uri())

        def tap(label):
            page.get_by_role("button", name=label, exact=True).evaluate("""e => {
              const box = e.getBoundingClientRect();
              const x = (box.x + box.width/2) / innerWidth;
              const y = (box.y + box.height/2) / innerHeight;
              window.panelTap(1,true,x,y); window.panelTap(1,false,x,y);
            }""", timeout=2500)

        tap("Blueprints")
        tap("Search blueprints")
        for char in "TEST":
            tap(char)
        tap("Test Drive")
        expect(page.locator(".bpCount")).to_have_text("7 missions")
        expect(page.locator("#plans")).to_contain_text("13m 30s")
        expect(page.locator(".bpMat").first).to_contain_text("0.35 SCU")
        expect(page.locator(".bpMat").first).to_contain_text("Choose 1 of 2")
        expect(page.locator(".bpMission")).to_have_count(0)
        expect(page.locator(".bpMat").last).to_contain_text("[!] Torite")
        expect(page.get_by_role("button", name="Simulator")).to_have_count(0)
        tap("7 missions")
        rows = page.locator(".bpMission")
        expect(rows).to_have_count(7)
        expect(rows.first.locator(".contractName")).to_have_text("New Defense Contract: Target Elimination")
        expect(rows.first.locator(".rewardTag")).to_have_text(["100 Rep", "BP"])
        assert page.evaluate("Missions.displayTitle('Contrat de défense · ~mission(TargetName)')") == "Contrat de défense · Cible"
        page.evaluate("sample.language='fr'")
        expect(rows.first.locator("small").last).to_contain_text("Rang min.")
        expect(rows.first.locator(".contractName")).to_have_text("New Defense Contract: Target Elimination")
        page.evaluate("sample.language='en'")
        expect(rows.first.locator("small").last).to_contain_text("Min. rank")
        expect(rows.nth(1).locator(".planTag")).to_have_text("BP*")
        expect(rows.nth(2).locator(".contractName")).to_have_text("DIRECT | Location > Destination")
        expect(rows.nth(2).locator(".repTag")).to_have_text("-20/200 Rep")
        expect(rows.nth(3).locator(".contractName")).to_have_text("Wanted: Mira [HRT]")
        expect(rows.nth(4)).to_contain_text("Black Box Recover Very Easy")
        expect(rows.nth(5).locator(".repTag")).to_have_text("50/…/16000 Rep")
        assert "425/500" in rows.nth(5).locator("strong").get_attribute("title")
        expect(rows.nth(6)).to_contain_text("Trial <img src=x> [test]")
        expect(rows.locator("img")).to_have_count(0)
        labels = page.locator("#plans").text_content().lower()
        assert all(t not in labels for t in ("<em", "</em", "&lt;em", "~mission(", "[targetname]"))
        assert page.evaluate("ObjectiveText.display('<EM3>Wave 1</EM3>', '', '')") == "Wave 1"
        assert page.evaluate("""async () => {
          const info = await __TAURI__.core.invoke("blueprint_detail", {id:"sample1"})
          return info.sources[0].title.endsWith("<EM4>[100 Rep] [BP]</EM4>")
        }""")
        expect(page.locator(".bpCount")).to_have_attribute("aria-expanded", "true")
        listing = page.locator("#plans .touchList")
        listing.evaluate("""box => {
          const r = box.getBoundingClientRect();
          const x = (r.x+100)/innerWidth, y = (r.bottom-30)/innerHeight;
          window.panelTap(3,true,x,y);
          window.panelMove(3,x,y-0.31);
          window.panelTap(3,false,x,y-0.31);
        }""")
        assert listing.evaluate("box => box.scrollTop") > 100
        tap("7 missions")
        expect(page.locator(".bpMission")).to_have_count(0)
        tap("Choose blueprint")
        expect(page.locator(".bpEntry")).to_have_count(1)
        tap("Choose blueprint")
        tap("Find Gold in Mining")
        expect(page.locator(".mineOre")).to_have_count(1)
        expect(page.locator(".mineOre")).to_contain_text("Gold")
        tap("Blueprints")
        expect(page.locator(".bpCount")).to_have_text("7 missions")
        tap("‹  Back")
        tap("Clear search")
        expect(page.locator(".bpFilters button")).to_have_text(["All","Mission rewards","Owned","New"])
        tap("New")
        expect(page.locator("#plans .mineCaption strong")).to_have_text("1 new blueprint in 5.0.0")
        expect(page.locator(".bpEntry")).to_have_count(1)
        expect(page.locator(".bpEntry")).to_contain_text("Test Drive")
        tap("Test Drive")
        tap("‹  Back")
        expect(page.locator(".bpFilters .selected")).to_have_text("New")
        tap("Owned")
        expect(page.locator(".bpEntry")).to_have_count(1)
        expect(page.locator(".bpOwned")).to_have_count(1)
        tap("Standard")
        expect(page.locator(".bpStamp")).to_contain_text("Default blueprint")
        expect(page.locator(".bpCount")).to_have_count(0)
        expect(page.locator("#plans")).to_contain_text("Incomplete recipe")
        tap("‹  Back")
        # A HOTFIX receipt updates LIVE ownership once, even with Blueprints open.
        page.evaluate("""() => {
          window.planLogs = ["Test Drive", "Test Drive", "Standard", "<EM4>Test Drive Red</EM4>"].map((title,i)=>({
            seq:i+1,at:"2026-03-01T10:00:00.000Z",session:"old",build:"0",kind:"blueprint",title,mission:""}))
        }""")
        expect(page.locator(".bpOwned")).to_have_count(2,timeout=6000)
        expect(page.locator(".bpSummary")).to_contain_text("Unmatched · 1")
        tap("Unmatched · 1")
        expect(page.locator(".bpUnmatched")).to_have_text(["Test Drive Red"])
        tap("Back")
        tap("New")
        # Journal receipts, including a default plan, do not change patch additions.
        expect(page.locator(".bpName")).to_have_text(["Test Drive"])
        expect(page.locator(".bpOwned")).to_have_count(1)
        assert page.evaluate("Blueprints.displayed()")["examples"]==["Test Drive"]
        tap("Owned")
        tap("Test Drive")
        expect(page.locator(".bpStamp")).to_contain_text("Received")
        tap("‹  Back")
        expect(page.locator(".bpFilters .selected")).to_have_text("Owned")
        tap("Search blueprints")
        tap("T")
        expect(page.locator(".bpOwned")).to_have_count(2)
        tap("E")
        expect(page.locator(".bpOwned")).to_have_count(1)
        tap("Cancel search")
        page.evaluate("sample.language='fr'")
        expect(page.locator(".bpFilters .selected")).to_have_text("Possédés")
        page.evaluate("sample.language='en'")
        expect(page.locator(".bpFilters .selected")).to_have_text("Owned")
        page.evaluate("""() => {
          const result=window.craftFixture={choices:[],sources:[],incomplete:false}
          result.materials=['Riccite','Beryl','Beradom'].map(name=>({name,quantity:1,unit:"pcs",choice:null,quality:0}))
          const mod=(key,a,b,inverse=false)=>({key,ranges:[[0,1000,a,b]],inverse,additive:false})
          result.crafting={base:{Weapon_FireRate:600,Weapon_Damage:17.5},slots:[
            [mod('Weapon_Recoil_Kick',1.4,.6),mod('Weapon_Recoil_Handling',1.4,.6,true)],
            [mod('Weapon_FireRate',.88,1.12)],[mod('Weapon_Damage',.925,1.075)]]}
        }""")
        tap("Test Drive")
        launcher = page.locator("#plans > .bpSimulate")
        expect(launcher).to_have_text("Crafting simulator")
        expect(page.locator("#plans .mineNote")).to_have_count(0)
        assert launcher.evaluate("""button => {
          const panel=button.closest('#plans'), list=panel.querySelector('.touchList')
          const rect=button.getBoundingClientRect(), bounds=panel.getBoundingClientRect()
          const last=list.querySelector('.bpMat:last-child').getBoundingClientRect()
          return rect.top >= list.getBoundingClientRect().bottom && rect.height >= 64
            && rect.width >= bounds.width * .95
            && Math.abs((rect.top-last.bottom)-(bounds.bottom-rect.bottom)) <= 1
            && rect.bottom <= bounds.bottom && list.scrollHeight <= list.clientHeight + 1
        }""")
        tap("Simulator")
        expect(launcher).to_have_count(0)
        tap("Quality · Riccite")
        for value in ("750", "875", "900"):
            for digit in value:
                tap(digit)
            tap("Apply" if value == "900" else "Next")
        expect(page.locator(".craftMetric strong")).to_have_text(["×0.8","654RPM","18.55"])
        expect(page.locator(".craftDelta")).to_have_text(["−20 %","+9 %","+6 %","+20 %"])
        page.locator(".craftRail").first.evaluate("""e=>{
          const b=e.getBoundingClientRect(),y=(b.top+b.height/2)/innerHeight
          window.panelTap(3,true,b.left/innerWidth,y)
          window.panelMove(3,b.right/innerWidth,y)
          window.panelTap(3,false,b.right/innerWidth,y)
        }""")
        expect(page.locator(".craftNumber").first).to_have_text("Q 1000")
        tap("Quality · Beradom")
        for digit in "1001":
            tap(digit)
        expect(page.locator(".craftPadActions button").last).to_be_disabled()
        tap("Cancel")
        tap("Reset to Q 500")
        expect(page.locator(".craftNumber")).to_have_text(["Q 500"]*3)
        tap("‹  Back")
        expect(page.locator(".bpMat")).to_have_count(3)
        expect(launcher).to_be_visible()
        tap("‹  Back")
        page.evaluate("""() => {
          window.craftFixture.materials.push({name:'Gold',quantity:1,unit:'pcs',quality:0,optional:false,choice:null})
          window.craftFixture.crafting.slots.push([])
        }""")
        tap("Test Drive")
        expect(page.locator(".bpMat")).to_have_count(4)
        assert page.locator("#plans .touchList").evaluate("e => e.scrollHeight <= e.clientHeight + 1")
        expect(launcher).to_be_visible()
        page.evaluate("sample.game_build = 'mismatched'")
        expect(page.locator("#plans")).to_contain_text("Update the LIVE catalogue")
        expect(page.locator(".bpMat")).to_have_count(0)
        page.evaluate("window.noBaseline=true;sample.game_build=sample.builds[0]")
        expect(page.locator(".bpEntry")).to_have_count(2)
        expect(page.locator(".bpFilters button")).to_have_text(["All","Mission rewards","Owned"])
        unavailable=page.evaluate("Blueprints.filtered('New','Standard')")
        assert not unavailable["shown"] and unavailable["comparisonAvailable"] is False
        assert "No previous catalogue" in unavailable["status"] and "count" not in unavailable
        expect(page.locator(".bpFilters .selected")).to_have_text("All")
        expect(page.locator(".bpEntry")).to_have_count(2)
        page.evaluate("window.noBaseline=false;window.noAdditions=true;window.gamePatch='5.0.1';sample.builds[0]=sample.game_build='12344'")
        expect(page.locator(".bpFilters button")).to_have_text(["All","Mission rewards","Owned","New"])
        tap("New")
        expect(page.locator("#plans")).to_contain_text("No blueprints added since the previous catalogue")
        expect(page.locator("#plans .mineCaption strong")).to_have_text("0 new blueprints in 5.0.1")
        assert page.evaluate("Blueprints.displayed()")["count"]==0
        # A search narrows the rows, not the number of additions in the patch.
        page.evaluate("""() => {
          window.gearPlans=Array.from({length:8},(_,i)=>({
            id:"added"+i,name:"Reward "+i,product:"Item"+i,tier:0,seconds:10,missions:0,standard:false,added:true
          }))
          sample.builds[0]=sample.game_build="12345"
        }""")
        expect(page.locator(".bpEntry").first).to_contain_text("Reward 0")
        page.evaluate("Blueprints.filtered('New','Reward 2')")
        expect(page.locator("#plans .mineCaption strong")).to_have_text("8 new blueprints in 5.0.1")
        expect(page.locator(".bpName")).to_have_text(["Reward 2"])
        assert page.evaluate("Blueprints.displayed()")["patch"]=="5.0.1"
        # Match by technical part within one complete set without guessing
        # across variants, tiers, duplicate titles or conflicting labels.
        page.evaluate("""() => {
          const gear=(family,variant,names)=>names.map((name,i)=>{
            const product=family+"_"+["core","legs","arms","helmet"][i]+"_01_"+variant
            return {id:product,product,name,tier:0,seconds:10,missions:0,standard:false}
          })
          window.gearPlans=[
            ...gear("test_heavy","01",["Atlas Core Red","Atlas Legs Red","Atlas Arms Red","Atlas Core Red"]),
            ...gear("test_heavy","02",["Atlas Core Tan","Atlas Legs Tan","Atlas Helmet Red","Atlas Helmet Tan"]),
            ...gear("other","01",["B Core Red","B Legs Tan","B Arms Red","B Core Red"]),
            ...gear("light","01",["C Core","C Legs","C Arms","C Core"]).map((p,i)=>({...p,tier:i===0?1:0})),
            ...gear("same","01",["Shared Core"]),...gear("second","01",["Shared Core"])]
          window.planLogs=["Atlas Arms Tan","Atlas Helmet Red","Atlas Core Red","B Helmet Red","C Helmet","Shared Core"]
            .map((title,i)=>({...planLogs[0],seq:i+1,title}))
          sample.builds[0]=sample.game_build="12346"
        }""")
        expect(page.locator(".bpEntry").first).to_contain_text("Atlas Arms Red")
        expect(page.locator(".bpFilters button")).to_have_text(["All","Mission rewards","Owned"])
        tap("Owned")
        expect(page.locator(".bpSummary")).to_contain_text("Unmatched · 3",timeout=6000)
        expect(page.locator(".bpName")).to_have_text(["Atlas Arms Tan","Atlas Core Red","Atlas Helmet Red"])
        for label,product in [("Atlas Core Red","core_01_01"),("Atlas Helmet Red","helmet_01_01"),
                              ("Atlas Arms Tan","arms_01_02")]:
            tap(label)
            assert page.evaluate("window.detailId")=="test_heavy_"+product
            tap("‹  Back")
        page.evaluate("Blueprints.filtered('Owned','Atlas')")
        assert page.evaluate("Blueprints.displayed()")["examples"]==["Atlas Arms Tan","Atlas Core Red","Atlas Helmet Red"]
        assert not page.evaluate("commands")
        assert not errors, errors
        browser.close()
    print("Blueprint search, choices, rewards, ore navigation and build isolation passed.")


if __name__ == "__main__":
    main()
