"""Offline test of the actual PCM processor, touch, settings and Realtime tool dispatch."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
from threading import Thread
from playwright.sync_api import expect, sync_playwright
from assist_feedback import STUB
from settings_panel import PREFS
from uex_panel import DATA
from blueprint_panel import PLANS
from journal_panel import HISTORY

MOCK = r"""
const baseInvoke=__TAURI__.core.invoke
window.cfg={enabled:false,actions:false,key:120,sink:"",volume:50}
window.voices=['marin','cedar','alloy','ash','ballad','coral','echo','sage','shimmer','verse']
window.voiceNameChoice="marin";window.keyPresent=true
window.sent=[];window.requests=[];window.actions=[];window.opened=0
window.sdk=["visor_wipe","pc_pit_inventory","v_eject","v_atc_request","emote_wave","v_power_set_off"]
window.gameChoices=()=>sent.find(o=>o.type==="session.update")?.session.tools.find(t=>t.name==="game")?.parameters.properties.action.enum??[]
const media=navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices)
navigator.mediaDevices.getUserMedia=(opts)=>{opened++;return media(opts)}
window.WebSocket=class {
  static OPEN=1
  constructor(url,protocols){
    this.readyState=1;window.socket=this
    setTimeout(()=>this.reply({type:"session.created"}),10)
  }
  reply(payload){this.onmessage({data:JSON.stringify(payload)})}
  send(raw){sent.push(JSON.parse(raw))}
  close(){this.readyState=3}
}
window.finishVoice=(...tools)=>socket.reply({type:"response.done",response:{status:"completed",output:tools.map(([name,args],i)=>({
 type:"function_call",name,arguments:JSON.stringify(args),call_id:"c"+i}))}})
