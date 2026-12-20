"""Application preferences and English game strings inside the French UI."""
from pathlib import Path
import os

from playwright.sync_api import expect, sync_playwright
from assist_feedback import STUB
from mining_panel import MINING
from blueprint_panel import PLANS
from mission_panel import CONTRACTS
from journal_panel import HISTORY

PREFS = r"""
const savedInvoke=__TAURI__.core.invoke;
window.options={startup:true,follow_game:false,auto_open_contracts:false,demo_mode:false};
window.sample.language="en";
window.software=true;
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="keyboard_layout"){
    if(window.failKeyboard)throw Error("fixture");
    return sample.qwerty=args.qwerty;
  }
  if(method==="rendering"){
    if(window.failRender)throw Error("fixture");
    if(args.software!==null)window.software=args.software;
    return {software:window.software,active:true};
  }
  if(method==="language")return sample.language=args.code;
  if(Object.hasOwn(options,method)){
    if(args.enabled!==null)options[method]=args.enabled;
    return options[method];
  }
  return savedInvoke(method,args);
}
"""
LOCALIZED = r"""
sample.language="fr";
sample.contract.title="Health";
sample.contract.giver="Power";
sample.contract.current="Shields";
sample.frame.actor.state.location={hierarchy:[{display_name:"Mining"}]};
sample.controls.push(assist("Lights","example_light","ON"));
sample.frame.vehicle.state.class_name="Ship";
const read=__TAURI__.core.invoke;
__TAURI__.core.invoke=async(method,args)=>{
  if(method==="model")return {name:"Ship",build:"1"};
  if(method==="mission_info")return {title:"Health",giver:"Power",rewards:[],ranks:[],brief:"Shields and Health. Deliver the cargo."};
  return read(method,args)
}
"""


