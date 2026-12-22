"""Exercise the mission selector and multi-session journal with synthetic events."""
import os
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from assist_feedback import STUB
from blueprint_panel import PLANS
from mining_panel import MINING
from mission_panel import CONTRACTS


HISTORY = r"""
window.objectiveIndex={families:{},scopes:{},pairs:[
  ['ambush_obj_short','Ambush ~mission(AmbushTarget)','Embuscade ~mission(AmbushTarget)'],
  ['travelobjective_short','Go to ~mission(Location)','Rejoindre : ~mission(Location)']
]};
const oldInvoke=__TAURI__.core.invoke;
const current="2026-01-03T10:00:00.000Z",past="2026-01-01T10:00:00.000Z";
const rows=[];
function add(sec,mission,kind,title="",session=current,delta=null){
  rows.push({seq:rows.length+1,at:new Date(Date.parse(session)+sec*1000).toISOString(),
    session,build:"1",mission,kind,title,delta});
  return rows.length;
}
window.logEvent=add;
window.oldSession=past;
add(1,"a","definition","mission-a");
add(2,"a","accepted","Tracked");
add(3,"b","accepted","Untracked");
add(4,"b","accepted","Untracked");
add(5,"b","definition","ambush");
add(6,"b","objective","Go to Depot");
add(7,"b","objective","Ambush Demo ship");
add(8,"c","accepted","Unresolved");
add(9,"c","definition","bad");
add(10,"c","definition","bad-2");
add(11,"d","accepted","Aborted");add(12,"d","abandoned");
add(1,"p","accepted","Archive",past);
add(2,"p","completed","",past);add(2.005,"p","completed","",past);
add(2.1,"","wallet","",past,1500);
add(3,"","blueprint","Test Drive",past);
add(6,"q","accepted","Another",past);
add(7,"q","completed","",past);
add(12,"","refinery","Levski",past);rows.at(-1).order_count=1;
add(13,"","refinery","ARC-L1");rows.at(-1).order_count=3;
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="mission_info"&&args.id==="waves")return {
    brief:"Operation at <EM4>~mission(location|Address)</EM4>.",
    hints:{objectives:["Go to ~mission(Location)"],constants:{}},
    rank:null,gain:null,ranks:[],rewards:[]};
  if(method==="mission_info"&&args.id==="rescue")return {
    brief:"A client is reporting trouble near <EM4>~mission(Location|Address)</EM4>. Based on their comms…",
    hints:{objectives:["Go to ~mission(Location)"],constants:{}},
    rank:null,gain:null,ranks:[],rewards:[]};
  if(method==="journal")return {scanning:false,missing:false,partial:false,current,
    hotfix_sessions:args.channel==="LIVE"?[past]:[],excluded_sessions:window.foreignSessions||[],
    events:args.channel==="LIVE"?rows.filter(r=>r.seq>args.after):[]};
  return oldInvoke(method,args);
}
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        page = browser.new_page(viewport={"width": 2560, "height": 720})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.add_init_script(STUB + MINING + PLANS + CONTRACTS + HISTORY)
        page.goto((dist / "index.html").as_uri())

        def tap(label, then_hold=None):
            page.get_by_role("button", name=label, exact=True).evaluate("""(e, next) => {
              function touch(button, refresh) {
                const box=button.getBoundingClientRect();
                const x=(box.x+box.width/2)/innerWidth,y=(box.y+box.height/2)/innerHeight;
                window.panelTap(1,true,x,y);
                if(refresh)render();
                window.panelTap(1,false,x,y);
              }
              touch(e,false);
              if(next)touch(document.querySelector('#missions [aria-label="'+next+'"]'),true);
            }""", then_hold, timeout=2500)

        expect(page).to_have_title("SC Xeneon Companion")
        expect(page.locator("header")).to_contain_text("SC XENEON COMPANION")
        expect(page.locator("#journal")).to_be_visible()
        expect(page.locator("#journal")).to_contain_text("Embuscade Demo ship")
        tap("Event type")
        tap("Refining completed")
        expect(page.locator(".jrRow.refinery")).to_have_count(2)
        expect(page.locator(".jrRow.refinery").first).to_contain_text("3 Refinery orders completed")
        expect(page.locator(".jrRow.refinery").last).to_contain_text("Levski")
        expect(page.locator(".jrRow.refinery").first.locator(".jrHotfix")).to_have_count(0)
        expect(page.locator(".jrRow.refinery").last.locator(".jrHotfix")).to_have_text("HOTFIX")
        tap("Filter by date")
        tap("03 Jan 2026")
        expect(page.locator(".jrRow")).to_have_count(1)
        tap("Filter by date")
        tap("All dates")
        tap("Event type")
        tap("All events")
        assert page.locator(".jrFilters button").evaluate_all("""buttons=>buttons.length===3 &&
            buttons.every(b=>!b.classList.contains('navLink') && getComputedStyle(b).clipPath!=='none')""")
        expect(page.locator("#tabStrip button")).to_have_text(["Journal","Contracts","Blueprints","Mining","UEX","Ships"])
        tap("Toggle connection panel")
        expect(page.locator("#startup")).to_have_count(0)
        expect(page.locator("#configure")).to_contain_text("Advanced settings")
        assert page.locator("#retry").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        tap("Toggle connection panel")
        tap("Contracts")
        expect(page.locator(".msSummary mark")).to_have_text("—")
        assert page.locator(".msSummary mark").evaluate(
            "e=>getComputedStyle(e).color!==getComputedStyle(e.parentElement).color")
        tap("Accepted")
        expect(page.locator(".msRun")).to_have_count(3)
        expect(page.locator(".msLive")).to_have_count(1)
        tap("View Untracked")
        expect(page.locator("#missions h2")).to_have_text("Untracked")
        expect(page.locator(".msSummary")).to_contain_text("a Demo ship at Depot")
        expect(page.locator(".msSummary mark").first).to_have_text("Demo ship")
        expect(page.locator("#contractTime")).to_have_count(0)
        expect(page.locator(".msBadge")).to_have_text("Viewing")
        expect(page.locator(".msPrevious")).to_have_count(0)
        tap("Full briefing")
        expect(page.locator(".msBrief mark").first).to_have_text("Demo ship")
        tap("Back to mission")
        tap("Objectives")
        expect(page.locator(".msLogged")).to_have_text(["Rejoindre : Depot","Embuscade Demo ship"])
        tap("Back to mission")
        page.evaluate("sample.contract.current='A new live objective'")
        expect(page.locator(".msActive")).to_contain_text("Embuscade Demo ship")
        tap("Return to tracked mission")
        expect(page.locator(".msActive")).to_contain_text("A new live objective")
        # Select a row immediately and refresh between touch down and up, before
        # the next scheduled telemetry poll can hide a redundant picker redraw.
        tap("Accepted", then_hold="View Unresolved")
        expect(page.locator(".msSummary")).to_contain_text("No contract definition")
        expect(page.locator(".msSummary mark")).to_have_count(0)
        page.evaluate("sample.contract=null")
        # Wait for the next snapshot before tapping a menu whose layout depends on tracking.
        expect(page.get_by_role("button", name="Return to tracked mission")).to_have_count(0)
        expect(page.locator("#missions h2")).to_have_text("Unresolved")
        tap("Accepted")
        tap("Accepted history")
        expect(page.locator("#journal")).to_be_visible()
        expect(page.locator(".jrRow")).to_have_count(6)
        tap("Completed")
        expect(page.locator(".jrRow")).to_have_count(2)
        expect(page.locator(".jrRow").last).to_contain_text("Wallet Δ  +1,500 aUEC")
        expect(page.locator(".jrRow").first).to_contain_text("Wallet Δ  —")
        tap("Filter by date")
        tap("03 Jan 2026")
        expect(page.locator(".jrRow")).to_have_count(0)
        tap("Filter by date")
        tap("All dates")
        tap("Filter by session")
        expect(page.locator(".jrChoice")).to_have_count(3)
        expect(page.locator(".jrChoice").filter(has_text="HOTFIX")).to_have_count(1)
        tap("All sessions")
        tap("Logged blueprints")
        expect(page.locator(".jrRow.blueprint .jrHotfix")).to_have_text("HOTFIX")
        tap("Blueprint · Test Drive")
        expect(page.locator("#plans")).to_contain_text("Gold")
        tap("Journal")
        # Save Ship can arrive in telemetry before the log, or resume after travel.
        page.evaluate("""sample.contract={id:"rescue",title:"Save Ship",giver:"Example",
            current:"Go to Glaciem Ring Cluster",history:[],completed:0,total:1,ends:null}""")
        tap("Contracts")
        tap("Return to tracked mission")
        expect(page.locator(".msSummary mark")).to_have_text("Glaciem Ring Cluster")
        tap("Full briefing")
        full = page.locator(".msBrief")
        expect(full).to_contain_text("near Glaciem Ring Cluster. Based")
        page.evaluate("""sample.contract.current="Defend the client";
            window.logEvent(11,"other","accepted","Older rescue",window.oldSession);
            window.logEvent(12,"other","definition","rescue",window.oldSession);
            window.logEvent(13,"other","objective","Go to Older site",window.oldSession);
            window.logEvent(14,"r","accepted","Save Ship");
            window.logEvent(15,"r","definition","rescue")""")
        expect(full).to_contain_text("—")
        page.evaluate('window.logEvent(16,"r","objective","Go to Glaciem Ring Cluster")')
        expect(full.locator("mark")).to_have_text("Glaciem Ring Cluster", timeout=7000)
        tap("Back to mission")
        expect(page.locator(".msActive")).to_contain_text("Defend the client")
        expect(page.locator(".msPrevious")).to_have_count(0)
        page.evaluate("""window.logEvent(17,"duplicate","accepted","Another rescue");
            window.logEvent(18,"duplicate","definition","rescue");
            window.logEvent(19,"duplicate","objective","Go to Different site")""")
        expect(page.locator(".msSummary mark")).to_have_text("—", timeout=7000)
        # Wave HUD strings can contain a literal placeholder even after travel.
        # The visible step count must not be used as the missing combat counter.
        page.evaluate("""window.objectiveIndex.pairs.push(
            ['shipwaveattack_obj_hud_01,p','Waves Defeated: %ls','Vagues vaincues : %ls'])
            sample.brief_revision=31
            window.logEvent(20,"w","accepted","Interdict Vanduul Maulers")
            window.logEvent(21,"w","definition","waves")
            window.logEvent(22,"w","objective","Go to Terraformer")
            window.logEvent(23,"w","objective","Defeat Hostile Ships")
            sample.contract={id:"waves",title:"Interdict Vanduul Maulers",giver:"InterSec",
                current:"Waves Defeated: %ls",history:[],completed:1,total:3,ends:null}""")
        expect(page.locator(".msActive strong")).to_have_text("Repousser les vagues ennemies")
        expect(page.locator(".msSummary mark")).to_have_text("Terraformer",timeout=7000)
        tap("Full briefing")
        expect(full).to_have_text("Operation at Terraformer.")
        tap("Back to mission")
        tap("Objectives")
        expect(page.locator(".msNow")).to_have_text("Repousser les vagues ennemies")
        page.evaluate("sample.contract.current='Waves Defeated: 2/5'")
        expect(page.locator(".msNow")).to_have_text("Vagues vaincues : 2/5")
        page.evaluate("window.objectiveIndex=null;sample.brief_revision=32;sample.contract.current='Waves Defeated: %ls'")
        expect(page.locator(".msNow")).to_have_text("Repel enemy waves")
        page.evaluate("sample.contract.current='Time Remaining: %ls'")
        expect(page.locator(".msNow")).to_have_text("Time Remaining: —")
        tap("Back to mission")
        # Enabling only arms the next acceptance. Do not select an older contract.
        tap("Mining")
        page.evaluate("sample.accepted_seq=window.logEvent(25,'old','accepted','Earlier')")
        page.wait_for_timeout(450)
        expect(page.locator("#mine")).to_be_visible()
        tap("Expand panel")
        page.evaluate("""window.logEvent(26,"new","definition","waves")
            sample.accepted_seq=window.logEvent(27,"new","accepted","Draw Out Maulers <EM4>[300 Rep] [BP]</EM4>")""")
        header=page.locator("#missions h2")
        expect(header.locator(".contractName")).to_have_text("Draw Out Maulers",timeout=6000)
        expect(header.locator(".rewardTag")).to_have_text(["300 Rep","BP"])
        expect(page.locator("#growPanel")).to_have_attribute("aria-expanded","true")
        expect(page.locator(".msBadge")).to_have_text("Viewing")
        tap("Accepted")
        accepted=page.get_by_role("button",name="View Draw Out Maulers [300 Rep] [BP]",exact=True)
        expect(accepted.locator(".repTag")).to_have_text("300 Rep")
        tap("Accepted history")
        event=page.get_by_role("button",name="Accepted · Draw Out Maulers [300 Rep] [BP]",exact=True)
        expect(event.locator(".rewardTag")).to_have_text(["300 Rep","BP"])
        assert "<EM" not in event.text_content()
        assert page.evaluate("Journal.getRun('new').accept.title").endswith("<EM4>[300 Rep] [BP]</EM4>")
        tap("Mining")
        tap("Collapse panel")
        # A repeat, a closed mission and a record from an archive cannot steal the tab.
        for change in [
            "sample.accepted_seq=window.logEvent(28,'new','accepted','Duplicate')",
            "sample.accepted_seq=window.logEvent(29,'closed','accepted','Closed');window.logEvent(30,'closed','completed')",
            "sample.accepted_seq=window.logEvent(31,'archive','accepted','Older session',window.oldSession)",
        ]:
            page.evaluate(change)
            page.wait_for_timeout(500)
            expect(page.locator("#mine")).to_be_visible()
        page.evaluate("""window.logEvent(32,'next','definition','rescue')
            sample.accepted_seq=window.logEvent(33,'next','accepted','Next <em3>[20/200 Rep] [BP]*</em3>')""")
        expect(header.locator(".contractName")).to_have_text("Next")
        expect(header.locator(".rewardTag")).to_have_text(["20/200 Rep","BP*"])
        tap("Journal")
        page.evaluate("sample.accepted_seq=null;window.logEvent(34,'silent','accepted','Manual')")
        expect(page.locator("#journal")).to_contain_text("Manual",timeout=6000)
        expect(page.locator("#journal")).to_be_visible()
        page.evaluate("""window.logEvent(35,"","fine","20000 UEC")
            window.logEvent(36,"","grievous_harm","TestPilot")
            window.logEvent(36,"","homicide","TestPilot")
            window.logEvent(37,"","party_online","Crewmate")
            window.logEvent(38,"","party_offline","Crewmate")
            window.logEvent(39,"","party_left")
            window.logEvent(40,"","channel_member_joined","Pilot · Crew")
            window.logEvent(41,"","channel_member_left","Pilot · Crew")""")
        tap("Event type")
        tap("Incidents")
        expect(page.locator(".jrRow")).to_have_count(3,timeout=6000)
        expect(page.locator(".jrRow.fine")).to_contain_text("20,000 UEC")
        for kind in ("homicide", "grievous_harm"):
            expect(page.locator(".jrRow."+kind)).to_contain_text("Attacker · TestPilot")
        tap("Event type")
        tap("Party & session")
        expect(page.locator(".jrRow")).to_have_count(5)
        expect(page.locator(".jrRow.party_left")).to_contain_text("You left the party")
        page.evaluate("Journal.navigate('Channels')")
        expect(page.locator(".jrRow")).to_have_count(2)
        expect(page.locator(".jrRow.channel_member_joined")).to_contain_text("Pilot · Crew")
        expect(page.locator(".jrRow.channel_member_left")).to_contain_text("Pilot · Crew")
        page.evaluate("Journal.navigate('Connections')")
        expect(page.locator(".jrRow")).to_have_count(2)
        expect(page.locator(".jrRow.party_offline")).to_contain_text("Crewmate")
        page.evaluate("Journal.navigate('All events')")
        page.evaluate("sample.contract=null")
        # A renamed folder can invalidate an old receipt after the initial page.
        page.evaluate("Journal.navigate('Blueprints')")
        expect(page.locator(".jrRow.blueprint")).to_have_count(1)
        page.evaluate("window.foreignSessions=[window.oldSession]")
        expect(page.locator(".jrRow.blueprint")).to_have_count(0,timeout=6000)
        page.evaluate("window.foreignSessions=[];sample.hotfix=true;sample.game_build='3'")
        expect(page.locator(".jrCap")).to_contain_text("HOTFIX")
        expect(page.locator("#status")).to_contain_text("HOTFIX")
        expect(page.locator(".jrRow.blueprint .jrHotfix")).to_have_count(1)
        page.evaluate("sample.hotfix=false;Journal.navigate('All events')")
        page.evaluate("sample.channel='PTU';sample.game_build='2'")
        expect(page.locator(".jrRow")).to_have_count(0)
        expect(page.locator(".jrCap")).to_contain_text("PTU")
        tap("Contracts")
        expect(page.locator(".msEmpty")).to_contain_text("No tracked contract")
        tap("Accepted")
        expect(page.locator(".msRun")).to_have_count(0)
        assert not page.evaluate("commands")
        assert not errors, errors
        browser.close()
    print("Mission selection, status, highlights, deduplication, filters and wallet checks passed.")


if __name__ == "__main__":
    main()
