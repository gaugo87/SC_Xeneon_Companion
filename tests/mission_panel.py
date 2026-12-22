"""Offline contract tracking, menu navigation and build isolation."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB
from mining_panel import MINING
from blueprint_panel import PLANS

CONTRACTS = r"""
const beforeMissions=__TAURI__.core.invoke;
window.requests=[];
sample.contract={id:"mission-a",giver:"Example",title:"A long mission title that should wrap on this panel",
  current:"Transport the recovered cargo containers to the next distribution centre",
  history:["Start","Fly","Land","Find","Load","Depart"],completed:6,total:8,ends:Date.now()+65000};
__TAURI__.core.invoke=async(method,args)=>{
  if(method!=="mission_info")return beforeMissions(method,args);
  requests.push(args.id);
  if(args.id==="unknown")return null;
  if(args.id.startsWith("fuel")){
    const requested_fuel=({fuel:"Both",fuelH:"Hydrogen",fuelQ:"Quantum",fuelMissing:"Both"})[args.id]
    const constants={}
    if(requested_fuel!=="Quantum")constants.fuelrate="960"
    if(requested_fuel!=="Hydrogen"&&args.id!=="fuelMissing")constants.qtfuelrate="2160"
    return {rank:null,gain:null,ranks:[],rewards:[],alternate_brief:true,title:"Convoy",
      hints:{objectives:["Go to ~mission(Location)"],constants,requested_fuel},
      brief:"~mission(Location) : <EM4>~mission(FuelRate)</EM4> aUEC par SCU d’Hydrogène et de  <EM4>[QTFuelRate] aUEC par SCU de Quantum </EM4>, merci."}
  }
  if(args.id==="escort")return {rank:null,gain:null,ranks:[],rewards:[],alternate_brief:true,
    title:"Protect ~mission(Objects) and Escort Employees <EM4>[100 Rep] [BP]</EM4>",
    hints:{objectives:["Go to ~mission(Location)"],constants:{scripamount:"2"}},
    brief:"Protection : <EM4>~mission(Objects)</EM4> / [objects]. Lieu : ~mission(Lieu|Adress). Prime : ~mission(ScripAmount)."};
  if(args.id==="order")return {rank:null,gain:null,ranks:[],rewards:[],alternate_brief:true,
    hints:{objectives:["Deliver ~mission(amount)/~mission(total) ~mission(item) to ~mission(Destination|ListAll)"],
      constants:{system:"Nyx",hint_tool:"Mining tool"}},
    brief:"Système : [system]. Destination : ~mission(Destination). ~mission(Hint_Tool) / ~mission(UnknownField). [BP]"};
  if(args.id==="sections")return {rank:"Applicant",gain:null,ranks:[],rewards:[],
    hints:{objectives:[],constants:{targetname:"Pilot // Alias //",location:"Depot"}},
    brief:"Dispatch\\n// NOTIFICATION //\\nNom : ~mission(TargetName)\\nRisque : [danger]\\n\\n"+
      "/// DERNIÈRE LOCALISATION CONNUE /// ~mission(Location) // NOTES // https://example.org/a/b\\n"+
      "Check sector A / B. ".repeat(50)+"End // unfinished"};
  if(args.id==="bounty")return {rank:null,gain:null,ranks:[],rewards:[],
    title:"Verified Bounty: ~mission(TargetName) | ~mission(Danger) <EM4>[50 Rep] [BP]*</EM4>",
    hints:{objectives:["Locate and neutralize ~mission(TargetName) at ~mission(Location|Address).",
      "Neutralize ~mission(TargetName)","Go to ~mission(Location)"],constants:{system:"Nyx",danger:"Low risk"}},
    alternate_brief: sample.brief_revision===1,
    brief:sample.brief_revision===1?"Cible : ~mission(TargetName) — ~mission(System) — ~mission(Location|Address)":
      "NAME: <EM4>~mission(TargetName)</EM4>\\nSYSTEM: ~mission(System)\\n"+
      "RISK: ~mission(Danger)\\nLAST KNOWN LOCATION: ~mission(Location|Address)\\nKNOWN AFFILIATIONS: <None>"};
  if(args.id==="ambush")return {rank:null,gain:null,ranks:[],rewards:[],
    hints:{objectives:["Ambush the incoming ~mission(AmbushTarget).","Ambush ~mission(AmbushTarget)",
      "~mission(AmbushTarget) Inbound, Hold Position","Go to ~mission(Location)"],constants:{scripamount:"1"}},
    brief:"Approval code: = ~mission(ApprovalCode)\\n\\nFOR IMMEDIATE PROCESSING\\n\\n"+
      "Intercept a <EM4>~mission(AmbushTarget)</EM4> at ~mission(Location|Address). "+
      "Wait for the ~mission(AmbushTarget). Bonus ~mission(ScripAmount) MG Scrip."};
  return {title:"Example",giver:"Issuer",rank:"Applicant",brief:"FOR IMMEDIATE PROCESSING\\n\\n<EM4>Test briefing</EM4> ~mission(Location|Address) " +
    "> About us <\\nCollect <EM>salvage</EM> at the depot.\\n> Requirements <\\n"+"Long text. ".repeat(100),
    gain:100,ranks:[{name:"Senior",threshold:1650,runs:17}],
    rewards:args.id==="mission-a"?[
      {id:"sample1",name:"<EM4>Test Drive</EM4>",tier:0,probability:0.2},
      {id:"sample2",name:"Standard",tier:0,probability:null},
      {id:"sample1",name:"Test Drive II",tier:1,probability:null},
      {id:"unknown",name:"Standard",tier:null,probability:null}
    ]:[]}
};
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + MINING + PLANS + CONTRACTS + """
          const previous=__TAURI__.core.invoke
          window.indexLoads=0
          __TAURI__.core.invoke=async(method,args)=>{
            if(method==='blueprints'){
              window.indexLoads++
              await new Promise(resolve=>window.releaseIndex=resolve)
            }
            return previous(method,args)
          }
        """)
        page.goto((dist / "index.html").as_uri())

        def tap(label):
            page.get_by_role("button", name=label, exact=True).evaluate("""e => {
              const box = e.getBoundingClientRect();
              const x = (box.x + box.width/2) / innerWidth;
              const y = (box.y + box.height/2) / innerHeight;
              window.panelTap(1,true,x,y); window.panelTap(1,false,x,y);
            }""", timeout=2500)

        tap("Contracts")
        expect(page.locator(".msActive")).to_contain_text("Transport")
        expect(page.locator(".msPrevious")).to_contain_text("Depart")
        links = page.locator("#missions button.navLink")
        expect(links).to_have_count(5)
        assert links.evaluate_all("""items=>items.every(b=> b.querySelectorAll("svg").length===2 &&
            b.querySelector(".navArrows") && b.clientHeight>=47 && b.scrollWidth<=b.clientWidth+1 &&
            getComputedStyle(b).clipPath==='none')""")
        expect(page.locator(".msSummary")).to_contain_text("Test briefing —")
        assert page.locator("#missions").evaluate("e => e.scrollHeight <= e.clientHeight+1")
        assert page.locator(".msSummary").bounding_box()["height"] >= 108
        tap("Objectives")
        expect(page.locator(".msDone")).to_have_count(6)
        expect(page.locator("#missions .navBack svg.navArrows")).to_have_count(1)
        expect(page.locator(".msNow")).to_contain_text("Transport")
        tap("Back to mission")
        tap("Full briefing")
        expect(page.locator(".msBrief")).to_contain_text("—")
        expect(page.locator(".msBrief")).to_contain_text("Collect salvage at the depot.")
        assert r"\n" not in page.locator(".msBrief").text_content()
        assert page.locator("#missions .touchList").evaluate("e=>e.scrollHeight>e.clientHeight")
        page.evaluate("sample.contract.current='Unload'")
        page.wait_for_timeout(330)
        expect(page.locator(".msBrief")).to_be_visible()
        tap("Back to mission")
        expect(page.locator(".msActive")).to_contain_text("Unload")
        tap("Base rep +100")
        expect(page.locator(".msRank").last).to_contain_text("17")
        tap("Back to mission")
        tap("Blueprint rewards")
        # Open rewards before visiting Blueprints. One delayed catalogue read
        # serves all rows, without replacing the button while it is pressed.
        rows=page.locator(".msReward")
        expect(rows).to_have_count(4)
        expect(rows.first).to_contain_text("20%")
        assert page.evaluate("window.indexLoads")==1
        page.evaluate("window.beforeIndex=document.querySelector('.msReward');window.releaseIndex()")
        marked=page.locator(".msReward.bpOwned .msRewardName")
        expect(marked).to_have_text(["Standard"])
        expect(rows.nth(1)).to_have_attribute("aria-description","Default blueprint")
        assert page.evaluate("beforeIndex===document.querySelector('.msReward')")
        # A new receipt must update the open list, without matching another
        # tier or an unlinked item sharing a default blueprint's display name.
        page.evaluate("""window.planLogs=[{seq:1,at:"2026-03-01T10:00:00.000Z",
          session:"old",build:"1",kind:"blueprint",title:"Test Drive",mission:""}]""")
        expect(marked).to_have_text(["Test Drive","Standard"],timeout=6000)
        expect(rows.first).to_have_attribute("aria-description","Received · Journal")
        expect(page.locator(".msReward .bpCheck svg")).to_have_count(2)
        expect(rows.first.locator("b")).to_have_text("20%")
        expect(rows.first.locator("i")).to_have_text("›")
        tap("Test Drive")
        expect(page.locator(".bpLabel")).to_contain_text("Test Drive")
        expect(page.locator(".bpStamp")).to_contain_text("Received")
        tap("Contracts")
        expect(marked).to_have_text(["Test Drive","Standard"])
        assert page.evaluate("window.indexLoads")==1
        tap("Back to mission")
        assert page.evaluate("requests")==["mission-a"]
        page.evaluate("sample.contract={...sample.contract,id:'mission-b',current:'Fly home',ends:null}")
        expect(page.locator(".msActive")).to_contain_text("Fly home")
        expect(page.locator(".msSummary")).to_contain_text("Test briefing")
        expect(page.get_by_role("button", name="Blueprint rewards")).to_have_count(0)
        expect(page.locator("#contractTime")).to_have_count(0)
        page.evaluate("""sample.contract={...sample.contract,id:"ambush",current:"Ambush Origin 135c",
            history:["Go to Asteroid Mining Base"],completed:1,total:2}""")
        summary = page.locator(".msSummary")
        expect(summary).to_contain_text("Intercept an Origin 135c at Asteroid Mining Base.")
        expect(summary).to_contain_text("Wait for the Origin 135c. Bonus 1 MG Scrip.")
        tap("Full briefing")
        full = page.locator(".msBrief")
        expect(full).to_contain_text("an Origin 135c")
        expect(full).not_to_contain_text("Approval code")
        page.evaluate("sample.contract.current='Ambush the incoming Test Fighter.'")
        expect(full).to_contain_text("Intercept a Test Fighter")
        page.evaluate("""sample.contract.history.push('Ambush Test Fighter');
            sample.contract.current='Hide Ship Signature'""")
        expect(full).to_contain_text("Wait for the Test Fighter")
        page.evaluate("sample.contract.history=[]")
        expect(full).to_contain_text("Intercept the target ship")
        expect(full).not_to_contain_text("[ambush target]")
        page.evaluate("sample.contract.current='Different Fighter Inbound, Hold Position'")
        expect(full).to_contain_text("Wait for the Different Fighter")
        page.evaluate("sample.contract.history=['Ambush Other Fighter']")
        expect(full).to_contain_text("Wait for the target ship")
        tap("Back to mission")
        page.evaluate("""sample.frame.actor.state.location={hierarchy:[{display_name:"Other system"}]};
            sample.contract={...sample.contract,id:"bounty",title:"Verified Bounty: Pilot One | VLRT (Solo)\\u00a0 <EM4>[50 Rep] [BP]*</EM4>",
            current:"Go to Terraformer",history:[]}""")
        expect(summary).to_contain_text("NAME: Pilot One SYSTEM: Nyx RISK: VLRT (Solo) LAST KNOWN LOCATION: Terraformer")
        tap("Full briefing")
        expect(full.locator("mark")).to_have_text(["Pilot One","Nyx","VLRT (Solo)","Terraformer"])
        expect(full).to_contain_text("KNOWN AFFILIATIONS: None")
        expect(page.locator("#missions .msNote")).to_have_count(0)
        page.evaluate("sample.brief_revision=1")
        expect(full).to_have_text("Cible : Pilot One — Nyx — Terraformer")
        expect(page.locator("#missions h2")).to_contain_text("Verified Bounty: Pilot One")
        expect(page.locator("#tabMissions")).to_have_text("Contracts")
        page.evaluate("sample.brief_revision=2")
        expect(full).to_contain_text("KNOWN AFFILIATIONS: None")
        page.evaluate("sample.contract.history=['Go to Terraformer'];sample.contract.current='Neutralize Pilot One'")
        expect(full).to_contain_text("LAST KNOWN LOCATION: Terraformer")
        page.evaluate("sample.contract.history.push('Go to Elsewhere')")
        expect(full).to_contain_text("LAST KNOWN LOCATION: —")
        tap("Back to mission")
        page.evaluate("""sample.contract={...sample.contract,title:"Unrelated title",history:[],
            current:"Locate and neutralize Pilot Two at Depot."}""")
        expect(summary).to_contain_text("NAME: Pilot Two SYSTEM: Nyx RISK: Low risk LAST KNOWN LOCATION: Depot")
        page.evaluate("sample.contract.current='Wait for information'")
        expect(summary).to_contain_text("NAME: —")
        expect(summary).to_contain_text("LAST KNOWN LOCATION: —")
        page.evaluate("""window.objectiveIndex={families:{bounty:'ContractTemplate.Bounty'},
            scopes:{'ContractTemplate.Bounty':['travelobjective_short']},
            pairs:[
              ['travelobjective_short,p','Go to ~mission(Location)','Rejoindre : ~mission(Location)'],
              ['another_short','Go to ~mission(Location)','Autre : ~mission(Location)'],
              ['bounty_obj_short','Neutralize ~mission(TargetName)','Neutralisez ~mission(TargetName)'],
              ['progress','Deliver ~mission(amount)/~mission(total) to ~mission(Location)',
                  'Livrer à ~mission(Location) : ~mission(amount)/~mission(total)'],
              ['invalid','Collect ~mission(Item)','Récolter ~mission(Target)'],
              ['label_a','Abort','Annuler'],['label_b','Abort','Arrêter']
            ]};sample.brief_revision=3;sample.contract.completed=1;sample.contract.history=['Go to Terraformer'];
            sample.contract.current='Neutralize Pilot One'""")
        expect(page.locator(".msActive strong")).to_have_text("Neutralisez Pilot One")
        expect(page.locator(".msPrevious")).to_contain_text("Rejoindre : Terraformer")
        expect(summary).to_contain_text("LAST KNOWN LOCATION: Terraformer")
        tap("Objectives")
        expect(page.locator(".msDone")).to_contain_text("Rejoindre : Terraformer")
        expect(page.locator(".msNow")).to_have_text("Neutralisez Pilot One")
        page.evaluate("sample.contract.current='Deliver 3/7 to Depot'")
        expect(page.locator(".msNow")).to_have_text("Livrer à Depot : 3/7")
        for raw in ["Collect Item", "Abort", "Untranslated stage"]:
            page.evaluate("value=>sample.contract.current=value", raw)
            expect(page.locator(".msNow")).to_have_text(raw)
        assert page.evaluate("ObjectiveText.display('Go to Base','bounty','2')") == "Go to Base"
        page.evaluate("window.objectiveIndex=null;sample.brief_revision=4;sample.contract.current='Neutralize Pilot One'")
        expect(page.locator(".msNow")).to_have_text("Neutralize Pilot One")
        expect(page.locator(".msDone")).to_contain_text("Go to Terraformer")
        tap("Back to mission")
        page.evaluate("""sample.contract={...sample.contract,id:'escort',
            title:'Protect Fuel Tanks and Escort Employees [100 Rep] [BP]',
            current:'Go to Asteroid Mining Base',history:[]}""")
        expect(summary).to_contain_text("Protection : Fuel Tanks / Fuel Tanks. Lieu : Asteroid Mining Base. Prime : 2.")
        tap("Full briefing")
        expect(full).to_contain_text("Fuel Tanks / Fuel Tanks")
        tap("Back to mission")
        hydrogen = "960 aUEC par SCU d’Hydrogène"
        quantum = "2160 aUEC par SCU de Quantum"
        for job, rates in [("fuel", hydrogen+" et de "+quantum), ("fuelH", hydrogen), ("fuelQ", quantum),
                           ("fuelMissing", hydrogen+" et de "+quantum.replace("2160", "—"))]:
            page.evaluate("id=>sample.contract={...sample.contract,id,title:'Convoy'}", job)
            # Wait for the full clause. The previous mixed job can already
            # contain the first rate while the next snapshot is in flight.
            ending = ", merci." if job in ("fuelH", "fuelQ") else " , merci."
            expected = "Asteroid Mining Base : "+rates+ending
            expect(summary).to_contain_text(expected)
            tap("Full briefing")
            expect(full).to_contain_text(expected)
            if job in ("fuelH", "fuelQ"):
                expect(full).not_to_contain_text("Quantum" if job=="fuelH" else "Hydrogène")
            tap("Back to mission")
        page.evaluate("""sample.contract={...sample.contract,id:'order',title:'Order',
            current:'Deliver 0/7 SCU of Aluminum to Levski',history:['Deliver 0/6 SCU of Quartz to Levski']}""")
        expect(summary).to_contain_text("Système : Nyx. Destination : Levski. Mining tool / —. [BP]")
        page.evaluate("""sample.contract.history.push('Deliver 0/7 SCU of Copper to Elsewhere')""")
        expect(summary).to_contain_text("Destination : —.")
        assert page.evaluate("ObjectiveText.display('Deliver ~mission(Item) to [location]','order','2')") == "Deliver — to —"
        page.evaluate("sample.contract={...sample.contract,id:'sections',current:'Fly home',history:[]}")
        headings = ["NOTIFICATION", "DERNIÈRE LOCALISATION CONNUE", "NOTES"]
        expect(summary.locator("h3")).to_have_text(headings)
        expect(summary.locator(".msSection").first.locator("p")).to_have_text("Nom : Pilot // Alias //\nRisque : —")
        assert page.locator("#missions").evaluate("e => e.scrollHeight <= e.clientHeight+1")
        scroller = page.locator("#missions .touchList")
        assert scroller.evaluate("""e=>{
          const b=e.getBoundingClientRect(),x=(b.x+30)/innerWidth,y=(b.y+b.height-10)/innerHeight
          window.panelTap(1,true,x,y);window.panelMove(1,x,y-.12);window.panelTap(1,false,x,y-.12)
          window.panelWheel(0,x,y) // Stop inertia before opening the full briefing.
          return e.scrollTop>0
        }""")
        tap("Full briefing")
        expect(full.locator("h3")).to_have_text(headings)
        assert scroller.evaluate("e=>e.scrollTop===0")
        for value in ["Dispatch","https://example.org/a/b","sector A / B","End // unfinished"]:
            expect(full).to_contain_text(value)
        expect(full.locator("mark")).to_have_text(["Pilot // Alias //", "—", "Depot"])
        tap("Back to mission")
        expect(summary.locator("h3")).to_have_text(headings)
        assert scroller.evaluate("e=>e.scrollTop>0")
        page.evaluate("sample.contract={...sample.contract,id:'unknown',current:'Fly home',history:[]}")
        expect(page.locator(".msSummary")).to_contain_text("No exact match")
        page.evaluate("sample.game_build='different'")
        expect(page.locator(".msSummary")).to_contain_text("Update the LIVE catalogue")
        expect(page.locator(".msActive")).to_contain_text("Fly home")
        page.evaluate("sample.contract=null")
        expect(page.locator(".msEmpty")).to_contain_text("No tracked contract")
        page.evaluate("sample.frame=null")
        expect(page.locator(".msEmpty")).to_contain_text("Waiting for telemetry")
        assert page.evaluate("requests")==["mission-a","mission-b","ambush","bounty","bounty","bounty","bounty","bounty","bounty","escort",
                                           "fuel","fuelH","fuelQ","fuelMissing","order","sections","unknown"]
        assert not page.evaluate("commands")
        assert not errors, errors
        browser.close()
    print("Mission steps, briefing, ranks, recipe, changes and signal loss passed.")


if __name__ == "__main__":
    main()
