"""Run from project root after npm run build, on macOS only. Builds an isolated tray fixture with no account loading or polling."""
from pathlib import Path
import shutil
p=Path('.build/native099')
p.mkdir(exist_ok=True)
for folder in ['src','icons']:
 shutil.copytree('src-tauri/'+folder,p/folder,dirs_exist_ok=True)
for file in ['Cargo.toml','Cargo.lock','build.rs','tauri.conf.json']:
 text=Path("src-tauri/"+file).read_text().replace('local.larkbridge.desktop','local.larkbridge.traycheck').replace('larky','traycheck099').replace('Larky','traycheck099').replace('../dist','../../dist')
 if file=='Cargo.toml':
  text=text.replace('[dependencies]','[dependencies]\nobjc2="0.6"')
 (p/file).write_text(text)
f=p/'src/desktop.rs'
s=f.read_text()
a=s.index('            let path = app.path()')
b=s.index('            Ok(())\n        })\n        .on_window_event',a)
s=s[:a]+'''            let mut b=state.inner.lock().unwrap();
            b.routes[0].alias="NEVER_INCLUDE_ALIAS".into();
            b.routes[0].stats.message="NEVER_INCLUDE_TEXT".into();
            b.routes[0].mark();
            b.incident(None,"测试","凭据库访问失败");
            b.routes[0].rule.dm=true;
            b.routes[0].rule.calendar=Some(calendar::Plan{minutes:10,titles:false,morning:None,tentative:false,changes:false});
            b.routes[0].paused=true;
            b.routes[1].rule.dm=true;
            b.routes[1].rule.enabled=true;
            drop(b);
            quick::install(app.handle(), &state)?;
            hide_window(app.handle());
            let handle=app.handle().clone();
            std::thread::spawn(move||{
                let tray=handle.tray_by_id("bridge").unwrap();
                let w=handle.get_webview_window("main").unwrap();
                let delay=||std::thread::sleep(Duration::from_millis(900));
                delay();
                assert!(!w.is_visible().unwrap());
                for action in 0..6 {
                    let ok=tray.with_inner_tray_icon(move |it|{
                        let m=it.ns_status_item().unwrap().menu(objc2::MainThreadMarker::new().unwrap()).unwrap();
                        let group=(0..m.numberOfItems()).find(|idx|m.itemAtIndex(*idx).unwrap().title().to_string()=="转发设置").unwrap();
                        let directions=m.itemAtIndex(group).unwrap().submenu().unwrap();
                        let left=directions.itemAtIndex(0).unwrap().submenu().unwrap();
                        let right=directions.itemAtIndex(1).unwrap();
                        let title=m.itemAtIndex(0).unwrap().title().to_string();
                        let lead=left.itemAtIndex(6).unwrap().title().to_string();
                        let status=right.title().to_string();
                        println!("Native step {action} {title} / {lead} / {status}");
                        match action {
                            0=>left.itemAtIndex(6).unwrap().submenu().unwrap().performActionForItemAtIndex(3),
                            1=>{
                                if !lead.contains("30") || left.itemAtIndex(6).unwrap().submenu().unwrap().itemAtIndex(3).unwrap().state()!=1 {return false}
                                let pause=(0..m.numberOfItems()).find(|idx|m.itemAtIndex(*idx).unwrap().title().to_string().starts_with("暂停　")).unwrap();
                                m.performActionForItemAtIndex(pause);
                            }
                            2=>{
                                if !status.contains("已暂停"){return false}
                                m.performActionForItemAtIndex(1);
                            }
                            3=>m.performActionForItemAtIndex(m.numberOfItems()-2),
                            4=>m.performActionForItemAtIndex(1),
                            _=>{}
                        }
                        true
                    }).unwrap();
                    if !ok {std::process::exit(12)}
                    delay();
                    if action==4 {w.close().unwrap();delay();}
                    if action==5 {
                        let checks=crate::check::self_check().unwrap();
                        let checks=serde_json::to_value(checks).unwrap();
                        if !checks.as_array().unwrap().iter().all(|item|item["ok"]==true){std::process::exit(14)}
                        println!("Native offline checks {}",checks.as_array().unwrap().len());
                    }
                    if w.is_visible().unwrap()!=(action==2){std::process::exit(13)}
                }
                w.eval(r#"[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='运行记录')?.click()"#).unwrap();
                delay();
                w.eval(r#"[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='导出诊断日志')?.click()"#).unwrap();
                delay();
                delay();
                println!("native smoke OK");
                handle.exit(0);
            });
''' + s[b:]
s=s.replace('    if on {','    return Err("isolated".into()); if on {')
s=s.replace('            operate,','').replace('            prepared_apps,','')
s=s.replace('            assistant::model,','').replace('            assistant::analyze,','')
f.write_text(s)

import os,subprocess,tempfile
diag=p/'src/diagnostics.rs'
content=diag.read_text()
a=content.index("    let dir = app")
b=content.index("    let rt =",a)
content=content[:a]+"""    let _=app;
    let dir=std::path::PathBuf::from(std::env::var_os("LB_TEST_DOWNLOAD").unwrap());
"""+content[b:]
diag.write_text(content)
root=Path.cwd()
env={**os.environ,"CARGO_TARGET_DIR":str(root/"src-tauri/target"),"CARGO_NET_OFFLINE":"true"}
subprocess.run(["cargo","build","--offline","--release","--features","custom-protocol","--manifest-path",str(root/p/"Cargo.toml")],env=env,check=True)
with tempfile.TemporaryDirectory() as out:
 subprocess.run([str(root/"src-tauri/target/release/traycheck099")],env={**os.environ,"LB_TEST_DOWNLOAD":out},timeout=35,check=True)
 files=list(Path(out).glob("*.txt"))
 assert len(files)==1, "Expected one native diagnostic export"
 report=files[0].read_text(encoding="utf-8-sig")
 assert "NEVER_INCLUDE" not in report and "凭据库" in report and "来源 A" in report
 print("native diagnostic export OK")