window.ask=(name,args)=>finishVoice([name,args])
__TAURI__.core.invoke=async(method,args)=>{
 if(method==="voice_config"){
   if(args.change)window.cfg=args.change
   if(args.voice)window.voiceNameChoice=args.voice
   return {config:structuredClone(cfg),saved:keyPresent,voice:voiceNameChoice,voices}
 }
 if(method==="voice_ticket"){requests.push(method);return {model:"fixture",value:"test"}}
 if(method==="voice_actions")return args.session===sample.session?[...sdk]:[]
 if(method==="voice_action"){actions.push(args.action);return}
 return baseInvoke(method,args)
}
sample.controls.push(assist("Wipe visor","visor_wipe",""))
"""
class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

def main():
    dist = Path(os.environ["LOCALAPPDATA"]) / "SC Flight Companion/dev/desktop/dist"
    with ThreadingHTTPServer(("127.0.0.1",0),partial(Quiet,directory=str(dist))) as server, sync_playwright() as pw:
        Thread(target=server.serve_forever,daemon=True).start()
        browser = pw.chromium.launch(channel="msedge",headless=True,args=[
            "--disable-gpu","--use-fake-device-for-media-stream","--use-fake-ui-for-media-stream","--mute-audio"])
        url="http://127.0.0.1:%s/" % server.server_port
        errors=[]
        p=browser.new_page(viewport={"width":2560,"height":720})
        p.on("pageerror",lambda e: errors.append(str(e)))
        p.add_init_script(STUB+DATA+PLANS+HISTORY+MOCK+"""
        const previousInvoke=__TAURI__.core.invoke
        __TAURI__.core.invoke=async(method,args)=>{
          if(method==='ship_stats'){
            const rows=[
              ["Drake Corsair","DRAK_Corsair"],
              ["Kruger L-21 Wolf Wikelo War Special","KRIG_L21_Wolf_Collector_Military"],
              ["Kruger L-21 Wolf","KRIG_L21_Wolf"],
              ["Kruger L-22 Alpha Wolf","KRIG_L22_AlphaWolf"],
              ["RSI Mantis","RSI_Mantis_GS"],
              ["RSI Constellation Mk IV Taurus","RSI_Constellation_Taurus_GS"],
              ["RSI Constellation Mk V Centaurus","RSI_Constellation_Mk5_Centaurus"],
              ["Anvil F7C Hornet Mk I","ANVL_Hornet_F7C"],
              ["Anvil F7C Hornet Mk II","ANVL_Hornet_F7C_Mk2"],
              ["Drake Cutlass Black","DRAK_Cutlass_Black"],
              ["Drake Cutlass Blue","DRAK_Cutlass_Blue"]
            ]
            return {ships:rows.map(([name,key])=>({name,key,parts:[["body",15000,true],["other",76000,false]],
              stock:{},energy:180,physical:156})),guns:{}}
          }
          const value=await previousInvoke(method,args)
          if(method==='blueprints')value.plans.push({...plan,id:'locked',name:'Not learned',added:window.noBaseline?null:false})
          if(method==='mining'){
            const deposit=value.deposits[0]
            value.deposits=[{...deposit,provider:"t",tier:"primary"},
              {...deposit,name:"Gold (Ore)",provider:"g1",base:3200,rocks:1,rs:3200,tier:"substantial"},
              {...deposit,name:"Gold (Ore)",provider:"g2",base:3570,rocks:1,rs:3570,tier:"low"}]
            value.sites=[{name:"Levski",record:"a",provider:"g1",system:"Nyx",relation:"nearby"},
              {name:"Moon",record:"b",provider:"g2",system:"Stanton",relation:"nearby"},
              {name:"Torite mine",record:"c",provider:"t",system:"Stanton",relation:"nearby"}]
          }
          return value
        }
        tables.terminals[0].name='Levski'
        tables.vehicles[0].name='C2 Hercules Starlifter'
        tables.vehicles[0].scu=696
        tables.routes[0].origin_terminal_name='Levski'
        tables.routes.push({...tables.routes[0],code:'xyz',id_terminal_destination:3,
           destination_terminal_name:'Other',scu_destination:900,scu_origin:900})
        """)
        p.goto(url)
        b=p.locator("#voiceTalk")
        expect(b).to_be_hidden()
        p.evaluate("window.voiceKey('down')")
        assert p.evaluate("!opened&&!requests.length")
        p.evaluate("cfg.enabled=true;keyPresent=false;window.refreshVoice()")
        expect(b).to_be_hidden()
        p.evaluate("window.voiceKey('down')")
        assert p.evaluate("!opened&&!requests.length")
        assert p.locator(".instruments").evaluate("e=>getComputedStyle(e).display==='flex'")
        p.locator("#growPanel").click()
        expect(p.locator("header #voiceTalk")).to_be_hidden()
        p.evaluate("keyPresent=true;window.refreshVoice()")
        expect(b).to_be_visible()
        p.evaluate("keyPresent=false;window.refreshVoice()")
        expect(b).to_be_hidden()
        p.locator("#growPanel").click()
        p.evaluate("keyPresent=true;window.refreshVoice()")
        expect(b).to_be_visible()

        def core_appearance(color, sound):
            expect(b).to_have_css("color",color)
            expect(b).to_have_accessible_name(b.get_attribute("title"))
            assert b.evaluate("""(button, active) => {
                const shown = selector => [...button.querySelectorAll(selector)]
                    .filter(n => n.getClientRects().length && getComputedStyle(n).display !== "none").length
                return shown(".sound") === (active ? 3 : 0) &&
                    shown(".quiet") === (active ? 0 : 2)
            }""",sound)

        def begin(key=True):
            p.evaluate("sent.length=0")
            if key:
                p.evaluate("window.voiceKey('down')")
            else:
                b.click()
            expect(b).to_have_attribute("data-state","recording")
            if not key:
                core_appearance("rgb(255, 57, 75)",True)
            p.wait_for_timeout(600)
            assert not p.evaluate("sent.some(x=>x.type==='input_audio_buffer.commit')")
            if key:
                p.evaluate("window.voiceKey('up')")
            else:
                b.click()
            expect(b).to_have_attribute("data-state","waiting")
            if not key:
                core_appearance("rgb(255, 191, 109)",False)
            assert p.evaluate("sent.filter(x=>x.type==='input_audio_buffer.commit').length===1")
            assert p.evaluate("sent.some(x=>x.type==='input_audio_buffer.append'&&atob(x.audio).length===1536)")

        def done():
            p.evaluate("finishVoice()")
            expect(b).to_have_attribute("data-state","idle")

        def display(args):
            begin()
            p.evaluate("args=>ask('display',args)",{"reply":"silent",**args})
            p.wait_for_function("sent.some(x=>x.item?.type==='function_call_output')")
            result=p.evaluate("JSON.parse(sent.find(x=>x.item).item.output)")
            if args.get("reply")=="answer":
                assert p.evaluate("sent.filter(x=>x.type==='response.create').length===2")
                done()
            else:
                expect(b).to_have_attribute("data-state","idle")
                assert p.evaluate("sent.filter(x=>x.type==='response.create').length===1")
            return result

        for foot in (True,False):
            p.evaluate("foot=>sample.frame.actor.state.locomotion=foot?1:3",foot)
            p.wait_for_function("foot=>document.querySelector('#root').classList.contains('foot')===foot",arg=foot)
            strip=p.locator(".instruments").bounding_box()
            mic=b.bounding_box()
            assert mic["width"]>=160 and mic["height"]>=80
            core_appearance("rgb(255, 70, 92)",False)
            assert b.evaluate("""el => {
                const r=el.getBoundingClientRect()
                return [5, r.width/2, r.width-5].every(dx =>
                    document.elementFromPoint(r.left+dx,r.top+r.height/2)===el)
            }""")
            assert abs((mic["x"]+mic["width"]/2)-(strip["x"]+strip["width"]/2))<1
            if foot:
                expect(p.locator("#il3")).to_have_text("Radiation")
                expect(p.locator("#il4")).to_have_text("Wallet")
                assert p.locator("#il2").bounding_box()["x"]<mic["x"]<p.locator("#il3").bounding_box()["x"]
            assert p.evaluate("document.querySelectorAll('#voiceTalk').length===1")
        p.locator("#growPanel").click()
        expect(p.locator("header #voiceTalk")).to_be_visible()
        core_appearance("rgb(255, 70, 92)",False)
        assert b.bounding_box()["height"]>=48
        p.locator("#growPanel").click()
        expect(p.locator(".instruments #voiceTalk")).to_be_visible()
        begin(False)
        p.evaluate("""() => {
            socket.reply({type:"response.output_audio.delta",delta:"AAAAAA=="})
            ask('display',{view:'prices',query:'Totorite',system:'Stanton',reply:'confirm'})
        }""")
        expect(b).to_have_attribute("data-state","idle")
        assert p.evaluate("sent.filter(x=>x.type==='response.create').length===1")
        assert p.evaluate("JSON.parse(sent.find(x=>x.item).item.output)")=={"shown":True}
        expect(p.locator(".uxPrice strong")).to_have_text(["Station 1"])
        assert p.evaluate("!sent.find(x=>x.type==='session.update').session.tools[0].parameters.properties.reply.enum.includes('confirm')")
        begin()
        p.evaluate("ask('display',{view:'prices',query:'Torite',system:'Stanton',reply:'answer'})")
        expect(p.locator(".uxPrice strong")).to_have_text(["Station 1"])
        p.wait_for_function("sent.some(x=>x.item?.type==='function_call_output')")
        assert p.evaluate("JSON.parse(sent.find(x=>x.item).item.output).results.count===1")
        done()
        # The rings stay concentric in both button sizes, including mid-pulse.
        def motion_names():
            return b.evaluate("e=>e.getAnimations({subtree:true}).map(a=>a.animationName)")
        def centered():
            assert b.evaluate("""e=>{
                const orb=e.querySelector('.voiceGlow').getBoundingClientRect()
                return [...e.querySelectorAll('.voiceGyro,.voiceSweep,.voiceWake,.voiceStar')]
                  .filter(el=>el.getClientRects().length).every(el=>{
                    const r=el.getBoundingClientRect()
                    return Math.abs(r.x+r.width/2-orb.x-orb.width/2)<1 &&
                           Math.abs(r.y+r.height/2-orb.y-orb.height/2)<1
                  })
            }""")
        assert not motion_names()
        rest=b.locator(".voiceLine").get_attribute("d")
        p.evaluate("sent.length=0;voiceKey('down')")
        expect(b).to_have_attribute("data-state","recording")
        p.wait_for_function("document.querySelector('.voiceGlow').r.baseVal.value>14")
        assert "voiceOrbit" in motion_names()
        assert b.locator(".voiceLine").get_attribute("d")!=rest
        centered()
        p.wait_for_timeout(450)
        p.evaluate("voiceKey('up')")
        expect(b).to_have_attribute("data-state","waiting")
        assert "voiceThink" in motion_names()
        centered()
        p.evaluate("""()=>{
            const pcm=Int16Array.from({length:19200},(_,i)=>Math.round(5200*Math.sin(i*.07)))
            socket.reply({type:"response.output_audio.delta",
              delta:btoa(String.fromCharCode(...new Uint8Array(pcm.buffer)))})
            finishVoice()
        }""")
        expect(b).to_have_attribute("data-state","speaking")
        p.wait_for_function("document.querySelector('.voiceGlow').r.baseVal.value>14")
        centered()
        expect(b).to_have_attribute("data-state","idle")
        assert not motion_names()
        assert b.locator(".voiceLine").get_attribute("d")==rest
        p.locator("#growPanel").click()
        p.evaluate("voiceKey('down')")
        expect(b).to_have_attribute("data-state","recording")
        p.wait_for_timeout(160)
        centered()
        p.emulate_media(reduced_motion="reduce")
        expect(b.locator(".voiceLine")).to_have_attribute("d",rest)
        assert not motion_names()
        core_appearance("rgb(255, 57, 75)",True)
        p.evaluate("voiceKey('cancel')")
        p.emulate_media(reduced_motion="no-preference")
        p.locator("#growPanel").click()
        raw=display({"view":"prices","query":"Thorite (Raw)","reply":"answer"})
        assert raw["results"]["resource"]=="Torite (Ore)"
        for s in ("Thorite","Totorite","Torite"):
            result=display({"view":"mining","query":s,"reply":"answer"})
            assert result["mineral"]=="Torite" and result["signatures"][0]["rs"]==11700,result
        assert display({"view":"mining","query":"or"})=={"shown":True}
        expect(p.locator(".mineReturn .oreSelect")).to_contain_text("Gold")
        expect(p.locator(".minePlace")).to_have_count(2)
        def narrow(system):
            begin()
            assert p.evaluate("sent.find(i=>i.type==='session.update').session.tools.some(t=>t.name==='filter_system')")
            p.evaluate("system=>ask('filter_system',{system})",system)
            p.wait_for_function("sent.some(x=>x.item?.type==='function_call_output')")
            result=p.evaluate("JSON.parse(sent.find(x=>x.item).item.output)")
            expect(b).to_have_attribute("data-state","idle")
            assert p.evaluate("sent.filter(x=>x.type==='response.create').length===1")
            return result
        assert narrow("Nyx")=={"shown":True}
        expect(p.locator(".mineReturn .oreSelect")).to_contain_text("Gold")
        expect(p.locator(".mineSystems .selected")).to_have_text("Nyx")
        expect(p.locator(".minePlace")).to_contain_text(["Levski"])
        expect(p.locator(".mineGrid button")).to_have_count(1)
        assert narrow("Nyx")=={"shown":True}
        assert narrow("Pyro")=={"shown":True}
        expect(p.locator(".minePlace")).to_have_count(0)
        assert display({"view":"mining","system":"Stanton"})=={"shown":True}
        expect(p.locator(".minePlace")).to_contain_text(["Moon"])
        narrow("All")
        expect(p.locator(".minePlace")).to_have_count(2)
        assert not narrow("Unknown")["shown"]
        expect(p.locator(".mineSystems .selected")).to_have_text("All")
        p.locator(".mineSites .minePlace").filter(has_text="Levski").click()
        assert display({"view":"mining","primary_only":True})=={"shown":True}
        expect(p.locator(".mineArea")).to_contain_text("Levski")
        expect(p.locator(".mineOre")).to_have_count(0)
        assert display({"view":"mining","primary_only":False})=={"shown":True}
        expect(p.locator(".mineOre")).to_contain_text(["Gold"])
        display({"view":"prices","query":"Torite","buy":True})
        narrow("Nyx")
        expect(p.locator(".uxChoice.picked")).to_have_text(["Refined","Buy","Nyx"])
        assert p.evaluate("Vocabulary.match('Taranite',['Taranite','Laranite']).value")=="Taranite"
        assert p.evaluate("Vocabulary.match('Laranite',['Taranite','Laranite']).value")=="Laranite"
        assert p.evaluate("Vocabulary.match('Zaranite',['Taranite','Laranite']).choices.length")==2
        assert p.evaluate("Vocabulary.match('3900',['3901']).value")=="3900"
        assert p.evaluate("Vocabulary.match('Omnisky 9',['Omnisky 6']).value")=="Omnisky 9"
        assert p.evaluate("Vocabulary.match('Monde',['Monde A','Monde B']).value")=="Monde"
        assert display({"view":"equipment","query":"Palisadéé"})=={"shown":True}
        expect(p.locator(".uxEquip strong")).to_have_text(["Palisade"])
        for request in ["Affiche-moi le Corsair", "Affiche-moi les caractéristiques du Corsair"]:
            assert display({"view":"ships","query":request})=={"shown":True}
            expect(p.locator(".sgHeader strong")).to_have_text("Drake Corsair")
        response=display({"view":"ships","ship":"Corsair","reply":"answer"})
        assert response["hullHP"]==91000 and response["fullArmor"]["physical"]==156, response
        for request,model in [
            ("Wolf L21","Kruger L-21 Wolf"), ("L 21 Wolf","Kruger L-21 Wolf"),
            ("Wolf L21 Wikelo War Special","Kruger L-21 Wolf Wikelo War Special"),
            ("Sanctus","RSI Constellation Mk V Centaurus"),
            ("Taurus","RSI Constellation Mk IV Taurus"),
            ("Mantis","RSI Mantis"), ("Corser","Drake Corsair"),
            ("Hornet F7C Mark 2","Anvil F7C Hornet Mk II"),
        ]:
            assert display({"view":"ships","query":request})=={"shown":True}
            expect(p.locator(".sgHeader strong")).to_have_text(model)
        assert display({"view":"ships","query":"Cutlass"})=={"shown":False}
        expect(p.locator(".sgShip span")).to_have_text(["Drake Cutlass Black","Drake Cutlass Blue"])
        for request in ["Wolf L23","Unrelated"]:
            assert display({"view":"ships","query":request})=={"shown":False}
            expect(p.locator(".sgHeader")).to_have_count(0)
            expect(p.locator("#ships .mineInput")).not_to_contain_text(request)
            assert p.locator(".sgShip").count()>0
        assert display({"view":"blueprints","query":"Test Driev","reply":"answer"})["recipe"]=="Test Drive"
        for query in ["les blueprints que je possède","mes plans","possédés","my blueprints","owned","plans obtenus"]:
            assert display({"view":"blueprints","query":query})=={"shown":True}
            expect(p.locator(".bpFilters .selected")).to_have_text("Owned")
            expect(p.locator(".bpOwned")).to_have_count(2)
            expect(p.get_by_text("Not learned",exact=True)).to_have_count(0)
        for args in [{"view":"owned"},{"view":"blueprints","owned":True},{"view":"blueprints","query":"mes plans Standard"}]:
            owned=display({**args,"reply":"answer"})
            expected={"Standard"} if args.get("query") else {"Standard","Test Drive"}
            assert owned["filter"]=="Owned" and set(owned["examples"])==expected,owned
        for args in [{"view":"new_blueprints"},{"view":"blueprints","query":"les nouveaux plans"},
                     {"view":"blueprints","query":"les blueprints ajoutés dans la dernière mise à jour Star Citizen"}]:
            fresh=display({**args,"reply":"answer"})
            assert fresh["filter"]=="New" and fresh["examples"]==["Test Drive"],fresh
            expect(p.locator(".bpFilters .selected")).to_have_text("New")
        assert display({"view":"blueprints","reply":"answer"})["filter"]=="All"
        expect(p.locator(".bpFilters .selected")).to_have_text("All")
        p.evaluate("window.noBaseline=true;sample.builds[0]=sample.game_build='42'")
        expect(p.locator(".bpFilters button")).to_have_count(3)
        unavailable=display({"view":"new_blueprints","reply":"answer"})
        assert not unavailable["shown"] and unavailable["comparisonAvailable"] is False,unavailable
        expect(p.locator(".bpFilters .selected")).to_have_text("All")
        p.evaluate("window.noBaseline=false;sample.builds[0]=sample.game_build='1'")
        expect(p.locator(".bpFilters button")).to_have_count(4)
        route={"view":"routes","ship":"C2","query":"Levski"}
        assert display({**route,"budget":500000,"to":"TDD Area 18"})=={"shown":True}
        expect(p.locator("button.uxRoute .uxGross")).to_have_text("+154,639")
        assert display(route)=={"shown":True}
        expect(p.locator("button.uxRoute")).to_have_count(2)
        expect(p.locator(".uxShipBar")).to_contain_text("Unlimited")
        expect(p.locator("#uxContent")).to_contain_text("Anywhere")
        p.locator("button.uxRoute").first.click()
        expect(p.locator(".uxDetail")).to_contain_text("696 / 696")
        expect(p.locator(".uxDetail")).to_contain_text("Unlimited budget")
        assert "Infinity" not in p.locator("#uxContent").inner_text()
        assert "NaN" not in p.locator("#uxContent").inner_text()
        assert display({**route,"query":"Levsky","to":"Toutes destinations","scu":40,"reply":"answer"})["results"]["count"]==2
        expect(p.locator("button.uxRoute").first).to_contain_text("40")
        for view,query in [("completed",""),("journal","réussis"),("journal","missions complétées"),("contracts","successful contracts")]:
            assert display({"view":view,"query":query})=={"shown":True}
            expect(p.locator(".jrRow")).to_have_count(2)
            expect(p.locator(".jrRow").first).to_contain_text("Another")
        assert display({"view":"last_completed","reply":"answer"})["title"]=="Another"
        begin()
        p.evaluate("ask('display',{view:'journal',reply:'silent'})")
        expect(b).to_have_attribute("data-state","idle")
        assert p.evaluate("sent.filter(x=>x.type==='response.create').length===1")
        begin()
        assert p.evaluate("!gameChoices().length")
        p.evaluate("ask('game',{action:'visor_wipe'})")
        assert p.evaluate("!actions.length")
        done()
        p.evaluate("cfg.actions=true;window.refreshVoice()")
        begin()
        assert p.evaluate("JSON.stringify(gameChoices())===JSON.stringify(sdk)")
        p.evaluate("ask('game',{action:'made_up'})")
        p.wait_for_function("sent.some(x=>x.item)")
        assert not p.evaluate("actions.length")
        expect(p.locator("#feedback")).to_have_text("Game command not confirmed")
        expect(b).to_have_attribute("data-state","idle")
        for action in ["visor_wipe","v_power_set_off","v_atc_request","v_eject","emote_wave"]:
            begin()
            p.evaluate("""a=>{
                socket.reply({type:"response.output_audio.delta",delta:"AAAAAA=="})
                ask('game',{action:a})
            }""", action)
            expect(b).to_have_attribute("data-state","idle")
            assert p.evaluate("sent.filter(x=>x.type==='response.create').length===1")
            assert p.evaluate("actions.splice(0)")==[action]
        p.evaluate("sdk=['visor_wipe','v_eject']")
        begin()
        assert p.evaluate("gameChoices()")==["visor_wipe","v_eject"]
        p.evaluate("finishVoice(['game',{action:'visor_wipe'}],['game',{action:'visor_wipe'}],['game',{action:'v_eject'}])")
        p.wait_for_function("sent.filter(x=>x.item).length===3")
        assert p.evaluate("actions")==["visor_wipe"]
        done()
        begin()
        p.evaluate("sample.session++;sample.focus=false")
        p.wait_for_timeout(400)
        p.evaluate("ask('game',{action:'visor_wipe'})")
        assert p.evaluate("actions")==["visor_wipe"]
        done()
        p.evaluate("sent.length=0;voiceKey('down')")
        expect(b).to_have_attribute("data-state","recording")
        p.evaluate("voiceKey('cancel')")
        expect(b).to_have_attribute("data-state","idle")
        assert not p.evaluate("sent.some(x=>x.audio)||commands.length")
        p.close()
        s=browser.new_page(viewport={"width":570,"height":646})
        s.on("pageerror",lambda e:errors.append(str(e)))
        s.add_init_script(STUB+PREFS+MOCK+"__TAURI__.window.getCurrentWindow=()=>({label:'settings'});")
        s.goto(url)
        for lang in ("en","fr"):
            s.locator("#language").select_option(lang)
            s.locator("#openVoice").click()
            expect(s.locator("#voicePage")).to_be_visible()
            assert s.locator("#voiceDone").bounding_box()["y"]+44<=646
            assert s.evaluate("document.body.scrollWidth<=570")
            expect(s.locator("#voiceName option")).to_have_count(10)
            expect(s.locator("#voiceName")).to_have_value("marin" if lang=="en" else "cedar")
            s.locator("#voiceName").select_option("cedar")
            s.locator("#voiceEnabled").check()
            expect(s.locator("#voiceActions").locator("..")).to_contain_text("sans confirmation" if lang=="fr" else "without confirmation")
            s.locator("#voiceKey").select_option("123")
            s.locator("#voiceSave").click()
            s.wait_for_function("cfg.enabled&&cfg.key===123&&voiceNameChoice==='cedar'")
            assert s.evaluate("!cfg.actions&&!opened&&!requests.length")
            s.locator("#voiceDone").click()
            expect(s.locator("#preferences")).to_be_visible()
        assert not errors,errors
        browser.close()
        server.shutdown()
        print("Voice UI, PCM and mocked Realtime checks passed")

if __name__=="__main__":
    main()
