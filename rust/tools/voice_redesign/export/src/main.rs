//! Headless reader: reuse the actual app page builder, with only its unused UI setup types stubbed.
#![allow(dead_code)]
extern crate self as rokugan_ui;
pub enum Mode { Arcade }
pub struct MatchSetup { pub mode: Mode, pub fighters:[String;2], pub outfits:[Option<String>;2], pub arena:String }
#[path="../../../../crates/app/src/story.rs"] mod presentation;
use rokugan_story::{content, talks, iuchiban, roster};
use serde_json::{json,Value};
fn run(mut run: presentation::StoryRun) -> Vec<Value> {
    let mut pages=vec![];
    while let Some(page)=run.page() {
        if let presentation::Page::Scene{title,id,group,ordinal,start_tick,ticks,..}=page {
            pages.push(json!({"title":title,"id":id,"group":group,"ordinal":ordinal,"start_tick":start_tick,"ticks":ticks,"beat":run.beat()}));
        }
        run.advance();
    }
    pages
}
fn main(){
    let chapters:Vec<_>=content::all().iter().map(|c|json!({"fighter":c.fighter,"voice":c.voice,"title":c.title,"scenes":[&c.prologue,&c.beat1,&c.beat2,&c.reveal,&c.ending],"pages":run(presentation::StoryRun::new(c.fighter).unwrap()),"mirror":iuchiban::mirror_taunt(c.fighter),"fallback":talks::fallback_cutaway_line(c.fighter)})).collect();
    assert_eq!(chapters.len(),roster::PLAYABLE.len());
    let roster:Vec<_>=rokugan_sim::data::ROSTER.iter().map(|d|json!({"id":d.id,"name":d.name,"specials":d.specials.iter().map(|s|json!({"name":s.name})).collect::<Vec<_>>(),"super":{"name":d.super_move.name},"quotes":d.quotes})).collect();
    let dump=json!({"roster":roster,"chapters":chapters,"talks":talks::all(),"shared":iuchiban::reveal_shared_beats(),"showcase":run(presentation::StoryRun::showcase_steppe().unwrap())});
    println!("{}",dump);
}
