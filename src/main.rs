#![cfg_attr(target_os="windows",windows_subsystem="windows")]
use cuesheet_companion::*;
use eframe::egui::{self, Color32};
use egui_phosphor::regular as icons;
fn icon_text(icon:&str,label:&str)->String{format!("{icon}  {label}")}
fn install_icons(ctx:&egui::Context){let mut fonts=egui::FontDefinitions::default();egui_phosphor::add_to_fonts(&mut fonts,egui_phosphor::Variant::Regular);ctx.set_fonts(fonts);}
use std::{path::PathBuf,sync::{Arc,Mutex},collections::BTreeMap};
use serde::{Serialize,Deserialize};
#[derive(Clone,Default,Serialize,Deserialize)]struct EditHistory{undo:Vec<Show>,redo:Vec<Show>}
#[derive(Default,Serialize,Deserialize)]struct Preferences{#[serde(default)] dark:Option<bool>,#[serde(default)] progress:BTreeMap<String,usize>,#[serde(default)] operators:BTreeMap<String,u32>,#[serde(default)] hide_others:BTreeMap<String,bool>,#[serde(default)] histories:BTreeMap<String,EditHistory>,#[serde(default)] breaks:BTreeMap<String,usize>}

struct App{data:Arc<Mutex<Library>>,path:PathBuf,draft:Option<Record>,dirty:bool,status:String,ip:String,port:u16,search:String,discard:Option<Option<Record>>,prefs:Preferences,prefs_path:PathBuf,drag:Option<usize>,show_mode:bool,sort:usize,year:String,kind:String,selected:Option<usize>,details:bool,pair_open:bool,filters:bool,network_error:Option<String>,scene_act:u32,scene_code:String,scene_label:String,scene_choice:Option<SceneSection>}
impl App{
 fn save_prefs(&self){if let Ok(bytes)=serde_json::to_vec(&self.prefs){if bytes.len()<=6*1024*1024{let _=std::fs::write(&self.prefs_path,bytes);}}}
 fn history_step(&mut self,redo:bool){if let Some(r)=&mut self.draft{let h=self.prefs.histories.entry(r.id.clone()).or_default();let (from,to)=if redo{(&mut h.redo,&mut h.undo)}else{(&mut h.undo,&mut h.redo)};if let Some(s)=from.pop(){to.push(r.show.clone());r.show=s;self.selected=self.selected.filter(|i|*i<r.show.cues.len());self.prefs.breaks.remove(&r.id);self.dirty=true;self.save_prefs();}}}
 fn show_screen(&mut self,ctx:&egui::Context){
 let Some(r)=self.draft.as_ref() else{self.show_mode=false;return};let s=&r.show;let id=r.id.clone();let mut p=(*self.prefs.progress.get(&id).unwrap_or(&0)).min(s.cues.len());let mut operator=(*self.prefs.operators.get(&id).unwrap_or(&1)).clamp(1,s.quantity.max(1));let mut hide=*self.prefs.hide_others.get(&id).unwrap_or(&false);let mut pause=self.prefs.breaks.get(&id).is_some_and(|v|*v==p)&&act_break(&s.cues,p);let before=(p,operator,hide,pause);
 egui::CentralPanel::default().show(ctx,|ui|{ui.horizontal(|ui|{if ui.button(icon_text(icons::ARROW_LEFT,"Back to editor")).clicked(){self.show_mode=false}ui.heading(&s.name);if ui.button(icon_text(icons::ARROW_COUNTER_CLOCKWISE,"Restart")).clicked(){p=0;pause=false}egui::ComboBox::from_id_salt("operator").selected_text(format!("{} {operator}",s.position_type)).show_ui(ui,|ui|{for i in 1..=s.quantity{ui.selectable_value(&mut operator,i,format!("{} {i}",s.position_type));}});ui.checkbox(&mut hide,"Hide others");});
 if pause||p==s.cues.len(){
 ui.add_space((ui.available_height()*0.25).max(20.));ui.vertical_centered(|ui|{
 ui.label(egui::RichText::new(if pause{format!("END OF ACT {}",s.cues[p].act)}else{"SHOW COMPLETE".into()}).size(42.).strong());
 ui.add_space(15.);ui.heading(if pause{format!("Act {} is complete. Continue when ready.",s.cues[p].act)}else{"All cues completed.".into()});
 ui.add_space(25.);if ui.button(icon_text(icons::ARROW_LEFT,"Previous cue")).clicked(){step_back(&s.cues,&mut p,&mut pause);}
 if pause&&primary(ui,&icon_text(icons::PLAY,&format!("Start Act {}",s.cues[p+1].act))).clicked(){step_next(&s.cues,&mut p,&mut pause);}
 });return;
 }
 if p<s.cues.len(){let c=&s.cues[p];ui.heading(format!("Cue {} of {} · {}",p+1,s.cues.len(),scene_title(s,c.act,c.scene)));ui.label("SHARED TRIGGER / STANDBY");ui.heading(&c.trigger);ui.separator();
 egui::ScrollArea::vertical().max_height((ui.available_height()-160.).max(80.)).show(ui,|ui|{ui.columns(if hide||s.quantity==1{1}else{2},|cols|{cols[0].heading(format!("YOUR {} {operator}",s.position_type));if let Some(v)=c.positions.get(&operator.to_string()){cols[0].heading(&v.action);cols[0].label(&v.notes);}else{cols[0].label("No new action");}if cols.len()>1{for i in 1..=s.quantity{if i==operator{continue}cols[1].strong(format!("{} {i}",s.position_type));if let Some(v)=c.positions.get(&i.to_string()){cols[1].heading(&v.action);cols[1].label(&v.notes);}else{cols[1].label("No new action");}cols[1].separator();}}});});
 ui.separator();if act_break(&s.cues,p){ui.strong("UP NEXT · END OF ACT");}else if let Some(next)=s.cues.get(p+1){ui.strong(format!("UP NEXT · Cue {} · {}",p+2,scene_title(s,next.act,next.scene)));ui.columns(if hide||s.quantity==1{2}else{3},|cols|{cols[0].label("Trigger");cols[0].strong(&next.trigger);cols[1].label(format!("{} {operator}",s.position_type));cols[1].strong(next.positions.get(&operator.to_string()).map(|v|v.action.as_str()).unwrap_or("No new action"));if cols.len()>2{for i in 1..=s.quantity{if i!=operator{cols[2].label(format!("{} {i}",s.position_type));cols[2].strong(next.positions.get(&i.to_string()).map(|v|v.action.as_str()).unwrap_or("No new action"));}}}});}else{ui.label("UP NEXT · End of show");}
 }else{ui.heading("Show complete");}
 ui.horizontal(|ui|{if ui.add_enabled(p>0,egui::Button::new(icon_text(icons::ARROW_LEFT,"Previous"))).clicked(){step_back(&s.cues,&mut p,&mut pause)}if ui.add_enabled(p<s.cues.len(),egui::Button::new(icon_text(icons::ARROW_RIGHT,"GO / Next"))).clicked(){step_next(&s.cues,&mut p,&mut pause)}ui.label("Left / right arrow keys also work.");});
 if !pause&&ctx.input(|i|i.key_pressed(egui::Key::ArrowLeft)){step_back(&s.cues,&mut p,&mut pause)}if !pause&&ctx.input(|i|i.key_pressed(egui::Key::ArrowRight)){step_next(&s.cues,&mut p,&mut pause)}
 });
 if before!=(p,operator,hide,pause){if pause{self.prefs.breaks.insert(id.clone(),p);}else{self.prefs.breaks.remove(&id);}self.prefs.progress.insert(id.clone(),p);self.prefs.operators.insert(id.clone(),operator);self.prefs.hide_others.insert(id,hide);self.save_prefs();}
 }
 fn select(&mut self,r:Option<Record>){if self.dirty{self.discard=Some(r)}else{if let Some(next)=&r{if self.draft.as_ref().is_none_or(|old|old.id!=next.id||old.revision!=next.revision){self.prefs.histories.remove(&next.id);}}self.selected=r.as_ref().and_then(|x|(!x.show.cues.is_empty()).then_some(0));self.details=r.as_ref().is_some_and(|x|x.show.cues.is_empty());self.scene_choice=None;self.draft=r;self.status.clear();self.drag=None;}}
 fn publish(&mut self){if let Some(r)=&mut self.draft{r.show.cues.sort_by_key(|c|(c.act,c.scene));let mut data=self.data.lock().unwrap();let server_id=data.server_id.clone();match publish(&mut data,&self.path,Publish{id:r.id.clone(),expected_revision:r.revision,server_id,show:r.show.clone()}){Ok(next)=>{self.status=format!("Published revision {}. Ready to download on iPad.",next.revision);*r=next;self.dirty=false},Err((_,e))=>self.status=e}}}
}

