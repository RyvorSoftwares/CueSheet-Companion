#![cfg_attr(target_os="windows",windows_subsystem="windows")]
use cuesheet_companion::*;
use eframe::egui::{self, Color32};
use std::{path::PathBuf,sync::{Arc,Mutex},collections::BTreeMap};
use serde::{Serialize,Deserialize};
#[derive(Clone,Default,Serialize,Deserialize)]struct EditHistory{undo:Vec<Show>,redo:Vec<Show>}
#[derive(Default,Serialize,Deserialize)]struct Preferences{#[serde(default)] dark:Option<bool>,#[serde(default)] progress:BTreeMap<String,usize>,#[serde(default)] operators:BTreeMap<String,u32>,#[serde(default)] hide_others:BTreeMap<String,bool>,#[serde(default)] histories:BTreeMap<String,EditHistory>}

struct App{data:Arc<Mutex<Library>>,path:PathBuf,draft:Option<Record>,dirty:bool,status:String,ip:String,port:u16,search:String,discard:Option<Option<Record>>,prefs:Preferences,prefs_path:PathBuf,drag:Option<usize>,show_mode:bool,sort:usize,year:String,kind:String}
impl App{
 fn save_prefs(&self){if let Ok(bytes)=serde_json::to_vec(&self.prefs){if bytes.len()<=6*1024*1024{let _=std::fs::write(&self.prefs_path,bytes);}}}
 fn history_step(&mut self,redo:bool){if let Some(r)=&mut self.draft{let h=self.prefs.histories.entry(r.id.clone()).or_default();let (from,to)=if redo{(&mut h.redo,&mut h.undo)}else{(&mut h.undo,&mut h.redo)};if let Some(s)=from.pop(){to.push(r.show.clone());r.show=s;self.dirty=true;self.save_prefs();}}}
 fn show_screen(&mut self,ctx:&egui::Context){
 let Some(r)=self.draft.as_ref() else{self.show_mode=false;return};let s=&r.show;let id=r.id.clone();let mut p=(*self.prefs.progress.get(&id).unwrap_or(&0)).min(s.cues.len());let mut operator=(*self.prefs.operators.get(&id).unwrap_or(&1)).clamp(1,s.quantity.max(1));let mut hide=*self.prefs.hide_others.get(&id).unwrap_or(&false);let before=(p,operator,hide);
 egui::CentralPanel::default().show(ctx,|ui|{ui.horizontal(|ui|{if ui.button("Back to editor").clicked(){self.show_mode=false}ui.heading(&s.name);if ui.button("Restart").clicked(){p=0}egui::ComboBox::from_id_salt("operator").selected_text(format!("{} {operator}",s.position_type)).show_ui(ui,|ui|{for i in 1..=s.quantity{ui.selectable_value(&mut operator,i,format!("{} {i}",s.position_type));}});ui.checkbox(&mut hide,"Hide others");});
 if p<s.cues.len(){let c=&s.cues[p];ui.heading(format!("Cue {} of {} · {}",p+1,s.cues.len(),scene_title(s,c.act,c.scene)));ui.label("SHARED TRIGGER / STANDBY");ui.heading(&c.trigger);ui.separator();
 egui::ScrollArea::vertical().max_height((ui.available_height()-160.).max(80.)).show(ui,|ui|{ui.columns(if hide||s.quantity==1{1}else{2},|cols|{cols[0].heading(format!("YOUR {} {operator}",s.position_type));if let Some(v)=c.positions.get(&operator.to_string()){cols[0].heading(&v.action);cols[0].label(&v.notes);}else{cols[0].label("No new action");}if cols.len()>1{for i in 1..=s.quantity{if i==operator{continue}cols[1].strong(format!("{} {i}",s.position_type));if let Some(v)=c.positions.get(&i.to_string()){cols[1].heading(&v.action);cols[1].label(&v.notes);}else{cols[1].label("No new action");}cols[1].separator();}}});});
 ui.separator();if let Some(next)=s.cues.get(p+1){ui.strong(format!("UP NEXT · Cue {} · {}",p+2,scene_title(s,next.act,next.scene)));ui.columns(if hide||s.quantity==1{2}else{3},|cols|{cols[0].label("Trigger");cols[0].strong(&next.trigger);cols[1].label(format!("{} {operator}",s.position_type));cols[1].strong(next.positions.get(&operator.to_string()).map(|v|v.action.as_str()).unwrap_or("No new action"));if cols.len()>2{for i in 1..=s.quantity{if i!=operator{cols[2].label(format!("{} {i}",s.position_type));cols[2].strong(next.positions.get(&i.to_string()).map(|v|v.action.as_str()).unwrap_or("No new action"));}}}});}else{ui.label("UP NEXT · End of show");}
 }else{ui.heading("Show complete");}
 ui.horizontal(|ui|{if ui.add_enabled(p>0,egui::Button::new("Previous")).clicked(){p-=1}if ui.add_enabled(p<s.cues.len(),egui::Button::new("GO / Next")).clicked(){p+=1}ui.label("Left / right arrow keys also work.");});
 if ctx.input(|i|i.key_pressed(egui::Key::ArrowLeft)){p=p.saturating_sub(1)}if ctx.input(|i|i.key_pressed(egui::Key::ArrowRight)){p=(p+1).min(s.cues.len())}
 });
 if before!=(p,operator,hide){self.prefs.progress.insert(id.clone(),p);self.prefs.operators.insert(id.clone(),operator);self.prefs.hide_others.insert(id,hide);self.save_prefs();}
 }
 fn select(&mut self,r:Option<Record>){if self.dirty{self.discard=Some(r)}else{if let Some(next)=&r{if self.draft.as_ref().is_none_or(|old|old.id!=next.id||old.revision!=next.revision){self.prefs.histories.remove(&next.id);}}self.draft=r;self.status.clear();self.drag=None;}}
 fn publish(&mut self){if let Some(r)=&mut self.draft{r.show.cues.sort_by_key(|c|(c.act,c.scene));let mut data=self.data.lock().unwrap();let server_id=data.server_id.clone();match publish(&mut data,&self.path,Publish{id:r.id.clone(),expected_revision:r.revision,server_id,show:r.show.clone()}){Ok(next)=>{self.status=format!("Published revision {}. Ready to download on iPad.",next.revision);*r=next;self.dirty=false},Err((_,e))=>self.status=e}}}
}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 ctx.request_repaint_after(std::time::Duration::from_secs(2));ctx.set_visuals(if self.prefs.dark.unwrap_or(true){egui::Visuals::dark()}else{egui::Visuals::light()});if self.show_mode{self.show_screen(ctx);return;}
 egui::TopBottomPanel::top("header").show(ctx,|ui|{ui.horizontal(|ui|{ui.heading("CueSheet Companion");ui.label("Native Rust · Local Wi-Fi");let mut dark=self.prefs.dark.unwrap_or(true);if ui.checkbox(&mut dark,"Dark mode").changed(){self.prefs.dark=Some(dark);self.save_prefs();}});});
 egui::SidePanel::left("library").resizable(true).default_width(280.).show(ctx,|ui|{
 ui.heading("Shows");if ui.button("+ New show").clicked(){self.select(Some(Record{id:id(),revision:0,show:Show{created_at:Some(now()),..Default::default()}}))}
 ui.text_edit_singleline(&mut self.search);
 ui.horizontal(|ui|{ui.label("Year");ui.text_edit_singleline(&mut self.year);});ui.horizontal(|ui|{ui.label("Type");ui.text_edit_singleline(&mut self.kind);});egui::ComboBox::from_id_salt("sort").selected_text(["Name A–Z","Newest created","Oldest created","Year","Show type"][self.sort]).show_ui(ui,|ui|{for (i,label) in ["Name A–Z","Newest created","Oldest created","Year","Show type"].iter().enumerate(){ui.selectable_value(&mut self.sort,i,*label);}});
 let mut shows=self.data.lock().unwrap().shows.clone();shows.retain(|r|(self.year.is_empty()||r.show.show_year.contains(&self.year))&&(self.kind.is_empty()||r.show.show_type.to_lowercase().contains(&self.kind.to_lowercase())));match self.sort{1=>shows.sort_by_key(|r|std::cmp::Reverse(r.show.created_at)),2=>shows.sort_by_key(|r|(r.show.created_at.is_none(),r.show.created_at)),3=>shows.sort_by_key(|r|std::cmp::Reverse(r.show.show_year.clone())),4=>shows.sort_by_key(|r|r.show.show_type.to_lowercase()),_=>shows.sort_by_key(|r|r.show.name.to_lowercase())}
 egui::ScrollArea::vertical().max_height(240.).show(ui,|ui|{for r in shows{if !format!("{} {} {}",r.show.name,r.show.show_year,r.show.show_type).to_lowercase().contains(&self.search.to_lowercase()){continue}let chosen=self.draft.as_ref().is_some_and(|x|x.id==r.id);if ui.selectable_label(chosen,format!("{} · {} cues",r.show.name,r.show.cues.len())).clicked(){self.select(Some(r));}}});
 ui.separator();ui.heading("Pair iPad");ui.label("Laptop private IPv4 address");ui.text_edit_singleline(&mut self.ip);let key=self.data.lock().unwrap().key.clone();
 if let Some(code)=self.ip.parse().ok().and_then(|ip|pairing_code(ip,self.port,&key)){
 if let Ok(qr)=qrcode::QrCode::new(code.as_bytes()){let n=qr.width();let modules=qr.to_colors();let (rect,_)=ui.allocate_exact_size(egui::vec2(220.,220.),egui::Sense::hover());ui.painter().rect_filled(rect,0.,Color32::WHITE);let step=rect.width()/(n+8) as f32;for y in 0..n{for x in 0..n{if modules[y*n+x]==qrcode::Color::Dark{let p=rect.min+egui::vec2((x+4) as f32*step,(y+4) as f32*step);ui.painter().rect_filled(egui::Rect::from_min_size(p,egui::vec2(step,step)),0.,Color32::BLACK);}}}}
 ui.label("Scan in CueSheet → Companion → Pair laptop");if ui.button("Copy pairing code").clicked(){ctx.copy_text(code.clone());}ui.add(egui::Label::new(code).wrap());}else{ui.label("Enter your laptop's private IPv4 address.");}
 ui.label("Use trusted Wi-Fi only. Close this app to stop sharing.");
 });
 egui::CentralPanel::default().show(ctx,|ui|{
 ui.horizontal(|ui|{if ui.button("Publish to iPad").clicked(){self.publish()}if ui.button("Reload selected").clicked(){let latest=self.draft.as_ref().and_then(|r|self.data.lock().unwrap().shows.iter().find(|x|x.id==r.id).cloned());if latest.is_some(){self.select(latest)}}if ui.button("Duplicate as new").clicked(){if let Some(r)=&self.draft{let mut r=r.clone();r.id=id();r.revision=0;r.show.name.push_str(" (copy)");self.select(Some(r));}}if ui.button("Undo").clicked(){self.history_step(false)}if ui.button("Redo").clicked(){self.history_step(true)}if ui.button("Show mode").clicked()&&self.draft.as_ref().is_some_and(|r|!r.show.cues.is_empty()){self.show_mode=true;}if self.dirty{ui.label("Unsaved changes");}});
 ui.label(&self.status);ui.separator();
 if let Some(r)=&mut self.draft{
 let original=r.show.clone();let record_id=r.id.clone();let s=&mut r.show;let mut changed=false;let mut drop_target=None;let mut drag=self.drag;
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
 let scene_key=format!("{a}/{scene}");let mut name=s.scene_names.as_ref().and_then(|m|m.get(&scene_key)).cloned().unwrap_or_default();
 egui::CollapsingHeader::new(if name.is_empty(){format!("Scene {scene}")}else{format!("Scene {scene} · {name}")}).id_salt(("scene",a,scene)).default_open(true).show(ui,|ui|{
 ui.horizontal(|ui|{ui.label("Scene label");if ui.text_edit_singleline(&mut name).changed(){let names=s.scene_names.get_or_insert_with(BTreeMap::new);if name.trim().is_empty(){names.remove(&scene_key);}else{names.insert(scene_key.clone(),name.clone());}changed=true;}});

 for k in j..e{ui.push_id(k,|ui|{let group=ui.group(|ui|{ui.horizontal(|ui|{let handle=ui.add(egui::Label::new("☰").sense(egui::Sense::drag()));if handle.drag_started(){drag=Some(k)}ui.strong(format!("Cue {}",k+1));if k>0&&ui.button("↑").clicked(){movement=Some((k,k-1))}if k+1<n&&ui.button("↓").clicked(){movement=Some((k,k+1))}if ui.button("Delete").clicked(){remove=Some(k)}});
 let c=&mut s.cues[k];ui.horizontal(|ui|{ui.label("Act");changed|=ui.add(egui::DragValue::new(&mut c.act).range(1..=999)).changed();ui.label("Scene");changed|=ui.add(egui::DragValue::new(&mut c.scene).range(1..=999)).changed();});
 ui.label("Shared trigger / standby");changed|=ui.text_edit_multiline(&mut c.trigger).changed();
 for p in 1..=s.quantity{ui.separator();ui.strong(format!("{} {p}",s.position_type));let key=p.to_string();let mut v=c.positions.get(&key).cloned().unwrap_or_default();ui.label("Action");let mut edit=ui.text_edit_singleline(&mut v.action).changed();ui.label("Notes");edit|=ui.text_edit_multiline(&mut v.notes).changed();if edit{c.positions.insert(key,v);changed=true}}
 });if drag.is_some()&&ui.input(|i|i.pointer.hover_pos().is_some_and(|p|group.response.rect.contains(p))){drop_target=Some(k);ui.painter().rect_stroke(group.response.rect,3.,egui::Stroke::new(2.,Color32::LIGHT_BLUE),egui::StrokeKind::Inside);}});}
 });j=e;}
 });i=end;}
 if ui.input(|i|i.pointer.any_released()){if let (Some(a),Some(b))=(drag,drop_target){movement=Some((a,b));}drag=None;}if let Some(k)=remove{s.cues.remove(k);changed=true}if let Some((a,b))=movement{if remove.is_none(){changed|=move_cue(s,a,b);}}if changed{s.cues.sort_by_key(|c|(c.act,c.scene));}
 });
 self.drag=drag;if changed&&original!=r.show{let h=self.prefs.histories.entry(record_id).or_default();h.undo.push(original);if h.undo.len()>30{h.undo.remove(0);}h.redo.clear();self.dirty=true;self.save_prefs();}
 }else{ui.label("Create a show or upload an existing iPad show from Companion.");}
 });
 if self.discard.is_some(){egui::Window::new("Unsaved changes").collapsible(false).show(ctx,|ui|{ui.label("Discard this unpublished draft?");if ui.button("Discard").clicked(){let next=self.discard.take().flatten();self.dirty=false;self.select(next)}if ui.button("Cancel").clicked(){self.discard=None}});}
 }
}
fn main()->eframe::Result<()>{
 let path=dirs::home_dir().unwrap_or_else(||PathBuf::from(".")).join(".cuesheet").join("library.json");
 let (data,status)=match load(&path){Ok(d)=>(d,String::new()),Err(e)=>{return eframe::run_native("CueSheet error",eframe::NativeOptions::default(),Box::new(move |_|Ok(Box::new(ErrorApp(e)))))}};
 let data=Arc::new(Mutex::new(data));let status=start_server(data.clone(),path.clone(),PORT).err().unwrap_or(status);
 let prefs_path=path.with_file_name("preferences.json");let prefs=std::fs::read(&prefs_path).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();let app=App{data,path,draft:None,dirty:false,status,ip:local_ip().map(|i|i.to_string()).unwrap_or_default(),port:PORT,search:String::new(),discard:None,prefs,prefs_path,drag:None,show_mode:false,sort:0,year:String::new(),kind:String::new()};
 eframe::run_native("CueSheet Companion",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1150.,800.]),..Default::default()},Box::new(move |_|Ok(Box::new(app))))
}
struct ErrorApp(String);
impl eframe::App for ErrorApp{fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){egui::CentralPanel::default().show(ctx,|ui|{ui.heading("Cannot open library");ui.label(&self.0);ui.label("Original library was not overwritten.");});}}