def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion" / "dev" / "desktop" / "dist"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True, args=["--disable-gpu"])
        errors = []

        def page_for(script,settings=False):
            width,height = (570,646) if settings else (2560,720)
            page = browser.new_page(viewport={"width":width,"height":height})
            page.on("pageerror", lambda exc: errors.append(str(exc)))
            page.add_init_script(STUB + script)
            page.goto((dist / "index.html").as_uri())
            return page

        page = page_for(PREFS+"__TAURI__.window.getCurrentWindow=()=>({label:'settings'});",True)
        expect(page.get_by_role("switch")).to_have_count(4)
        expect(page.locator("#layoutAzerty")).to_have_attribute("aria-pressed","true")
        page.locator("#layoutQwerty").click()
        expect(page.locator("#layoutQwerty")).to_have_attribute("aria-pressed","true")
        assert page.evaluate("sample.qwerty === true")
        page.evaluate("window.failKeyboard=true")
        page.locator("#layoutAzerty").click()
        expect(page.locator("#prefError")).to_have_text("Cannot save keyboard layout")
        expect(page.locator("#layoutQwerty")).to_have_attribute("aria-pressed","true")
        page.evaluate("window.failKeyboard=false")
        expect(page.locator("#renderMode button")).to_have_text(["Software","Hardware"])
        expect(page.locator("#renderSoftware")).to_have_attribute("aria-pressed","true")
        expect(page.locator("#renderRestart")).to_be_hidden()
        page.locator("#renderHardware").click()
        expect(page.locator("#renderHardware")).to_have_attribute("aria-pressed","true")
        expect(page.locator("#renderRestart")).to_be_visible()
        assert page.evaluate("!software && document.querySelector('#done').getBoundingClientRect().bottom <= innerHeight")
        page.evaluate("window.failRender=true")
        page.locator("#renderSoftware").click()
        expect(page.locator("#renderError")).to_be_visible()
        expect(page.locator("#renderHardware")).to_have_attribute("aria-pressed","true")
        page.evaluate("window.failRender=false")
        expect(page.locator("#startup")).to_have_attribute("aria-checked","true")
        page.locator("#startup").click()
        page.locator("#demo_mode").click()
        assert page.evaluate("options")==dict(startup=False,follow_game=False,auto_open_contracts=False,demo_mode=True)
        auto=page.locator("#auto_open_contracts")
        expect(auto).to_have_accessible_name("Open new contracts")
        expect(auto).to_have_attribute("aria-checked","false")
        auto.click()
        expect(auto).to_have_attribute("aria-checked","true")
        page.locator("#follow_game").click()
        assert page.evaluate("options")==dict(startup=False,follow_game=True,auto_open_contracts=True,demo_mode=True)
        page.locator("#language").select_option("fr")
        expect(page.locator("h2")).to_have_text("Paramètres avancés")
        expect(page.locator("#follow_game")).to_contain_text("Réduire")
        expect(page.locator("#startup")).to_contain_text("NON")
        expect(page.locator("#demo_mode")).to_contain_text("Mode démo")
        expect(auto).to_contain_text("Ouvrir les nouveaux contrats")
        expect(auto).to_contain_text("OUI")
        expect(page.locator("#keyboardTitle")).to_have_text("Clavier tactile")
        expect(page.locator("#layoutQwerty")).to_have_attribute("aria-pressed","true")
        page.locator("#layoutAzerty").click()
        expect(page.locator("#layoutAzerty")).to_have_attribute("aria-pressed","true")
        assert page.evaluate("sample.qwerty === false")
        expect(page.locator("#renderMode button")).to_have_text(["Logiciel","Matériel"])
        expect(page.locator("#renderHint")).to_contain_text("MFD")
        expect(page.locator("#renderRestart")).to_contain_text("relance")
        expect(page.locator("#renderHardware")).to_have_attribute("aria-pressed","true")
        assert page.locator("#done").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        page.locator("#renderSoftware").click()
        expect(page.locator("#renderRestart")).to_be_hidden()
        expect(page.locator("#renderError")).to_be_hidden()
        assert page.evaluate("software")
        assert page.locator("#done").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        for code, heading, keyboard in [
            ("de", "Erweiterte Einstellungen", "Touch-Tastatur"),
            ("es", "Ajustes avanzados", "Teclado táctil"),
            ("zh-CN", "高级设置", "触屏键盘"),
            ("en", "Advanced settings", "Touch keyboard"),
        ]:
            page.locator("#language").select_option(code)
            expect(page.locator("h2")).to_have_text(heading)
            expect(page.locator("#keyboardTitle")).to_have_text(keyboard)
            expect(page.locator("html")).to_have_attribute("lang", code)
            expect(page.locator("#layoutAzerty")).to_have_attribute("aria-pressed","true")
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            assert page.locator("#done").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        page.close()

        onboard = PREFS + r"""
        __TAURI__.window.getCurrentWindow=()=>({label:"settings"});
        const original=__TAURI__.core.invoke;
        window.calls=[];
        const info=window.info={version:"test",first:true,running:0,game:false,translations:true,
          rows:{LIVE:{state:"missing",build:"123"},PTU:{state:"absent"}}};
        __TAURI__.core.invoke=async(method,args)=>{
          if(method==="inspection") return info;
          if(method==="catalog_option"){info.translations=args.choice==="translations";return}
          if(method==="rebuild"){calls.push(args.channel);info.rows.LIVE.state="current";return}
          return original(method,args);
        }
        """
        page=page_for(onboard+'info.rows.additional=[{channel:"HOTFIX",build:"789"}];',True)
        expect(page.locator("h2")).to_have_text("Welcome")
        expect(page.locator("#otherInstalls")).to_contain_text("HOTFIX / 789")
        expect(page.locator("#pickHOTFIX")).to_have_count(0)
        expect(page.locator("#pickPTU")).to_be_disabled()
        page.locator("#translations").click()
        expect(page.locator("#translations")).to_have_attribute("aria-checked","false")
        page.locator("#createAll").click()
        expect(page.locator("#key")).to_be_visible()
        assert page.evaluate("calls")==["LIVE"]
        page.locator("#done").click()
        expect(page.locator("#finish")).to_be_visible()
        page.close()
        page=page_for(onboard+'info.first=false;info.game=true;info.rows.LIVE.state="stale";',True)
        page.locator("#openUpdates").click()
        expect(page.locator("#buildLIVE")).to_be_disabled()
        expect(page.locator("#catalogues")).to_contain_text("Update available")
        page.locator("#language").select_option("fr")
        expect(page.locator("#catalogues")).to_contain_text("Mise à jour disponible")
        assert page.locator("#backSettings").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        page.locator("#backSettings").click()
        expect(page.locator("#key")).to_be_visible()
        page.close()

        updates = onboard + r"""
        info.first=false;info.version="1.0.1";info.game=true;info.rows.LIVE.state="current";
        const release=info.release={automatic:true,checked:true,checking:false,version:"1.0.10",progress:null,error:null};
        const previousInvoke=__TAURI__.core.invoke;
        __TAURI__.core.invoke=async(method,args)=>{
          if(method==="inspection")return structuredClone(info);
          if(method==="release_status"||method==="check_release")return structuredClone(release);
          if(method==="release_preference"){release.automatic=args.enabled;return structuredClone(release)}
          if(method==="install_release"){
            calls.push(args);
            release.progress=37;
            await new Promise(resolve=>window.finishDownload=resolve);
            release.progress=null;
            throw "Installer verification failed. Nothing was installed.";
          }
          return previousInvoke(method,args);
        }
        """
        page=page_for(updates,True)
        expect(page.locator("#openUpdates.pending")).to_be_visible()
        page.evaluate("window.dispatchEvent(new Event('open-updates'))")
        expect(page.locator("#appUpdate")).to_contain_text("1.0.1 → 1.0.10")
        expect(page.locator("#installRelease")).to_be_disabled()
        expect(page.locator("#installUpdate")).to_be_disabled()
        expect(page.locator("#checkRelease")).to_be_enabled()
        expect(page.locator("#releaseInfo")).to_contain_text("Close Star Citizen")
        page.locator("#autoRelease").click()
        expect(page.locator("#autoRelease")).to_have_attribute("aria-checked","false")
        page.locator("#laterRelease").click()
        assert page.evaluate("calls.length===0&&!info.release.automatic")
        page.evaluate("info.game=false")
        page.locator("#openUpdates").click()
        expect(page.locator("#installRelease")).to_be_enabled()
        for code in ("fr","de","es","zh-CN","en"):
            page.locator("#language").select_option(code)
            assert page.evaluate("document.getElementById('root').scrollWidth<=innerWidth")
            assert page.locator("#installRelease").evaluate("e=>e.getBoundingClientRect().bottom<=innerHeight")
        page.locator("#installRelease").click()
        expect(page.locator("#releaseInfo")).to_contain_text("37 %")
        assert page.evaluate("calls")==[{"version":"1.0.10"}]
        expect(page.locator("#buildLIVE")).to_be_disabled()
        expect(page.locator("#installRelease")).to_be_disabled()
        page.evaluate("finishDownload()")
        expect(page.locator("#releaseInfo")).to_contain_text("Nothing was installed")
        page.evaluate("info.release.version=null;info.release.error='Unable to check GitHub for updates.'")
        page.locator("#checkRelease").click()
        expect(page.locator("#releaseInfo")).to_contain_text("Unable to check")
        expect(page.locator("#installRelease")).to_have_count(0)
        page.evaluate("info.release.error=null")
        page.locator("#checkRelease").click()
        expect(page.locator("#releaseInfo")).to_have_text("Up to date")
        expect(page.locator("#openUpdates.pending")).to_have_count(0)
        page.close()

        companion = onboard + r"""
        info.first=false;info.game=true;info.rows.LIVE={build:"123",catalog:"123",state:"current"};
        const settingsStub=__TAURI__.core.invoke;
        let local={source:"",enabled:false,auto:false,count:0};
        __TAURI__.core.invoke=async(method,args)=>{
          if(method!=="translation")return settingsStub(method,args)
          calls.push(args);
          if(args.scope==="game")return {source:"https://example.org/game.ini",exists:true,language:"english",auto:true,backup:true}
          if(args.scope!=="briefs")throw "scope";
          if(args.action==="apply"){
            if(args.source.endsWith("bad.ini"))return {error:"no_briefs"};
            local={source:args.source,enabled:true,count:5,checked:1700000000,auto:args.auto,result:"updated"}
          }
          if(args.action==="enable"||args.action==="disable")local.enabled=args.action==="enable";
          if(args.action==="import"){
            if(!window.pick)return {cancelled:true};
            local={filename:"textes-fr.ini",source:"",enabled:true,count:1,auto:false}
          }
          return structuredClone(local)
        }
        """
        page=page_for(companion,True)
        page.locator("#language").select_option("fr")
        page.locator("#openUpdates").click()
        page.locator("#sourceLIVE").click()
        expect(page.locator("#applySource")).to_be_disabled()
        expect(page.locator("#sourceValue")).to_have_value("https://example.org/game.ini")
        page.locator("#briefsTab").click()
        expect(page.locator("#language")).to_be_hidden()
        expect(page.locator("#sourceValue")).to_have_value("")
        expect(page.locator("#settingsTitle")).to_have_text("Briefs et objectifs")
        expect(page.locator("#restoreSource")).to_have_count(0)
        expect(page.locator("#starStrings")).to_have_count(0)
        expect(page.locator("#importBriefs")).to_be_enabled()
        if out := os.getenv("PREVIEW_DIR"):
            page.screenshot(path=str(Path(out)/"SC-Xeneon-brief-settings.png"))
        expect(page.locator("#suggestFrench")).to_have_count(0)
        expect(page.locator("#applySource")).to_be_disabled()
        assert page.evaluate("calls.every(c=>c.action==='read')")
        page.locator("#sourceValue").fill("https://example.org/bad.ini")
        page.locator("#applySource").click()
        expect(page.locator("#sourceMessage")).to_contain_text("Aucun brief")
        page.locator("#sourceValue").fill("https://example.org/brief.ini")
        page.locator("#applySource").click()
        expect(page.locator("#briefSummary")).to_contain_text("5 textes")
        assert page.evaluate("calls.at(-1).scope==='briefs' && calls.at(-1).source.endsWith('brief.ini')")
        assert page.locator("#sourceBack").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        if out := os.getenv("PREVIEW_DIR"):
            page.screenshot(path=str(Path(out)/"SC-Xeneon-brief-active.png"))
        page.locator("#toggleBriefs").click()
        expect(page.locator("#briefSummary strong")).to_contain_text("Textes du jeu")
        page.locator("#toggleBriefs").click()
        expect(page.locator("#briefSummary strong")).to_contain_text("Traduction personnalisée")
        page.locator("#importBriefs").click()
        expect(page.locator("#sourceValue")).to_have_value("https://example.org/brief.ini")
        page.evaluate("window.pick=true")
        page.locator("#importBriefs").click()
        expect(page.locator("#briefSummary")).to_contain_text("textes-fr.ini")
        page.locator("#gameTab").click()
        expect(page.locator("#sourceValue")).to_have_value("https://example.org/game.ini")
        assert page.evaluate("calls.filter(c=>c.scope==='game').every(c=>c.action==='read')")
        page.locator("#sourceBack").click()
        expect(page.locator("#language")).to_be_visible()
        page.close()

        waiting = onboard + r"""
        info.first=false;info.rows.LIVE.state="stale";info.rows.PTU={state:"current",build:"789"};
        const baseJob=__TAURI__.core.invoke;
        window.finishJob=null;
        window.failBuild=false;
        __TAURI__.core.invoke=async(method,args)=>{
          if(method==="catalog_progress")return {channel:"LIVE",phase:2,elapsed:62,rendered:[75,300]};
          if(method==="rebuild"){
            await new Promise(resolve=>{window.finishJob=resolve});
            if(window.failBuild)throw "Catalog operation failed"
          }
          if(method==="translation"){
            calls.push(args);
            return {source:args.source,auto:args.auto,exists:args.channel==="LIVE",
              language:"english",backup:!!args.source,result:args.source?"updated":""}
          }
          return baseJob(method,args);
        }
        """
        page=page_for(waiting,True)
        page.locator("#openUpdates").click()
        expect(page.locator("#catalogues")).not_to_contain_text("2–3 min")
        assert page.locator("#backSettings").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        page.locator("#buildLIVE").click()
        expect(page.locator("#settingsTitle")).to_have_text("LIVE catalogue")
        expect(page.locator(".buildCard")).to_have_count(0)
        expect(page.locator("#buildProgress")).to_contain_text("2–3 minutes")
        expect(page.locator("#buildProgress li.active")).to_contain_text("75 / 300")
        expect(page.locator("#elapsed")).to_contain_text("01:")
        expect(page.locator("#buildProgress")).to_contain_text("Keep Star Citizen closed")
        page.locator("#language").select_option("fr")
        expect(page.locator("#buildProgress")).to_contain_text("Laisse Star Citizen fermé")
        assert page.locator("#buildProgress").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        page.evaluate("window.finishJob()")
        expect(page.locator("#updateState")).to_contain_text("Tu peux lancer")
        page.evaluate("window.failBuild=true;window.finishJob=null")
        page.locator("#buildLIVE").click()
        page.wait_for_function("window.finishJob!==null")
        page.evaluate("window.finishJob()")
        expect(page.locator("#updateState")).to_contain_text("Échec")
        page.locator("#sourceLIVE").click()
        expect(page.locator("#gameSource h3")).to_contain_text("123")
        expect(page.locator("#settingsTitle")).to_have_text("Localisation du jeu")
        expect(page.locator("#language")).to_be_hidden()
        expect(page.locator("#sourceValue")).to_have_value("")
        expect(page.locator("#applySource")).to_be_disabled()
        expect(page.locator("#gameSource label")).to_have_text("URL du fichier INI")
        expect(page.locator("#githubSource,#localSource")).to_have_count(0)
        n = page.evaluate("calls.length")
        page.locator("#starStrings").click()
        expect(page.locator("#sourceValue")).to_have_value(
            "https://raw.githubusercontent.com/MrKraken/StarStrings/master/"
            "src/For_Players/Data/Localization/english/global.ini")
        expect(page.locator("#applySource")).to_be_enabled()
        assert page.evaluate("calls.length") == n
        page.locator("#sourceValue").fill("https://example.org/files/global.ini")
        expect(page.locator("#applySource")).to_contain_text("remplacer")
        page.locator("#applySource").click()
        expect(page.locator("#sourceMessage")).to_contain_text("Traduction installée")
        assert page.evaluate("calls.at(-1).auto && calls.at(-1).channel==='LIVE' && calls.at(-1).source.endsWith('global.ini')")
        assert page.locator("#sourceBack").evaluate("e => e.getBoundingClientRect().bottom <= innerHeight")
        page.locator("#sourceBack").click()
        expect(page.locator("#language")).to_be_visible()
        page.locator("#language").select_option("en")
        page.locator("#sourcePTU").click()
        expect(page.locator("#starStrings")).to_have_count(0)
        expect(page.locator("#settingsTitle")).to_have_text("Game translation")
        expect(page.locator("#language")).to_be_hidden()
        expect(page.locator("#sourceValue")).to_have_value("")
        page.locator("#sourceValue").fill("https://other.example/lang/ptu.ini?rev=9")
        page.locator("#autoSource").click()
        page.locator("#applySource").click()
        expect(page.locator("#sourceMessage")).to_contain_text("Game text updated")
        assert page.evaluate("!calls.at(-1).auto && calls.at(-1).source==='https://other.example/lang/ptu.ini?rev=9' && calls.at(-1).build==='789' && calls.at(-1).channel==='PTU'")
        page.close()

        # Simulate the built-in inspector changing state without a real build.
        notices = onboard.replace('__TAURI__.window.getCurrentWindow=()=>({label:"settings"});','') + """
        info.first=false;info.rows.LIVE.state="stale";info.rows.PTU.state="current";
        window.catalogueRows=info.rows;
        """
        page=page_for(notices)
        for selector in ("#settings.pending","#configure.pending"):
            expect(page.locator(selector)).to_have_count(1)
        page.evaluate('catalogueRows.LIVE.state="current"')
        page.locator("#settings").click()
        expect(page.locator("button.pending")).to_have_count(0)
        page.close()

        page=page_for(onboard+'info.first=false;info.rows.LIVE.state="stale";info.rows.PTU.state="current";',True)
        expect(page.locator("#openUpdates.pending")).to_be_visible()
        page.locator("#openUpdates").click()
        expect(page.locator("#buildLIVE.pending")).to_be_visible()
        expect(page.locator("#buildPTU.pending")).to_have_count(0)
        page.locator("#buildLIVE").click()
        expect(page.locator("button.pending")).to_have_count(0)
        assert page.evaluate("calls")==["LIVE"]
        page.close()

        page = page_for(MINING+PLANS+CONTRACTS+HISTORY+LOCALIZED)
        expect(page.locator("#tabStrip button")).to_have_text(["Journal","Contrats","Plans","Minage","UEX","Vaisseaux"])
        for code, labels in [
            ("de", ["Logbuch","Aufträge","Baupläne","Bergbau","UEX","Schiffe"]),
            ("es", ["Diario","Contratos","Planos","Minería","UEX","Naves"]),
            ("zh-CN", ["日志","合约","蓝图","采矿","UEX","飞船"]),
            ("fr", ["Journal","Contrats","Plans","Minage","UEX","Vaisseaux"]),
        ]:
            page.evaluate("code => { sample.language=code }", code)
            expect(page.locator("#tabStrip button")).to_have_text(labels)
            # Dynamic game names can coincide with translated labels.
            expect(page.locator("#name")).to_have_text("Ship")
            expect(page.locator("#location")).to_have_text("Mining")
        expect(page.locator("#l0")).to_have_text("Coque")
        expect(page.locator("#ctl-lights")).to_contain_text("Phares")
        expect(page.locator(".jrQuick button")).to_have_text(["Acceptées","Terminées","Plans"])
        page.locator("#tabMissions").click()
        expect(page.locator(".msTop span")).to_have_text("Power")
        expect(page.locator("#missions h2")).to_have_text("Health")
        expect(page.locator(".msActive strong")).to_have_text("Shields")
        expect(page.locator(".msSummary")).to_have_text("Shields and Health. Deliver the cargo.")
        page.get_by_role("button", name="Brief complet").click()
        expect(page.locator(".msBrief")).to_have_text("Shields and Health. Deliver the cargo.")
        page.evaluate("sample.language='en'")
        expect(page.locator(".msProgress strong")).to_have_text("Mission brief")
        expect(page.locator("#l0")).to_have_text("Hull")
        page.evaluate("sample.language='fr'")
        expect(page.locator("#l0")).to_have_text("Coque")
        page.locator("#tabMine").click()
        expect(page.locator(".mineNearby")).to_have_text("À proximité")
        page.locator("#tabPlans").click()
        expect(page.locator("#plans")).to_contain_text("Test Drive")
        page.locator("#settings").click()
        expect(page.locator("#configure")).to_contain_text("Paramètres avancés")
        expect(page.locator("#startup")).to_have_count(0)
        assert not page.evaluate("commands")
        page.close()

        page = page_for("sample.frame=null; sample.channel=null;sample.status='Game closed';sample.demo_mode=false;")
        expect(page.locator("#n0")).to_have_text("—")
        expect(page.locator("#pv6")).to_have_text("—")
        expect(page.locator(".control")).to_have_count(0)
        expect(page.locator("#name")).to_have_text("Awaiting telemetry")
        page.evaluate("sample.demo_mode=true")
        expect(page.locator("#n0")).to_have_text("100")
        page.evaluate("sample.channel='LIVE';sample.status='Signal lost'")
        expect(page.locator("#n0")).to_have_text("—")
        expect(page.locator("#preview")).to_be_hidden()
        page.evaluate("sample.channel=null;sample.status='Game closed';sample.demo_mode=false")
        page.locator("#tabMissions").click()
        expect(page.locator(".msEmpty")).to_be_visible()
        assert not errors,errors
        browser.close()
    print("Independent switches, opt-in demo and live localization passed.")


if __name__ == "__main__":
    main()