fn primary(ui:&mut egui::Ui,label:&str)->egui::Response{
 ui.add(egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong()).fill(Color32::from_rgb(34,110,119)).min_size(egui::vec2(90.,30.)))
}
fn field(ui:&mut egui::Ui,label:&str,value:&mut String,multi:bool)->bool{
 ui.strong(label);let edit=if multi{egui::TextEdit::multiline(value).desired_rows(3)}else{egui::TextEdit::singleline(value)};ui.add(edit.desired_width(f32::INFINITY)).changed()
}
fn sections(s:&Show)->Vec<(u32,SceneId)>{scene_plan(s).into_iter().map(|p|(p.act,p.scene)).collect()}
fn summary(c:&Cue,quantity:u32)->String{let v:Vec<_>=(1..=quantity.min(3)).filter_map(|i|c.positions.get(&i.to_string()).filter(|p|!p.action.is_empty()).map(|p|format!("{i}: {}",p.action))).collect();if v.is_empty(){"No action recorded".into()}else{v.join(" · ")}}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 ctx.request_repaint_after(std::time::Duration::from_secs(2));let dark=self.prefs.dark.unwrap_or(true);let mut vis=if dark{egui::Visuals::dark()}else{egui::Visuals::light()};vis.selection.bg_fill=if dark{Color32::from_rgb(35,77,82)}else{Color32::from_rgb(209,235,234)};ctx.set_visuals(vis);ctx.style_mut(|s|{s.spacing.item_spacing=egui::vec2(8.,8.);s.spacing.button_padding=egui::vec2(9.,5.);});
 if self.show_mode{self.show_screen(ctx);return;}
 egui::TopBottomPanel::top("header").show(ctx,|ui|{ui.horizontal(|ui|{ui.heading("CueSheet");ui.label(egui::RichText::new("Companion").weak());ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.button(icon_text(icons::QR_CODE,"Pair iPad")).clicked(){self.pair_open=true}if ui.button(if dark{icon_text(icons::SUN,"Light mode")}else{icon_text(icons::MOON,"Dark mode")}).clicked(){self.prefs.dark=Some(!dark);self.save_prefs()}ui.label(if self.network_error.is_some(){icon_text(icons::WARNING,"Sharing unavailable")}else{icon_text(icons::WIFI_HIGH,"Local sharing on")});});});});
 egui::TopBottomPanel::bottom("status").show(ctx,|ui|{ui.horizontal(|ui|{ui.label(if self.dirty{"Unsaved draft"}else{"Saved library"});if let Some(r)=&self.draft{ui.separator();ui.label(if r.revision==0{"Not published".into()}else{format!("Revision {}",r.revision)});}if !self.status.is_empty(){ui.separator();ui.label(&self.status);}});});
 egui::SidePanel::left("library").resizable(true).default_width(230.).min_width(180.).max_width(330.).show(ctx,|ui|{
 ui.heading(icon_text(icons::FOLDERS,"Shows"));if primary(ui,&icon_text(icons::PLUS,"New show")).clicked(){self.select(Some(Record{id:id(),revision:0,show:Show{created_at:Some(now()),act_count:Some(2),..Default::default()}}))}
 ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search shows").desired_width(f32::INFINITY));
 if ui.button(icon_text(icons::FUNNEL,if self.filters{"Hide filters"}else{"Filter / sort"})).clicked(){self.filters=!self.filters}
 if self.filters{field(ui,"Year",&mut self.year,false);field(ui,"Show type",&mut self.kind,false);egui::ComboBox::from_id_salt("sort").selected_text(["Name A–Z","Newest created","Oldest created","Year","Show type"][self.sort]).show_ui(ui,|ui|{for (i,label) in ["Name A–Z","Newest created","Oldest created","Year","Show type"].iter().enumerate(){ui.selectable_value(&mut self.sort,i,*label);}});if ui.button(icon_text(icons::X,"Clear filters")).clicked(){self.year.clear();self.kind.clear();}}
 ui.separator();let mut shows=self.data.lock().unwrap().shows.clone();shows.retain(|r|(self.year.is_empty()||r.show.show_year.contains(&self.year))&&(self.kind.is_empty()||r.show.show_type.to_lowercase().contains(&self.kind.to_lowercase()))&&format!("{} {} {}",r.show.name,r.show.show_year,r.show.show_type).to_lowercase().contains(&self.search.to_lowercase()));match self.sort{1=>shows.sort_by_key(|r|std::cmp::Reverse(r.show.created_at)),2=>shows.sort_by_key(|r|(r.show.created_at.is_none(),r.show.created_at)),3=>shows.sort_by_key(|r|std::cmp::Reverse(r.show.show_year.clone())),4=>shows.sort_by_key(|r|r.show.show_type.to_lowercase()),_=>shows.sort_by_key(|r|r.show.name.to_lowercase())}
 egui::ScrollArea::vertical().id_salt("library_scroll").show(ui,|ui|{if let Some(r)=&self.draft{if r.revision==0{ui.strong(if r.show.name.is_empty(){"New show (draft)".into()}else{format!("{} (draft)",r.show.name)});}}
 if shows.is_empty(){ui.label("Create a show or send one from your iPad.");}for r in shows{let chosen=self.draft.as_ref().is_some_and(|x|x.id==r.id);if ui.add(egui::Button::new(format!("{}\n{} cues · {}",r.show.name,r.show.cues.len(),r.show.show_year)).selected(chosen).min_size(egui::vec2(ui.available_width(),44.))).clicked()&&!chosen{self.select(Some(r));}}});
 });
 egui::CentralPanel::default().show(ctx,|ui|{
 if self.draft.is_none(){ui.vertical_centered(|ui|{ui.add_space(80.);ui.heading("Your cue sheets");ui.label("Choose a show on the left, or create a new one.");if primary(ui,&icon_text(icons::PLUS,"Create show")).clicked(){self.select(Some(Record{id:id(),revision:0,show:Show{created_at:Some(now()),act_count:Some(2),..Default::default()}}))}});return;}
 let title=self.draft.as_ref().unwrap().show.name.clone();ui.heading(if title.is_empty(){"New show"}else{&title});
 ui.horizontal_wrapped(|ui|{
 if primary(ui,&icon_text(icons::FLOPPY_DISK,"Save & publish")).clicked(){self.publish()}
 if ui.button(icon_text(icons::PLAY,"Show mode")).clicked()&&self.draft.as_ref().is_some_and(|r|!r.show.cues.is_empty()){self.show_mode=true}
 if ui.button(icon_text(icons::GEAR,if self.details{"Hide show settings"}else{"Show settings"})).clicked(){self.details=!self.details;}
 let h=self.draft.as_ref().and_then(|r|self.prefs.histories.get(&r.id));let (undo,redo)=h.map(|x|(!x.undo.is_empty(),!x.redo.is_empty())).unwrap_or((false,false));
 if ui.add_enabled(undo,egui::Button::new(icon_text(icons::ARROW_U_UP_LEFT,"Undo"))).clicked(){self.history_step(false)}if ui.add_enabled(redo,egui::Button::new(icon_text(icons::ARROW_U_UP_RIGHT,"Redo"))).clicked(){self.history_step(true)}
 ui.menu_button(icon_text(icons::DOTS_THREE,"More"),|ui|{if ui.button(icon_text(icons::ARROWS_CLOCKWISE,"Reload latest")).clicked(){let latest=self.draft.as_ref().and_then(|r|self.data.lock().unwrap().shows.iter().find(|x|x.id==r.id).cloned());if latest.is_some(){self.select(latest)}ui.close_menu();}if ui.button(icon_text(icons::COPY,"Duplicate show")).clicked(){if let Some(r)=&self.draft{let mut copy=r.clone();copy.id=id();copy.revision=0;copy.show.name.push_str(" (copy)");self.select(Some(copy));}ui.close_menu();}});
 });
 ui.separator();
 let r=self.draft.as_mut().unwrap();let original=r.show.clone();let s=&mut r.show;let mut changed=false;let mut selected=self.selected;let mut drag=self.drag;let mut drop_target=None;let mut movement=None;let mut move_section=None;let mut delete=None;
 if self.details{egui::Frame::group(ui.style()).show(ui,|ui|{
 ui.columns(2,|cols|{changed|=field(&mut cols[0],"Show name",&mut s.name,false);changed|=field(&mut cols[1],"Show type",&mut s.show_type,false);changed|=field(&mut cols[0],"Show year",&mut s.show_year,false);changed|=field(&mut cols[1],"Position type",&mut s.position_type,false);});
 ui.horizontal(|ui|{ui.label("Number of positions");changed|=ui.add(egui::DragValue::new(&mut s.quantity).range(0..=24)).changed();if ui.button(icon_text(icons::CHECK,"Done")).clicked(){self.details=false;}});
 });}
 ui.collapsing("Manage acts & scenes",|ui|{
  let mut count=act_count(s);let minimum=required_acts(s);
  ui.horizontal(|ui|{ui.label("Number of acts");if ui.add(egui::DragValue::new(&mut count).range(minimum..=999)).changed(){s.act_count=Some(count);changed=true;}});
  self.scene_act=self.scene_act.clamp(1,count);
  ui.horizontal(|ui|{egui::ComboBox::from_id_salt("plan_act").selected_text(format!("Act {}",self.scene_act)).show_ui(ui,|ui|{for act in 1..=count{ui.selectable_value(&mut self.scene_act,act,format!("Act {act}"));}});ui.add(egui::TextEdit::singleline(&mut self.scene_code).hint_text("Scene e.g. 7A").desired_width(100.));ui.add(egui::TextEdit::singleline(&mut self.scene_label).hint_text("Optional name").desired_width(160.));if ui.button(icon_text(icons::PLUS,"Add scene")).clicked(){
   if let Some(scene)=SceneId::parse(&self.scene_code){let section=SceneSection{act:self.scene_act,scene};let mut plan=scene_plan(s);if plan.contains(&section){self.status="Scene already exists".into();}else if plan.len()>=5000||self.scene_label.chars().count()>512{self.status="Scene limit or name length exceeded".into();}else{plan.push(section);plan.sort();s.scene_plan=Some(plan);if !self.scene_label.trim().is_empty(){s.scene_names.get_or_insert_with(BTreeMap::new).insert(format!("{}/{}",section.act,section.scene),self.scene_label.trim().into());}self.scene_choice=Some(section);self.scene_code.clear();self.scene_label.clear();changed=true;}}else{self.status="Use 1–16 letters/digits; numeric-only scenes 1–999".into();}
  }});
  let mut remove=None;egui::ScrollArea::vertical().id_salt("scene_plan").max_height(160.).show(ui,|ui|{for section in scene_plan(s).into_iter().filter(|p|p.act==self.scene_act){ui.push_id((section.act,section.scene),|ui|{ui.horizontal(|ui|{let count=s.cues.iter().filter(|c|c.act==section.act&&c.scene==section.scene).count();ui.label(format!("Act {} · Scene {} ({count} cues)",section.act,section.scene));let key=format!("{}/{}",section.act,section.scene);let mut name=s.scene_names.as_ref().and_then(|m|m.get(&key)).cloned().unwrap_or_default();if ui.add(egui::TextEdit::singleline(&mut name).hint_text("Scene name").desired_width(130.)).changed(){let names=s.scene_names.get_or_insert_with(BTreeMap::new);if name.trim().is_empty(){names.remove(&key);}else{names.insert(key,name);}changed=true;}if ui.add_enabled(count==0,egui::Button::new(icon_text(icons::TRASH,"Remove"))).clicked(){remove=Some(section);}});});}});
  if let Some(section)=remove{let mut plan=scene_plan(s);plan.retain(|p|*p!=section);s.scene_plan=Some(plan);if let Some(names)=&mut s.scene_names{names.remove(&format!("{}/{}",section.act,section.scene));}if self.scene_choice==Some(section){self.scene_choice=None;}changed=true;}
 });
 let plan=scene_plan(s);if !plan.is_empty()&&self.scene_choice.is_none_or(|p|!plan.contains(&p)){self.scene_choice=selected.and_then(|i|s.cues.get(i)).map(|c|SceneSection{act:c.act,scene:c.scene}).or_else(||plan.first().copied());}
 ui.horizontal(|ui|{egui::ComboBox::from_id_salt("new_cue_scene").selected_text(self.scene_choice.map(|p|scene_title(s,p.act,p.scene)).unwrap_or_else(||"Create a scene first".into())).show_ui(ui,|ui|{for section in &plan{ui.selectable_value(&mut self.scene_choice,Some(*section),scene_title(s,section.act,section.scene));}});if ui.add_enabled(s.quantity>0&&!s.position_type.trim().is_empty()&&self.scene_choice.is_some(),egui::Button::new(icon_text(icons::PLUS,"Cue"))).clicked(){if let Some(p)=self.scene_choice{add_cue(s,p.act,p.scene);selected=s.cues.iter().rposition(|c|(c.act,c.scene)==(p.act,p.scene));changed=true;}}});
 let all_sections=sections(s);let n=s.cues.len();let panel_height=ui.available_height().max(100.);
 ui.columns(2,|cols|{
 cols[0].heading(icon_text(icons::LIST_BULLETS,"Cues"));cols[0].label("Drag a handle to move a cue.");
 egui::ScrollArea::vertical().id_salt("cue_tree").max_height(panel_height-55.).show(&mut cols[0],|ui|{
 let mut i=0;while i<n{let act=s.cues[i].act;let mut end=i+1;while end<n&&s.cues[end].act==act{end+=1}
 egui::CollapsingHeader::new(format!("Act {act}")).id_salt((&r.id,"act",act)).default_open(true).show(ui,|ui|{
 let mut j=i;while j<end{let scene=s.cues[j].scene;let mut e=j+1;while e<end&&s.cues[e].scene==scene{e+=1}let key=format!("{act}/{scene}");let label=s.scene_names.as_ref().and_then(|m|m.get(&key)).cloned().unwrap_or_default();
 egui::CollapsingHeader::new(if label.is_empty(){format!("Scene {scene}")}else{format!("Scene {scene} · {label}")}).id_salt((&r.id,"scene",act,scene)).default_open(true).show(ui,|ui|{
 for k in j..e{let row=ui.horizontal(|ui|{let handle=ui.add(egui::Label::new(egui::RichText::new(icons::DOTS_SIX_VERTICAL).size(20.)).sense(egui::Sense::drag()));let handle=handle.on_hover_text("Drag to move cue");if handle.drag_started(){drag=Some(k);}let c=&s.cues[k];let text=format!("Cue {} · {}\n{}",k+1,if c.trigger.is_empty(){"No trigger"}else{&c.trigger},summary(c,s.quantity));if ui.add(egui::Button::new(text).selected(selected==Some(k)).wrap().min_size(egui::vec2(ui.available_width(),42.))).clicked(){selected=Some(k);}});if drag.is_some()&&ui.input(|i|i.pointer.hover_pos().is_some_and(|p|row.response.rect.contains(p))){drop_target=Some(k);ui.painter().rect_stroke(row.response.rect,3.,egui::Stroke::new(2.,Color32::LIGHT_BLUE),egui::StrokeKind::Inside);}}
 });j=e;}
 });i=end;}
 });
 cols[1].heading(icon_text(icons::NOTE_PENCIL,"Cue details"));
 egui::ScrollArea::vertical().id_salt("cue_inspector").max_height(panel_height-35.).show(&mut cols[1],|ui|{
 if let Some(k)=selected.filter(|k|*k<s.cues.len()){
 let (a,b)=(s.cues[k].act,s.cues[k].scene);ui.strong(format!("Cue {} · {}",k+1,scene_title(s,a,b)));
 ui.horizontal_wrapped(|ui|{if ui.add_enabled(k>0,egui::Button::new(icon_text(icons::ARROW_UP,"Move up"))).clicked(){movement=Some((k,k-1));}if ui.add_enabled(k+1<n,egui::Button::new(icon_text(icons::ARROW_DOWN,"Move down"))).clicked(){movement=Some((k,k+1));}ui.menu_button(icon_text(icons::FOLDER_OPEN,"Move to scene"),|ui|{for &(x,y) in &all_sections{if (x,y)==(a,b){continue}if ui.button(scene_title(s,x,y)).clicked(){move_section=Some((k,x,y));ui.close_menu();}}});if ui.button(icon_text(icons::TRASH,"Delete cue")).clicked(){delete=Some(k)}});
 let key=format!("{a}/{b}");let mut name=s.scene_names.as_ref().and_then(|m|m.get(&key)).cloned().unwrap_or_default();if field(ui,"Scene label",&mut name,false){let names=s.scene_names.get_or_insert_with(BTreeMap::new);if name.trim().is_empty(){names.remove(&key);}else{names.insert(key,name);}changed=true;}
 ui.separator();let c=&mut s.cues[k];changed|=field(ui,"Shared trigger / standby",&mut c.trigger,true);
 for p in 1..=s.quantity{ui.separator();ui.heading(format!("{} {p}",s.position_type));let key=p.to_string();let mut v=c.positions.get(&key).cloned().unwrap_or_default();let edit=field(ui,"Action",&mut v.action,false)|field(ui,"Notes",&mut v.notes,true);if edit{c.positions.insert(key,v);changed=true;}}
 }else{ui.label("Select a cue on the left to edit it.");}
 });
 });
 if ui.input(|i|i.pointer.any_released()){if let (Some(a),Some(b))=(drag,drop_target){movement=Some((a,b));}drag=None;}
 if let Some(k)=delete{retain_plan(s);s.cues.remove(k);selected=if s.cues.is_empty(){None}else{Some(k.min(s.cues.len()-1))};changed=true;}
 else if let Some((k,a,b))=move_section{retain_plan(s);let mut cue=s.cues.remove(k);cue.act=a;cue.scene=b;let dest=s.cues.partition_point(|c|(c.act,c.scene)<=(a,b));s.cues.insert(dest,cue);selected=Some(dest);changed=true;}
 else if let Some((a,b))=movement{retain_plan(s);if move_cue(s,a,b){selected=Some(b);changed=true;}}
 self.selected=selected;self.drag=drag;
 if changed&&original!=r.show{if original.cues!=r.show.cues{self.prefs.breaks.remove(&r.id);}let h=self.prefs.histories.entry(r.id.clone()).or_default();h.undo.push(original);if h.undo.len()>30{h.undo.remove(0);}h.redo.clear();self.dirty=true;self.save_prefs();}
 });
 if self.pair_open{let mut open=true;egui::Window::new("Pair iPad").open(&mut open).collapsible(false).resizable(false).show(ctx,|ui|{
 if let Some(err)=&self.network_error{ui.label(format!("Sharing unavailable: {err}"));return;}
 ui.label("1. Connect both devices to the same trusted Wi-Fi.");ui.label("2. Open CueSheet → Companion → Scan QR code.");
 let key=self.data.lock().unwrap().key.clone();if let Some(code)=self.ip.parse().ok().and_then(|ip|pairing_code(ip,self.port,&key)){
 if let Ok(qr)=qrcode::QrCode::new(code.as_bytes()){let n=qr.width();let modules=qr.to_colors();let (rect,_)=ui.allocate_exact_size(egui::vec2(220.,220.),egui::Sense::hover());ui.painter().rect_filled(rect,0.,Color32::WHITE);let step=rect.width()/(n+8) as f32;for y in 0..n{for x in 0..n{if modules[y*n+x]==qrcode::Color::Dark{let p=rect.min+egui::vec2((x+4) as f32*step,(y+4) as f32*step);ui.painter().rect_filled(egui::Rect::from_min_size(p,egui::vec2(step,step)),0.,Color32::BLACK);}}}}
 if ui.button(icon_text(icons::COPY,"Copy pairing code")).clicked(){ctx.copy_text(code.clone());}ui.label(code);
 }else{ui.label("Enter your laptop's private IPv4 address below.");}
 ui.collapsing(icon_text(icons::GEAR,"Advanced network settings"),|ui|{field(ui,"Laptop address",&mut self.ip,false);if ui.button(icon_text(icons::WIFI_HIGH,"Detect address")).clicked(){self.ip=local_ip().map(|i|i.to_string()).unwrap_or_default();}});
 ui.label("Local HTTP · trusted Wi-Fi only.");ui.collapsing(icon_text(icons::QUESTION,"Cannot connect?"),|ui|{ui.label(format!("The iPad must reach this laptop at {}:{}.",self.ip,self.port));ui.label("Work or guest Wi-Fi may isolate connected devices. Check the laptop firewall and ask IT whether local TCP connections are permitted. A trusted phone hotspot may work instead.");ui.label("If you changed Wi-Fi, detect the new address and scan the new QR code.");});
 });self.pair_open=open;}
 if self.discard.is_some(){egui::Window::new("Unsaved changes").collapsible(false).show(ctx,|ui|{ui.label("Discard this unpublished draft?");if ui.button(icon_text(icons::TRASH,"Discard")).clicked(){let next=self.discard.take().flatten();self.dirty=false;self.select(next)}if ui.button(icon_text(icons::X,"Cancel")).clicked(){self.discard=None}});}
 }
}
fn main()->eframe::Result<()>{
 let path=dirs::home_dir().unwrap_or_else(||PathBuf::from(".")).join(".cuesheet").join("library.json");
 let (data,status)=match load(&path){Ok(d)=>(d,String::new()),Err(e)=>{return eframe::run_native("CueSheet error",eframe::NativeOptions::default(),Box::new(move |_|Ok(Box::new(ErrorApp(e)))))}};
 let data=Arc::new(Mutex::new(data));let network_error=start_server(data.clone(),path.clone(),PORT).err();let status=network_error.clone().unwrap_or(status);
 let prefs_path=path.with_file_name("preferences.json");let prefs=std::fs::read(&prefs_path).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();let app=App{data,path,draft:None,dirty:false,status,ip:local_ip().map(|i|i.to_string()).unwrap_or_default(),port:PORT,search:String::new(),discard:None,prefs,prefs_path,drag:None,show_mode:false,sort:0,year:String::new(),kind:String::new(),selected:None,details:false,pair_open:false,filters:false,network_error,scene_act:1,scene_code:String::new(),scene_label:String::new(),scene_choice:None};
 eframe::run_native("CueSheet Companion",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1150.,800.]),..Default::default()},Box::new(move |cc|{install_icons(&cc.egui_ctx);Ok(Box::new(app))}))
}
struct ErrorApp(String);
impl eframe::App for ErrorApp{fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){egui::CentralPanel::default().show(ctx,|ui|{ui.heading("Cannot open library");ui.label(&self.0);ui.label("Original library was not overwritten.");});}}
