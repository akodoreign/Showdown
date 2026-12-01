"""Verify the original True3D roster in system Chrome, with real engine updates.

python tools/playtest/true3d_fighters.py http://127.0.0.1:8765 [screenshot-directory]
Requires the Python playwright package and installed Google Chrome.
"""
import hashlib
import json
from pathlib import Path
import sys

from playwright.sync_api import sync_playwright


ROOT = Path(__file__).resolve().parents[2]
URL = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8765"
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else None
if OUT:
    OUT.mkdir(parents=True, exist_ok=True)

with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="chrome", headless=True, args=[
        "--use-angle=d3d11", "--ignore-gpu-blocklist", "--mute-audio",
    ])
    try:
        page = browser.new_page(viewport={"width": 1280, "height": 720})
        page.set_default_timeout(120_000)
        errors, forbidden, loaded = [], [], {}
        page.on("pageerror", lambda error: errors.append(str(error)))

        def response_received(response):
            path = response.url.split("?", 1)[0]
            if any(part in path for part in ("/sprites3d/", "/combat-body.glb", "/tailoring/", "/clothing/")):
                forbidden.append(path)
        page.on("response", response_received)

        def original_model(route):
            response = route.fetch()
            body = response.body()
            actor = route.request.url.split("/")[-2]
            loaded[actor] = hashlib.sha256(body).hexdigest()
            route.fulfill(response=response, body=body)

        page.route("**/*_base.glb", original_model)
        page.goto(URL)
        page.wait_for_function("() => window.RokuganShowdown?.app")
        roster = page.evaluate("window.RokuganShowdown.roster.map(f => f.id)")
        receipts = json.loads((ROOT / "art" / "True3d" / "roster-receipt.json").read_text())
        expected = {f["id"]: f["glb_sha256"] for f in receipts["fighters"]}
        assert set(roster) == set(expected), "True3D manifest does not cover the roster"
        for i in range(0, len(roster), 2):
            pair = [roster[i], roster[(i + 1) % len(roster)]]
            if i:
                page.reload()
                page.wait_for_function("() => window.RokuganShowdown?.app")
            result = page.evaluate("""async pair => {
                const app=window.RokuganShowdown.app;
                app.loop=()=>{};
                await app.startMatch({p1:pair[0],p2:pair[1],arena:'kakita_garden',cpu:{},rounds:1,timer:0});
                const m=app.match;
                if (!m) throw Error('Match did not load: '+pair);
                const THREE=await import('three');
                const check=(ok,message)=>{if(!ok) throw Error(message);};
                const report=[];
                for (const [i,s] of m.sprites.entries()) {
                    check(s.skin && !s.sheet,'Fighter is not a live 3D rig');
                    check(s.assets.source===`art/True3d/${pair[i]}/${pair[i]}_base.glb`,'Wrong original model');
                    const meshes=[];
                    s.model.traverse(o=>{if(o.isSkinnedMesh) meshes.push(o);});
                    check(meshes.length>0,'Missing skinned surface');
                    check(s.skin.sections.size===1 && s.skin.sections.has('body'),'Replacement costume was mounted');
                    let moving=0, vertices=0;
                    const before=[];
                    for(const mesh of meshes) {
                        const p=mesh.geometry.getAttribute('position'),w=mesh.geometry.getAttribute('skinWeight');
                        vertices+=p.count;
                        check(w.count===p.count,'Missing rig weights');
                        for(let v=0;v<w.count;v++) {
                            let sum=0;
                            for(let k=0;k<4;k++) sum+=w.getComponent(v,k);
                            check(Number.isFinite(sum) && Math.abs(sum-1)<.0001,'Invalid skin weights');
                        }
                        before.push(Array.from({length:Math.min(100,p.count)},(_,k)=>
                            mesh.getVertexPosition(Math.floor(k*p.count/100),new THREE.Vector3()).clone()));
                    }
                    for(const normal of ['kick','heavy']) {
                        const f=m.f[i];f.toNeutral();f.startNormal(normal);
                        f.mf=f.move.startup;f.sf=12;
                        for(let tick=0;tick<10;tick++) s.update(tick/60);
                        s.root.updateMatrixWorld(true);
                        for(const [j,mesh] of meshes.entries()) {
                            const p=mesh.geometry.getAttribute('position');
                            for(let k=0;k<before[j].length;k++) {
                                const v=mesh.getVertexPosition(Math.floor(k*p.count/100),new THREE.Vector3());
                                check(v.toArray().every(Number.isFinite),'Nonfinite posed vertex');
                                if(v.distanceTo(before[j][k])>.005) moving++;
                            }
                        }
                    }
                    check(moving>10,'Rig does not deform during attacks');
                    const primary=s.assets.gear.find(g=>g.role==='primary');
                    if(m.f[i].def.weapon==='fists') check(!primary,'Fist fighter got a substitute weapon');
                    else {
                        check(primary?.kind===m.f[i].def.weapon && s.primaryMesh?.parent===s.model,'Weapon not mounted');
                        check(s.primaryMesh.visible,'Attacking fighter has no visible weapon');
                        const hand=primary.socket==='hand_L'?'L':'R';
                        check(s.primaryMesh.position.distanceTo(s.skin.bones['grip'+hand].position)<.2,'Weapon detached from hand');
                        m.f[i].disarmed=true;s.update(1);
                        check(!s.primaryMesh.visible,'Disarm did not hide weapon');
                        m.f[i].disarmed=false;
                    }
                    if(s.secondaryMesh) {
                        check(s.secondaryMesh.parent===s.model,'Offhand not mounted');
                        check(s.secondaryMesh.position.distanceTo(s.skin.bones.gripL.position)<.001,'Offhand detached');
                    }
                    if(primary?.kind==='yumi') {
                        const f=m.f[i];f.toNeutral();
                        f.startSpecial(f.def.specials.find(sp=>sp.proj?.kind==='arrow'),1,false);
                        f.mf=f.move.startup-1;s.update(1);
                        check(s.nocked?.visible && s.flexString.every(o=>o.visible),'Bow draw is not rigged');
                        f.mf=f.move.startup;s.update(1);
                        check(!s.nocked.visible && s.flexString.every(o=>!o.visible),'Arrow not released');
                    }
                    for(const facing of [-1,1]) for(const state of ['idle','walk','crouch','jump','hurt','knockdown','down','getup','win']) {
                        const f=m.f[i];f.toNeutral();f.facing=facing;f.state=state;f.sf=14;
                        s.update(2);s.root.updateMatrixWorld(true);
                        for(const bone of Object.values(s.skin.bones))
                            check(bone.matrixWorld.elements.every(Number.isFinite),'Nonfinite pose '+state);
                    }
                    m.f[i].toNeutral();s.update(3);
                    report.push({id:pair[i],vertices,moving,weapon:primary?.kind??'fists',source:s.assets.source});
                }
                m.phase='fight';
                for(let tick=0;tick<60;tick++) {app.input.poll();m.step();}
                app.renderer.render(app.scene,app.camera);
                return report;
            }""", pair)
            for fighter in result:
                actor = fighter["id"]
                assert loaded.get(actor) == expected[actor], f"{actor}: loaded bytes differ from original receipt"
            if OUT:
                page.screenshot(path=str(OUT / ("-".join(pair) + ".png")))
            print(json.dumps(result), flush=True)
        page.route("**/True3d/natsuko/natsuko_base.glb",
                   lambda route: route.fulfill(status=404, body="Missing original"))
        failure = page.evaluate("""async () => {
            const {loadFighters}=await import('./js/live-fighter.js');
            const {BY_ID}=await import('./js/roster.js');
            try {const v=await loadFighters([BY_ID.natsuko]);v.dispose();return null;}
            catch(error) {return error.message;}
        }""")
        assert failure and "404" in failure, "Missing original silently fell back to different art"
        assert not forbidden, f"Legacy fighter assets requested: {forbidden}"
        assert not errors, f"Browser errors: {errors}"
        print(f"PASS: {len(roster)} original True3D fighters, animated rigs and weapons; no alternate assets.")
    finally:
        browser.close()
