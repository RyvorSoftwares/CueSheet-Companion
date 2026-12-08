#![cfg_attr(target_os="windows",windows_subsystem="windows")]
use cuesheet_companion::*;
use eframe::egui::{self, Color32};
use std::{path::PathBuf,sync::{Arc,Mutex}};
struct App{data:Arc<Mutex<Library>>,path:PathBuf,draft:Option<Record>,dirty:bool,status:String,ip:String,port:u16,search:String,discard:Option<Option<Record>>}
impl App{
 fn select(&mut self,r:Option<Record>){if self.dirty{self.discard=Some(r)}else{self.draft=r;self.status.clear();}}
 fn publish(&mut self){if let Some(r)=&mut self.draft{r.show.cues.sort_by_key(|c|(c.act,c.scene));let mut data=self.data.lock().unwrap();let server_id=data.server_id.clone();match publish(&mut data,&self.path,Publish{id:r.id.clone(),expected_revision:r.revision,server_id,show:r.show.clone()}){Ok(next)=>{self.status=format!("Published revision {}. Ready to download on iPad.",next.revision);*r=next;self.dirty=false},Err((_,e))=>self.status=e}}}
}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 ctx.request_repaint_after(std::time::Duration::from_secs(2));
 egui::TopBottomPanel::top("header").show(ctx,|ui|{ui.horizontal(|ui|{ui.heading("CueSheet Companion");ui.label("Native Rust · Local Wi-Fi");});});
 egui::SidePanel::left("library").resizable(true).default_width(280.).show(ctx,|ui|{
 ui.heading("Shows");if ui.button("+ New show").clicked(){self.select(Some(Record{id:id(),revision:0,show:Show{created_at:Some(now()),..Default::default()}}))}
 ui.text_edit_singleline(&mut self.search);
 let mut shows=self.data.lock().unwrap().shows.clone();shows.sort_by_key(|r|r.show.name.to_lowercase());
 egui::ScrollArea::vertical().max_height(240.).show(ui,|ui|{for r in shows{if !format!("{} {} {}",r.show.name,r.show.show_year,r.show.show_type).to_lowercase().contains(&self.search.to_lowercase()){continue}let chosen=self.draft.as_ref().is_some_and(|x|x.id==r.id);if ui.selectable_label(chosen,format!("{} · {} cues",r.show.name,r.show.cues.len())).clicked(){self.select(Some(r));}}});
 ui.separator();ui.heading("Pair iPad");ui.label("Laptop private IPv4 address");ui.text_edit_singleline(&mut self.ip);let key=self.data.lock().unwrap().key.clone();
 if let Some(code)=self.ip.parse().ok().and_then(|ip|pairing_code(ip,self.port,&key)){
 if let Ok(qr)=qrcode::QrCode::new(code.as_bytes()){let n=qr.width();let modules=qr.to_colors();let (rect,_)=ui.allocate_exact_size(egui::vec2(220.,220.),egui::Sense::hover());ui.painter().rect_filled(rect,0.,Color32::WHITE);let step=rect.width()/(n+8) as f32;for y in 0..n{for x in 0..n{if modules[y*n+x]==qrcode::Color::Dark{let p=rect.min+egui::vec2((x+4) as f32*step,(y+4) as f32*step);ui.painter().rect_filled(egui::Rect::from_min_size(p,egui::vec2(step,step)),0.,Color32::BLACK);}}}}
 ui.label("Scan in CueSheet → Companion → Pair laptop");if ui.button("Copy pairing code").clicked(){ctx.copy_text(code.clone());}ui.add(egui::Label::new(code).wrap());}else{ui.label("Enter your laptop's private IPv4 address.");}
 ui.label("Use trusted Wi-Fi only. Close this app to stop sharing.");
 });
 egui::CentralPanel::default().show(ctx,|ui|{
 ui.horizontal(|ui|{if ui.button("Publish to iPad").clicked(){self.publish()}if ui.button("Reload selected").clicked(){let latest=self.draft.as_ref().and_then(|r|self.data.lock().unwrap().shows.iter().find(|x|x.id==r.id).cloned());if latest.is_some(){self.select(latest)}}if ui.button("Duplicate as new").clicked(){if let Some(r)=&self.draft{let mut r=r.clone();r.id=id();r.revision=0;r.show.name.push_str(" (copy)");self.select(Some(r));}}if self.dirty{ui.label("Unsaved changes");}});
 ui.label(&self.status);ui.separator();
 if let Some(r)=&mut self.draft{
 let s=&mut r.show;let mut changed=false;
 egui::ScrollArea::vertical().show(ui,|ui|{
 ui.heading("Show details");for (label,value) in [("Show name",&mut s.name),("Show year",&mut s.show_year),("Show type",&mut s.show_type),("Position type",&mut s.position_type)]{ui.horizontal(|ui|{ui.label(label);changed|=ui.text_edit_singleline(value).changed();});}
 ui.horizontal(|ui|{ui.label("Quantity (1–24)");changed|=ui.add(egui::DragValue::new(&mut s.quantity).range(0..=24)).changed();});
 let (act,scene)=s.cues.last().map(|c|(c.act,c.scene)).unwrap_or((1,1));let empty=s.cues.is_empty();
 ui.horizontal(|ui|{ui.add_enabled_ui(s.quantity>0&&!s.position_type.trim().is_empty(),|ui|{
 if ui.button("+ Cue").clicked(){add_cue(s,act,scene);changed=true}if ui.button("+ Scene").clicked(){add_cue(s,act,if empty{1}else{(scene+1).min(999)});changed=true}if ui.button("+ Act").clicked(){add_cue(s,if empty{1}else{(act+1).min(999)},1);changed=true}});});
 let mut remove=None;let mut movement=None;let mut i=0;let n=s.cues.len();
 while i<n{let a=s.cues[i].act;let mut end=i+1;while end<n&&s.cues[end].act==a{end+=1}
 egui::CollapsingHeader::new(format!("Act {a}")).id_salt(("act",a)).default_open(true).show(ui,|ui|{
 let mut j=i;while j<end{let scene=s.cues[j].scene;let mut e=j+1;while e<end&&s.cues[e].scene==scene{e+=1}
 egui::CollapsingHeader::new(format!("Scene {scene}")).id_salt(("scene",a,scene)).default_open(true).show(ui,|ui|{
 for k in j..e{ui.push_id(k,|ui|{ui.group(|ui|{ui.horizontal(|ui|{ui.strong(format!("Cue {}",k+1));if k>j&&ui.button("↑").clicked(){movement=Some((k,k-1))}if k+1<e&&ui.button("↓").clicked(){movement=Some((k,k+1))}if ui.button("Delete").clicked(){remove=Some(k)}});
 let c=&mut s.cues[k];ui.horizontal(|ui|{ui.label("Act");changed|=ui.add(egui::DragValue::new(&mut c.act).range(1..=999)).changed();ui.label("Scene");changed|=ui.add(egui::DragValue::new(&mut c.scene).range(1..=999)).changed();});
 ui.label("Shared trigger / standby");changed|=ui.text_edit_multiline(&mut c.trigger).changed();
 for p in 1..=s.quantity{ui.separator();ui.strong(format!("{} {p}",s.position_type));let key=p.to_string();let mut v=c.positions.get(&key).cloned().unwrap_or_default();ui.label("Action");let mut edit=ui.text_edit_singleline(&mut v.action).changed();ui.label("Notes");edit|=ui.text_edit_multiline(&mut v.notes).changed();if edit{c.positions.insert(key,v);changed=true}}
 });});}
 });j=e;}
 });i=end;}
 if let Some(k)=remove{s.cues.remove(k);changed=true}if let Some((a,b))=movement{if remove.is_none(){s.cues.swap(a,b);changed=true}}if changed{s.cues.sort_by_key(|c|(c.act,c.scene));}
 });
 if changed{self.dirty=true;}
 }else{ui.label("Create a show or upload an existing iPad show from Companion.");}
 });
 if self.discard.is_some(){egui::Window::new("Unsaved changes").collapsible(false).show(ctx,|ui|{ui.label("Discard this unpublished draft?");if ui.button("Discard").clicked(){self.draft=self.discard.take().flatten();self.dirty=false}if ui.button("Cancel").clicked(){self.discard=None}});}
 }
}
fn main()->eframe::Result<()>{
 let path=dirs::home_dir().unwrap_or_else(||PathBuf::from(".")).join(".cuesheet").join("library.json");
 let (data,status)=match load(&path){Ok(d)=>(d,String::new()),Err(e)=>{return eframe::run_native("CueSheet error",eframe::NativeOptions::default(),Box::new(move |_|Ok(Box::new(ErrorApp(e)))))}};
 let data=Arc::new(Mutex::new(data));let status=start_server(data.clone(),path.clone(),PORT).err().unwrap_or(status);
 let app=App{data,path,draft:None,dirty:false,status,ip:local_ip().map(|i|i.to_string()).unwrap_or_default(),port:PORT,search:String::new(),discard:None};
 eframe::run_native("CueSheet Companion",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1150.,800.]),..Default::default()},Box::new(move |_|Ok(Box::new(app))))
}
struct ErrorApp(String);
impl eframe::App for ErrorApp{fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){egui::CentralPanel::default().show(ctx,|ui|{ui.heading("Cannot open library");ui.label(&self.0);ui.label("Original library was not overwritten.");});}}
