#![cfg_attr(target_os="windows",windows_subsystem="windows")]
use cuesheet_companion::*;
use eframe::egui::{self, Color32};
mod ui_theme;
use ui_theme as theme;
use egui_phosphor::regular as icons;
fn icon_text(icon:&str,label:&str)->String{format!("{icon}  {label}")}
fn install_icons(ctx:&egui::Context){let mut fonts=egui::FontDefinitions::default();egui_phosphor::add_to_fonts(&mut fonts,egui_phosphor::Variant::Regular);ctx.set_fonts(fonts);}
use std::{path::PathBuf,sync::{Arc,Mutex},collections::BTreeMap};
use serde::{Serialize,Deserialize};
#[derive(Clone,Default,Serialize,Deserialize)]struct EditHistory{undo:Vec<Show>,redo:Vec<Show>}
#[derive(Default,Serialize,Deserialize)]struct Preferences{#[serde(default)] dark:Option<bool>,#[serde(default)] progress:BTreeMap<String,usize>,#[serde(default)] operators:BTreeMap<String,u32>,#[serde(default)] hide_others:BTreeMap<String,bool>,#[serde(default)] histories:BTreeMap<String,EditHistory>,#[serde(default)] breaks:BTreeMap<String,usize>}

#[derive(Clone,Serialize,Deserialize)]struct PendingDraft{record:Record,base:Option<Show>}
struct PendingConflict{record:Record,conflicts:Vec<Conflict>,choices:BTreeMap<String,String>}
struct App{data:Arc<Mutex<Library>>,path:PathBuf,draft:Option<Record>,base:Option<Show>,conflict:Option<PendingConflict>,sync_due:Option<std::time::Instant>,dirty:bool,status:String,ip:String,port:u16,search:String,discard:Option<Option<Record>>,prefs:Preferences,prefs_path:PathBuf,drag:Option<usize>,show_mode:bool,sort:usize,year:String,kind:String,selected:Option<usize>,details:bool,planning:bool,folded_acts:std::collections::HashSet<u32>,folded_scenes:std::collections::BTreeSet<SceneSection>,pair_open:bool,filters:bool,network_error:Option<String>,scene_act:u32,scene_code:String,scene_label:String,scene_choice:Option<SceneSection>,crew_specs:BTreeMap<String,String>}
impl App{
 fn save_prefs(&self){if let Ok(bytes)=serde_json::to_vec(&self.prefs){if bytes.len()<=6*1024*1024{let _=std::fs::write(&self.prefs_path,bytes);}}}
 fn history_step(&mut self,redo:bool){if let Some(r)=&mut self.draft{let h=self.prefs.histories.entry(r.id.clone()).or_default();let (from,to)=if redo{(&mut h.redo,&mut h.undo)}else{(&mut h.undo,&mut h.redo)};if let Some(s)=from.pop(){to.push(r.show.clone());r.show=s;self.selected=self.selected.filter(|i|*i<r.show.cues.len());self.prefs.breaks.remove(&r.id);self.dirty=true;self.sync_due=Some(std::time::Instant::now()+std::time::Duration::from_millis(600));self.save_prefs();}}self.persist_draft();}
 fn show_screen(&mut self,ctx:&egui::Context){
 let Some(r)=self.draft.as_ref() else{self.show_mode=false;return};let s=&r.show;let id=r.id.clone();let mut p=(*self.prefs.progress.get(&id).unwrap_or(&0)).min(s.cues.len());let mut operator=(*self.prefs.operators.get(&id).unwrap_or(&1)).clamp(1,s.quantity.max(1));let mut hide=crew_mode(s)||*self.prefs.hide_others.get(&id).unwrap_or(&false);let mut pause=self.prefs.breaks.get(&id).is_some_and(|v|*v==p)&&act_break(&s.cues,p);let before=(p,operator,hide,pause);
 let colors=theme::palette(self.prefs.dark.unwrap_or(true));egui::CentralPanel::default().frame(theme::panel(colors)).show(ctx,|ui|{ui.horizontal_wrapped(|ui|{if ui.button(icon_text(icons::ARROW_LEFT,"Back to editor")).clicked(){self.show_mode=false}ui.heading(&s.name);if ui.button(icon_text(icons::ARROW_COUNTER_CLOCKWISE,"Restart")).clicked(){p=0;pause=false}egui::ComboBox::from_id_salt("operator").selected_text(crew_name(s,operator)).show_ui(ui,|ui|{for i in 1..=s.quantity{ui.selectable_value(&mut operator,i,crew_name(s,i));}});if !crew_mode(s){ui.checkbox(&mut hide,"Hide others");}else{hide=true;}});let filtered=hide||crew_mode(s);if operator!=before.1{pause=false;}if filtered{role_normalize(s,operator,&mut p,&mut pause);}
 if pause||p==s.cues.len(){
 ui.add_space((ui.available_height()*0.25).max(20.));ui.vertical_centered(|ui|{
 ui.label(egui::RichText::new(if pause{format!("END OF ACT {}",s.cues[p].act)}else{"SHOW COMPLETE".into()}).size(42.).strong().color(colors.accent));
 ui.add_space(15.);ui.heading(if pause{format!("Act {} is complete. Continue when ready.",s.cues[p].act)}else{"All cues completed.".into()});
 ui.add_space(25.);if ui.button(icon_text(icons::ARROW_LEFT,"Previous cue")).clicked(){role_step(s,operator,&mut p,&mut pause,false,filtered);}
 if pause&&primary(ui,&icon_text(icons::PLAY,&format!("Start Act {}",s.cues[p+1].act))).clicked(){role_step(s,operator,&mut p,&mut pause,true,filtered);}
 });return;
 }
 if p<s.cues.len(){let c=&s.cues[p];ui.vertical_centered(|ui|{ui.label(egui::RichText::new(scene_title(s,c.act,c.scene)).color(colors.muted));ui.label(egui::RichText::new(format!("CUE {} OF {}",p+1,s.cues.len())).size(26.).strong().color(colors.accent));});theme::surface(colors).show(ui,|ui|{ui.set_width(ui.available_width());ui.horizontal(|ui|{ui.vertical(|ui|{ui.set_max_width((ui.available_width()-if c.entrance.is_some(){236.}else{0.}).max(100.));theme::section_title(ui,"SHARED TRIGGER / STANDBY");ui.heading(&c.trigger);});if c.entrance.is_some(){theme::entrance_map(ui,c.entrance);}});});
 egui::ScrollArea::vertical().max_height((ui.available_height()-160.).max(80.)).show(ui,|ui|{ui.columns(if hide||s.quantity==1{1}else{2},|cols|{theme::surface(colors).show(&mut cols[0],|ui|{ui.set_width(ui.available_width());ui.label(egui::RichText::new(format!("YOUR {}",crew_name(s,operator).to_uppercase())).strong().color(colors.accent));theme::section_title(ui,"CURRENT ACTION");if let Some(v)=c.positions.get(&operator.to_string()).filter(|v|assigned(v)){ui.heading(&v.action);let vars=variable_summary(&crew_slot(s,operator),v);if !vars.is_empty(){theme::section_title(ui,"VARIABLES");ui.label(egui::RichText::new(vars).strong().color(colors.accent));}theme::section_title(ui,"NOTES");ui.label(&v.notes);}else{ui.label("No new action");}});if cols.len()>1{theme::surface(colors).show(&mut cols[1],|ui|{ui.set_width(ui.available_width());for i in 1..=s.quantity{if i==operator{continue}theme::section_title(ui,&crew_name(s,i).to_uppercase());if let Some(v)=c.positions.get(&i.to_string()).filter(|v|assigned(v)){ui.heading(&v.action);ui.label(variable_summary(&crew_slot(s,i),v));ui.label(&v.notes);}else{ui.label("No new action");}ui.separator();}});}});});
 ui.separator();let(mut np,mut nb)=(p,pause);role_step(s,operator,&mut np,&mut nb,true,filtered);if nb{ui.strong("UP NEXT · END OF ACT");}else if let Some(next)=s.cues.get(np){ui.strong(format!("UP NEXT · Cue {} · {}",np+1,scene_title(s,next.act,next.scene)));ui.columns(if hide||s.quantity==1{2}else{3},|cols|{cols[0].label("Trigger");cols[0].strong(&next.trigger);cols[1].label(crew_name(s,operator));if let Some(v)=next.positions.get(&operator.to_string()).filter(|v|assigned(v)){cols[1].strong(&v.action);cols[1].label(variable_summary(&crew_slot(s,operator),v));}else{cols[1].label("No new action");}if cols.len()>2{for i in 1..=s.quantity{if i!=operator{cols[2].label(crew_name(s,i));cols[2].strong(next.positions.get(&i.to_string()).map(|v|v.action.as_str()).unwrap_or("No new action"));}}}});}else{ui.label("UP NEXT · End of show");}
 }else{ui.heading("Show complete");}
 ui.horizontal(|ui|{if ui.add_enabled(p>0,egui::Button::new(icon_text(icons::ARROW_LEFT,"Previous"))).clicked(){role_step(s,operator,&mut p,&mut pause,false,filtered)}if ui.add_enabled(p<s.cues.len(),egui::Button::new(icon_text(icons::ARROW_RIGHT,"GO / Next"))).clicked(){role_step(s,operator,&mut p,&mut pause,true,filtered)}ui.label("Left / right arrow keys also work.");});
 if !pause&&ctx.input(|i|i.key_pressed(egui::Key::ArrowLeft)){role_step(s,operator,&mut p,&mut pause,false,filtered)}if !pause&&ctx.input(|i|i.key_pressed(egui::Key::ArrowRight)){role_step(s,operator,&mut p,&mut pause,true,filtered)}
 });
 if before!=(p,operator,hide,pause){if pause{self.prefs.breaks.insert(id.clone(),p);}else{self.prefs.breaks.remove(&id);}self.prefs.progress.insert(id.clone(),p);self.prefs.operators.insert(id.clone(),operator);self.prefs.hide_others.insert(id,hide);self.save_prefs();}
 }
 fn select(&mut self,r:Option<Record>){if self.dirty{self.discard=Some(r)}else{if let Some(next)=&r{if self.draft.as_ref().is_none_or(|old|old.id!=next.id||old.revision!=next.revision){self.prefs.histories.remove(&next.id);}}self.selected=r.as_ref().and_then(|x|(!x.show.cues.is_empty()).then_some(0));self.details=r.as_ref().is_some_and(|x|x.show.cues.is_empty());self.base=r.as_ref().filter(|x|x.revision>0).map(|x|x.show.clone());self.conflict=None;self.sync_due=None;self.scene_choice=None;self.crew_specs.clear();self.planning=false;self.folded_acts.clear();self.folded_scenes.clear();self.draft=r;self.status.clear();self.drag=None;}}
 fn pending_path(&self)->PathBuf{self.path.with_file_name("pending-draft.json")}
 fn persist_draft(&self){let path=self.pending_path();if self.dirty{if let Some(record)=&self.draft{if let Ok(bytes)=serde_json::to_vec(&PendingDraft{record:record.clone(),base:self.base.clone()}){if let Some(parent)=path.parent(){if let Ok(mut tmp)=tempfile::NamedTempFile::new_in(parent){use std::io::Write;if tmp.write_all(&bytes).is_ok()&&tmp.as_file().sync_all().is_ok(){let _=tmp.persist(path);}}}}}}else{let _=std::fs::remove_file(path);}}
 fn publish(&mut self){self.publish_choices(BTreeMap::new(),None);}
 fn publish_choices(&mut self,choices:BTreeMap<String,String>,revision:Option<u32>){
  let Some(r)=self.draft.as_mut() else{return};r.show.cues.sort_by_key(|c|(c.act,c.scene));if !valid_show(&r.show){self.status="Complete valid show settings before syncing.".into();return;}
  let result={let mut data=self.data.lock().unwrap();let server_id=data.server_id.clone();merge_publish(&mut data,&self.path,MergeRequest{id:r.id.clone(),expected_revision:revision.unwrap_or(r.revision),server_id,show:r.show.clone(),base:self.base.clone(),choices})};
  self.sync_due=None;
  match result{Ok(MergeOutcome::Synced(next))=>{self.status=format!("Synced · revision {}",next.revision);if r.show!=next.show{self.selected=self.selected.filter(|i|*i<next.show.cues.len());remap_progress(&mut self.prefs,&r.id,&r.show,&next.show);self.prefs.histories.remove(&r.id);}self.base=Some(next.show.clone());*r=next;self.dirty=false;self.conflict=None;self.save_prefs();self.persist_draft();},Ok(MergeOutcome::Conflicts{record,conflicts})=>{self.status="Conflicting edits — review both versions".into();self.conflict=Some(PendingConflict{record,conflicts,choices:BTreeMap::new()});self.dirty=true;self.persist_draft();},Err((_,e))=>{self.status=e;self.persist_draft();}}
 }
 fn live_tick(&mut self,ctx:&egui::Context){
  if self.show_mode||self.discard.is_some()||self.conflict.is_some(){return;}
  let Some(r)=self.draft.as_ref()else{return};let remote=self.data.lock().unwrap().shows.iter().find(|x|x.id==r.id).cloned();
  let live=r.show.live_sync.unwrap_or(false)||remote.as_ref().is_some_and(|x|x.show.live_sync.unwrap_or(false))||self.base.as_ref().is_some_and(|x|x.live_sync.unwrap_or(false));
  if !live{return}
  if self.dirty{if self.sync_due.is_none(){self.sync_due=Some(std::time::Instant::now()+std::time::Duration::from_millis(600));}if self.sync_due.is_some_and(|t|std::time::Instant::now()>=t){self.publish();}else{ctx.request_repaint_after(std::time::Duration::from_millis(600));}}
  else if let Some(next)=remote{if next.revision!=r.revision{self.selected=self.selected.filter(|i|*i<next.show.cues.len());remap_progress(&mut self.prefs,&r.id,&r.show,&next.show);self.prefs.histories.remove(&r.id);self.base=Some(next.show.clone());self.draft=Some(next);self.status="Live update received".into();self.save_prefs();}}
 }

}

fn primary(ui:&mut egui::Ui,label:&str)->egui::Response{theme::action(ui,label)}
fn field(ui:&mut egui::Ui,label:&str,value:&mut String,multi:bool)->bool{
 theme::section_title(ui,&label.to_uppercase());let edit=if multi{egui::TextEdit::multiline(value).desired_rows(3)}else{egui::TextEdit::singleline(value)};let width=ui.available_width();ui.add_sized([width,if multi{96.}else{theme::FIELD}],edit.desired_width(width)).changed()
}
fn sections(s:&Show)->Vec<(u32,SceneId)>{scene_plan(s).into_iter().map(|p|(p.act,p.scene)).collect()}
fn summary(c:&Cue,quantity:u32)->String{let v:Vec<_>=(1..=quantity.min(3)).filter_map(|i|c.positions.get(&i.to_string()).filter(|p|!p.action.is_empty()).map(|p|format!("{i}: {}",p.action))).collect();{let actions=if v.is_empty(){"No action recorded".into()}else{v.join(" · ")};if let Some(e)=c.entrance{format!("Entrance: {} · {actions}",e.label())}else{actions}}}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 ctx.request_repaint_after(std::time::Duration::from_secs(2));self.live_tick(ctx);let dark=self.prefs.dark.unwrap_or(true);theme::apply(ctx,dark);let p=theme::palette(dark);
 if self.show_mode{self.show_screen(ctx);return;}
 egui::TopBottomPanel::top("header").frame(theme::surface(p).corner_radius(0)).show(ctx,|ui|{ui.horizontal(|ui|{ui.heading("CueSheet");ui.label(egui::RichText::new("Companion").weak());ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.button(icon_text(icons::QR_CODE,"Pair iPad")).clicked(){self.pair_open=true}if ui.button(if dark{icon_text(icons::SUN,"Light mode")}else{icon_text(icons::MOON,"Dark mode")}).clicked(){self.prefs.dark=Some(!dark);self.save_prefs()}ui.label(if self.network_error.is_some(){icon_text(icons::WARNING,"Sharing unavailable")}else{icon_text(icons::WIFI_HIGH,"Local sharing on")});});});});
 egui::TopBottomPanel::bottom("status").frame(theme::surface(p).corner_radius(0).inner_margin(egui::Margin::symmetric(16,6))).show(ctx,|ui|{ui.horizontal(|ui|{ui.label(if self.dirty{"Unsaved draft"}else{"Saved library"});if let Some(r)=&self.draft{ui.separator();ui.label(if r.revision==0{"Not published".into()}else{format!("Revision {}",r.revision)});}if !self.status.is_empty(){ui.separator();ui.label(&self.status);}});});
 egui::SidePanel::left("library").resizable(true).default_width(248.).min_width(216.).max_width(360.).frame(theme::surface(p).corner_radius(0)).show(ctx,|ui|{
 theme::section_title(ui,"SHOW LIBRARY");if ui.add_sized([ui.available_width(),theme::CONTROL],egui::Button::new(egui::RichText::new(icon_text(icons::PLUS,"New show")).color(Color32::WHITE).strong()).fill(theme::primary_fill()).stroke(egui::Stroke::NONE)).clicked(){self.select(Some(Record{id:id(),revision:0,show:Show{created_at:Some(now()),act_count:Some(2),..Default::default()}}))}
 ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search shows").desired_width(f32::INFINITY));
 if ui.button(icon_text(icons::FUNNEL,if self.filters{"Hide filters"}else{"Filter / sort"})).clicked(){self.filters=!self.filters}
 if self.filters{field(ui,"Year",&mut self.year,false);field(ui,"Show type",&mut self.kind,false);egui::ComboBox::from_id_salt("sort").selected_text(["Name A–Z","Newest created","Oldest created","Year","Show type"][self.sort]).show_ui(ui,|ui|{for (i,label) in ["Name A–Z","Newest created","Oldest created","Year","Show type"].iter().enumerate(){ui.selectable_value(&mut self.sort,i,*label);}});if ui.button(icon_text(icons::X,"Clear filters")).clicked(){self.year.clear();self.kind.clear();}}
 ui.separator();let mut shows=self.data.lock().unwrap().shows.clone();shows.retain(|r|(self.year.is_empty()||r.show.show_year.contains(&self.year))&&(self.kind.is_empty()||r.show.show_type.to_lowercase().contains(&self.kind.to_lowercase()))&&format!("{} {} {}",r.show.name,r.show.show_year,r.show.show_type).to_lowercase().contains(&self.search.to_lowercase()));match self.sort{1=>shows.sort_by_key(|r|std::cmp::Reverse(r.show.created_at)),2=>shows.sort_by_key(|r|(r.show.created_at.is_none(),r.show.created_at)),3=>shows.sort_by_key(|r|std::cmp::Reverse(r.show.show_year.clone())),4=>shows.sort_by_key(|r|r.show.show_type.to_lowercase()),_=>shows.sort_by_key(|r|r.show.name.to_lowercase())}
 egui::ScrollArea::vertical().id_salt("library_scroll").show(ui,|ui|{if let Some(r)=&self.draft{if r.revision==0{ui.strong(if r.show.name.is_empty(){"New show (draft)".into()}else{format!("{} (draft)",r.show.name)});}}
 if shows.is_empty(){ui.label("Create a show or send one from your iPad.");}for r in shows{let chosen=self.draft.as_ref().is_some_and(|x|x.id==r.id);if ui.add_sized([ui.available_width(),64.],egui::Button::new(format!("{}\n{} cues · {} · {}",r.show.name,r.show.cues.len(),r.show.show_year,if r.show.live_sync.unwrap_or(false){"Live"}else{"Manual"})).selected(chosen).wrap()).clicked()&&!chosen{self.select(Some(r));}}});
 });
 egui::CentralPanel::default().frame(theme::panel(p)).show(ctx,|ui|{
 if self.draft.is_none(){ui.vertical_centered(|ui|{ui.add_space(80.);ui.heading("Your cue sheets");ui.label("Choose a show on the left, or create a new one.");if primary(ui,&icon_text(icons::PLUS,"Create show")).clicked(){self.select(Some(Record{id:id(),revision:0,show:Show{created_at:Some(now()),act_count:Some(2),..Default::default()}}))}});return;}
 let title=self.draft.as_ref().unwrap().show.name.clone();ui.heading(if title.is_empty(){"New show"}else{&title});
 ui.horizontal_wrapped(|ui|{
 if primary(ui,&icon_text(icons::FLOPPY_DISK,"Sync now")).clicked(){self.publish()}
 if ui.button(icon_text(icons::PLAY,"Show mode")).clicked()&&self.draft.as_ref().is_some_and(|r|!r.show.cues.is_empty()){self.show_mode=true}

 let h=self.draft.as_ref().and_then(|r|self.prefs.histories.get(&r.id));let (undo,redo)=h.map(|x|(!x.undo.is_empty(),!x.redo.is_empty())).unwrap_or((false,false));
 if ui.add_enabled(undo,egui::Button::new(icon_text(icons::ARROW_U_UP_LEFT,"Undo"))).clicked(){self.history_step(false)}if ui.add_enabled(redo,egui::Button::new(icon_text(icons::ARROW_U_UP_RIGHT,"Redo"))).clicked(){self.history_step(true)}
 ui.menu_button(icon_text(icons::DOTS_THREE,"More"),|ui|{if ui.button(icon_text(icons::ARROWS_CLOCKWISE,"Reload latest")).clicked(){let latest=self.draft.as_ref().and_then(|r|self.data.lock().unwrap().shows.iter().find(|x|x.id==r.id).cloned());if latest.is_some(){self.select(latest)}ui.close_menu();}if ui.button(icon_text(icons::COPY,"Duplicate show")).clicked(){if let Some(r)=&self.draft{let mut copy=r.clone();copy.id=id();copy.revision=0;copy.show.name.push_str(" (copy)");self.select(Some(copy));}ui.close_menu();}});
 });
 ui.horizontal(|ui|{if ui.selectable_label(!self.details&&!self.planning,icon_text(icons::LIST_BULLETS,"Cues")).clicked(){self.details=false;self.planning=false;}if ui.selectable_label(self.details,icon_text(icons::GEAR,"Show settings")).clicked(){self.details=true;self.planning=false;}if ui.selectable_label(self.planning,icon_text(icons::FOLDERS,"Acts & scenes")).clicked(){self.planning=true;self.details=false;}});
 ui.separator();
 let r=self.draft.as_mut().unwrap();let original=r.show.clone();let s=&mut r.show;let mut changed=false;let mut selected=self.selected;let mut drag=self.drag;let mut drop_target=None;let mut movement=None;let mut move_section=None;let mut delete=None;
 if self.details{egui::ScrollArea::vertical().id_salt("settings_scroll").show(ui,|ui|{theme::surface(p).show(ui,|ui|{ui.set_width(ui.available_width());ui.heading("Show details");
 ui.columns(2,|cols|{changed|=field(&mut cols[0],"Show name",&mut s.name,false);changed|=field(&mut cols[1],"Show type",&mut s.show_type,false);changed|=field(&mut cols[0],"Show year",&mut s.show_year,false);changed|=field(&mut cols[1],"Position type",&mut s.position_type,false);});
 let mut live=s.live_sync.unwrap_or(false);if ui.checkbox(&mut live,"Live sync this sheet").changed(){s.live_sync=Some(live);changed=true;}ui.horizontal_wrapped(|ui|{ui.label("Number of positions");changed|=ui.add(egui::DragValue::new(&mut s.quantity).range(0..=24)).changed();let mut count=act_count(s);ui.label("Number of acts");if ui.add(egui::DragValue::new(&mut count).range(required_acts(s)..=999)).changed(){s.act_count=Some(count);changed=true;}});ui.separator();ui.heading("Crew & variables");ui.label("Each numbered slot keeps its existing cues. Configure individual roles and names; use semicolons between variable definitions.");
 for i in 1..=s.quantity{let key=i.to_string();let mut slot=crew_slot(s,i);let before=slot.clone();ui.push_id(("crew",i),|ui|{ui.collapsing(format!("Position {i} · {}",crew_name(s,i)),|ui|{
 field(ui,"Role",&mut slot.name,false);field(ui,"Assigned person (optional)",&mut slot.person,false);
 let spec=self.crew_specs.entry(key.clone()).or_insert_with(||field_definition(&slot));
 field(ui,"Variable definitions (e.g. Edge=Soft,Hard; Shot size=Full body,Headshot)",spec,true);
 ui.horizontal_wrapped(|ui|{if ui.button("Apply variables").clicked(){if let Some(fields)=parse_fields(spec){slot.fields=fields;slot.clean_defaults();self.status="Variables updated".into();}else{self.status="Invalid variable definitions: use Name=Choice,Choice; Name=Choice".into();}}if ui.button("Follow spot preset").clicked(){for(k,v)in spot_fields(){if slot.fields.contains_key(&k)||slot.fields.len()<8{slot.fields.entry(k).or_insert(v);}}*spec=field_definition(&slot);}if ui.button("Clear variables").clicked(){slot.fields.clear();slot.defaults.clear();spec.clear();}});
 ui.label("Defaults apply to new cues only. Choose no default to leave a field unspecified.");
 for (name,choices) in &slot.fields{ui.push_id(("default",name),|ui|{theme::section_title(ui,&format!("{} · DEFAULT",name.to_uppercase()));let mut value=slot.defaults.get(name).cloned().unwrap_or_default();egui::ComboBox::from_id_salt("choice").selected_text(if value.is_empty(){"No default"}else{&value}).show_ui(ui,|ui|{ui.selectable_value(&mut value,String::new(),"No default");for choice in choices{ui.selectable_value(&mut value,choice.clone(),choice);}});if value.is_empty(){slot.defaults.remove(name);}else{slot.defaults.insert(name.clone(),value);}});}
 if ui.button("Enable this crew position").clicked()&&!slot.name.trim().is_empty(){s.crew.get_or_insert_with(BTreeMap::new).insert(key.clone(),slot.clone());changed=true;}
 });});if slot!=before{if !slot.name.trim().is_empty(){s.crew.get_or_insert_with(BTreeMap::new).insert(key,slot);changed=true;}else{self.status="A crew role must have a name".into();}}}
 if primary(ui,&icon_text(icons::CHECK,"Done")).clicked(){self.details=false;}
 });});}
 else if self.planning{egui::ScrollArea::vertical().id_salt("plan_workspace").show(ui,|ui|{theme::surface(p).show(ui,|ui|{ui.set_width(ui.available_width());ui.heading("Acts & scenes");
  let count=act_count(s);ui.label(egui::RichText::new(format!("{count} acts · Set the act count in Show settings")).color(p.muted));
  self.scene_act=self.scene_act.clamp(1,count);
  ui.horizontal_wrapped(|ui|{egui::ComboBox::from_id_salt("plan_act").selected_text(format!("Act {}",self.scene_act)).show_ui(ui,|ui|{for act in 1..=count{ui.selectable_value(&mut self.scene_act,act,format!("Act {act}"));}});ui.add(egui::TextEdit::singleline(&mut self.scene_code).hint_text("Scene e.g. 7A").desired_width(100.));ui.add(egui::TextEdit::singleline(&mut self.scene_label).hint_text("Optional name").desired_width(160.));if ui.button(icon_text(icons::PLUS,"Add scene")).clicked(){
   if let Some(scene)=SceneId::parse(&self.scene_code){let section=SceneSection{act:self.scene_act,scene};let mut plan=scene_plan(s);if plan.contains(&section){self.status="Scene already exists".into();}else if plan.len()>=5000||self.scene_label.chars().count()>512{self.status="Scene limit or name length exceeded".into();}else{plan.push(section);plan.sort();s.scene_plan=Some(plan);if !self.scene_label.trim().is_empty(){s.scene_names.get_or_insert_with(BTreeMap::new).insert(format!("{}/{}",section.act,section.scene),self.scene_label.trim().into());}self.scene_choice=Some(section);self.scene_code.clear();self.scene_label.clear();changed=true;}}else{self.status="Use 1–16 letters/digits; numeric-only scenes 1–999".into();}
  }});
  let mut remove=None;ui.vertical(|ui|{for section in scene_plan(s).into_iter().filter(|p|p.act==self.scene_act){ui.push_id((section.act,section.scene),|ui|{ui.horizontal(|ui|{let count=s.cues.iter().filter(|c|c.act==section.act&&c.scene==section.scene).count();ui.label(format!("Act {} · Scene {} ({count} cues)",section.act,section.scene));let key=format!("{}/{}",section.act,section.scene);let mut name=s.scene_names.as_ref().and_then(|m|m.get(&key)).cloned().unwrap_or_default();if ui.add(egui::TextEdit::singleline(&mut name).hint_text("Scene name").desired_width(130.)).changed(){let names=s.scene_names.get_or_insert_with(BTreeMap::new);if name.trim().is_empty(){names.remove(&key);}else{names.insert(key,name);}changed=true;}if ui.add_enabled(count==0,egui::Button::new(icon_text(icons::TRASH,"Remove"))).clicked(){remove=Some(section);}});});}});
  if let Some(section)=remove{let mut plan=scene_plan(s);plan.retain(|p|*p!=section);s.scene_plan=Some(plan);if let Some(names)=&mut s.scene_names{names.remove(&format!("{}/{}",section.act,section.scene));}if self.scene_choice==Some(section){self.scene_choice=None;}changed=true;}
 });});}
 else {
 let plan=scene_plan(s);if plan.is_empty(){self.scene_choice=None;}else if self.scene_choice.is_none_or(|p|!plan.contains(&p)){self.scene_choice=selected.and_then(|i|s.cues.get(i)).map(|c|SceneSection{act:c.act,scene:c.scene}).or_else(||plan.first().copied());}
 ui.horizontal_wrapped(|ui|{egui::ComboBox::from_id_salt("new_cue_scene").selected_text(self.scene_choice.map(|p|scene_title(s,p.act,p.scene)).unwrap_or_else(||"Create a scene first".into())).show_ui(ui,|ui|{for section in &plan{ui.selectable_value(&mut self.scene_choice,Some(*section),scene_title(s,section.act,section.scene));}});if ui.add_enabled(s.quantity>0&&!s.position_type.trim().is_empty()&&self.scene_choice.is_some(),egui::Button::new(icon_text(icons::PLUS,"Cue"))).clicked(){if let Some(p)=self.scene_choice{add_cue(s,p.act,p.scene);selected=s.cues.iter().rposition(|c|(c.act,c.scene)==(p.act,p.scene));changed=true;}}});
 let all_sections=sections(s);let n=s.cues.len();let panel_height=ui.available_height().max(100.);
 ui.columns(2,|cols|{
 theme::surface(p).show(&mut cols[0],|ui|{
 ui.set_width(ui.available_width());ui.horizontal(|ui|{ui.heading("Cue list");ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(egui::RichText::new(format!("{n} cues")).color(p.muted));});});
 ui.label(egui::RichText::new("Drag the handle on the right to reorder.").small().color(p.muted));
 egui::ScrollArea::vertical().id_salt("cue_tree").auto_shrink([false,false]).max_height((panel_height-120.).max(60.)).show(ui,|ui|{
 let mut cursor=0;
 for act in 1..=act_count(s){
  let start=cursor;while cursor<n&&s.cues[cursor].act==act{cursor+=1;}
  let scenes:Vec<_>=all_sections.iter().filter(|(a,_)|*a==act).map(|(_,b)|*b).collect();
  let open=!self.folded_acts.contains(&act);
  if theme::disclosure(ui,egui::Id::new((&r.id,"act",act)),&format!("Act {act}"),&format!("{} scenes · {} cues",scenes.len(),cursor-start),true,open).clicked(){if open{self.folded_acts.insert(act);}else{self.folded_acts.remove(&act);}}
  if self.folded_acts.contains(&act){continue;}
  if scenes.is_empty(){ui.label(egui::RichText::new("No scenes yet").color(p.muted));if ui.button("Plan scenes").clicked(){self.scene_act=act;self.planning=true;self.details=false;}}
  let mut j=start;
  for scene in scenes{
   let first=j;while j<cursor&&s.cues[j].scene==scene{j+=1;}
   let section=SceneSection{act,scene};let open=!self.folded_scenes.contains(&section);
   let key=format!("{act}/{scene}");let label=s.scene_names.as_ref().and_then(|m|m.get(&key)).filter(|v|!v.is_empty());
   let title=label.map_or_else(||format!("Scene {scene}"),|v|format!("Scene {scene} · {v}"));
   if theme::disclosure(ui,egui::Id::new((&r.id,"scene",act,scene)),&title,&format!("{} cues",j-first),false,open).clicked(){if open{self.folded_scenes.insert(section);}else{self.folded_scenes.remove(&section);}}
   if self.folded_scenes.contains(&section){continue;}
   if j==first{if ui.button(icon_text(icons::PLUS,"Select scene for new cue")).clicked(){self.scene_choice=Some(section);}}
   for k in first..j{
    let c=&s.cues[k];let title=format!("Cue {} · {}",k+1,if c.trigger.is_empty(){"No trigger"}else{&c.trigger});
    let (row,handle,rect)=theme::cue_row(ui,egui::Id::new((&r.id,"cue",k)),&title,&summary(c,s.quantity),selected==Some(k),icons::DOTS_SIX_VERTICAL);
    if row.clicked(){selected=Some(k);}if handle.drag_started(){drag=Some(k);}
    if drag.is_some()&&ui.input(|i|i.pointer.hover_pos().is_some_and(|pos|rect.contains(pos))){drop_target=Some(k);ui.painter().rect_stroke(rect,theme::RADIUS,egui::Stroke::new(2.,p.accent),egui::StrokeKind::Inside);}
   }
  }
 }
 });
 });
 theme::surface(p).show(&mut cols[1],|ui|{
 ui.set_width(ui.available_width());ui.heading("Cue details");
 egui::ScrollArea::vertical().id_salt("cue_inspector").auto_shrink([false,false]).max_height((panel_height-84.).max(60.)).show(ui,|ui|{
 if let Some(k)=selected.filter(|k|*k<s.cues.len()){
 let (a,b)=(s.cues[k].act,s.cues[k].scene);theme::section_title(ui,&scene_title(s,a,b).to_uppercase());ui.heading(format!("Cue {}",k+1));
 ui.horizontal_wrapped(|ui|{if ui.add_enabled(k>0,egui::Button::new(icon_text(icons::ARROW_UP,"Move up"))).clicked(){movement=Some((k,k-1));}if ui.add_enabled(k+1<n,egui::Button::new(icon_text(icons::ARROW_DOWN,"Move down"))).clicked(){movement=Some((k,k+1));}ui.menu_button(icon_text(icons::FOLDER_OPEN,"Move to scene"),|ui|{for &(x,y) in &all_sections{if (x,y)==(a,b){continue}if ui.button(scene_title(s,x,y)).clicked(){move_section=Some((k,x,y));ui.close_menu();}}});if theme::destructive(ui,&icon_text(icons::TRASH,"Delete cue")).clicked(){delete=Some(k)}});
 let key=format!("{a}/{b}");let mut name=s.scene_names.as_ref().and_then(|m|m.get(&key)).cloned().unwrap_or_default();if field(ui,"Scene label",&mut name,false){let names=s.scene_names.get_or_insert_with(BTreeMap::new);if name.trim().is_empty(){names.remove(&key);}else{names.insert(key,name);}changed=true;}
 let slots:Vec<_>=(1..=s.quantity).map(|i|crew_slot(s,i)).collect();let crew_enabled=crew_mode(s);ui.separator();let c=&mut s.cues[k];changed|=field(ui,"Shared trigger / standby",&mut c.trigger,true);
 theme::section_title(ui,"ENTRANCE LOCATION (OPTIONAL)");let old=c.entrance;
 egui::ComboBox::from_id_salt("cue_entrance").selected_text(c.entrance.map(|e|e.label()).unwrap_or("Not specified")).show_ui(ui,|ui|{ui.selectable_value(&mut c.entrance,None,"Not specified");for e in Entrance::ALL{ui.selectable_value(&mut c.entrance,Some(e),e.label());}});
 changed|=old!=c.entrance;theme::entrance_map(ui,c.entrance);
 for (index,slot) in slots.iter().enumerate(){let position=index+1;ui.separator();ui.heading(if slot.person.is_empty(){slot.name.clone()}else{format!("{} · {}",slot.name,slot.person)});let key=position.to_string();let mut v=c.positions.get(&key).cloned().unwrap_or_default();let mut is_assigned=assigned(&v);let mut edit=false;ui.push_id(("cue_role",position),|ui|{if ui.checkbox(&mut is_assigned,"Assigned to this cue").changed(){v.assigned=Some(is_assigned);edit=true;}edit|=field(ui,"Action",&mut v.action,false)|field(ui,"Notes",&mut v.notes,true);for(name,options)in &slot.fields{theme::section_title(ui,&name.to_uppercase());let mut value=v.values.get(name).cloned().unwrap_or_default();let old=value.clone();egui::ComboBox::from_id_salt(name).selected_text(if value.is_empty(){"Not specified"}else{&value}).show_ui(ui,|ui|{ui.selectable_value(&mut value,String::new(),"Not specified");for option in options{ui.selectable_value(&mut value,option.clone(),option);}});if value!=old{if value.is_empty(){v.values.remove(name);}else{v.values.insert(name.clone(),value);}edit=true;}}});if edit{if crew_enabled&&v.assigned.is_none(){v.assigned=Some(is_assigned);}c.positions.insert(key,v);changed=true;}}
 }else{ui.label(egui::RichText::new("Select a cue to edit its trigger, actions and notes.").color(p.muted));}
 });
 });
 });
 }
 if ui.input(|i|i.pointer.any_released()){if let (Some(a),Some(b))=(drag,drop_target){movement=Some((a,b));}drag=None;}
 if let Some(k)=delete{retain_plan(s);s.cues.remove(k);selected=if s.cues.is_empty(){None}else{Some(k.min(s.cues.len()-1))};changed=true;}
 else if let Some((k,a,b))=move_section{retain_plan(s);let mut cue=s.cues.remove(k);cue.act=a;cue.scene=b;let dest=s.cues.partition_point(|c|(c.act,c.scene)<=(a,b));s.cues.insert(dest,cue);selected=Some(dest);changed=true;}
 else if let Some((a,b))=movement{retain_plan(s);if move_cue(s,a,b){selected=Some(b);changed=true;}}
 self.selected=selected;self.drag=drag;
 if changed&&original!=r.show{if original.cues!=r.show.cues{self.prefs.breaks.remove(&r.id);}let h=self.prefs.histories.entry(r.id.clone()).or_default();h.undo.push(original);if h.undo.len()>30{h.undo.remove(0);}h.redo.clear();self.dirty=true;self.sync_due=Some(std::time::Instant::now()+std::time::Duration::from_millis(600));self.conflict=None;self.save_prefs();self.persist_draft();}
 });
 if let Some(conflict)=&mut self.conflict{let mut resolve=false;let mut later=false;egui::Window::new("Resolve sync conflicts").collapsible(false).resizable(true).default_width(720.).show(ctx,|ui|{ui.label("Other scenes will merge automatically. Choose a version for each overlapping change.");egui::ScrollArea::vertical().max_height(420.).show(ui,|ui|{for c in &conflict.conflicts{ui.separator();ui.heading(&c.title);ui.columns(2,|cols|{cols[0].strong("Desktop version");cols[0].label(conflict_summary(&c.local));cols[1].strong("Paired device version");cols[1].label(conflict_summary(&c.remote));});let choice=conflict.choices.entry(c.key.clone()).or_default();ui.horizontal(|ui|{ui.selectable_value(choice,"local".into(),"Keep desktop");ui.selectable_value(choice,"remote".into(),"Keep paired device");});}});ui.horizontal(|ui|{if ui.add_enabled(conflict.conflicts.iter().all(|c|conflict.choices.get(&c.key).is_some_and(|x|x=="local"||x=="remote")),egui::Button::new("Apply choices")).clicked(){resolve=true;}if ui.button("Review later").clicked(){later=true;}});});if resolve{let c=self.conflict.take().unwrap();self.publish_choices(c.choices,Some(c.record.revision));}else if later{self.conflict=None;self.sync_due=Some(std::time::Instant::now()+std::time::Duration::from_secs(60));}}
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
 if self.discard.is_some(){egui::Window::new("Unsaved changes").collapsible(false).show(ctx,|ui|{ui.label("Discard this unpublished draft?");if ui.button(icon_text(icons::TRASH,"Discard")).clicked(){let next=self.discard.take().flatten();self.dirty=false;self.persist_draft();self.select(next)}if ui.button(icon_text(icons::X,"Cancel")).clicked(){self.discard=None}});}
 }
}
fn remap_progress(prefs:&mut Preferences,id:&str,old:&Show,next:&Show){let p=prefs.progress.get(id).copied().unwrap_or(0);let resume=if p>=old.cues.len(){if old.cues.is_empty(){0}else{next.cues.len()}}else{let cue=&old.cues[p];let mut matches=next.cues.iter().enumerate().filter(|(_,c)|*c==cue);match (matches.next(),matches.next()){(Some((i,_)),None)=>i,_=>p.min(next.cues.len())}};prefs.progress.insert(id.into(),resume);prefs.breaks.remove(id);}
fn conflict_summary(v:&serde_json::Value)->String{if v.is_null(){return "Deleted".into()}if let Some(s)=v.as_str(){return s.into()}serde_json::to_string_pretty(v).unwrap_or_default()}
fn main()->eframe::Result<()>{
 let path=dirs::home_dir().unwrap_or_else(||PathBuf::from(".")).join(".cuesheet").join("library.json");
 let (data,status)=match load(&path){Ok(d)=>(d,String::new()),Err(e)=>{return eframe::run_native("CueSheet error",eframe::NativeOptions::default(),Box::new(move |_|Ok(Box::new(ErrorApp(e)))))}};
 let data=Arc::new(Mutex::new(data));let network_error=start_server(data.clone(),path.clone(),PORT).err();let status=network_error.clone().unwrap_or(status);
 let prefs_path=path.with_file_name("preferences.json");let prefs=std::fs::read(&prefs_path).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();let pending:Option<PendingDraft>=std::fs::read(path.with_file_name("pending-draft.json")).ok().and_then(|b|serde_json::from_slice(&b).ok());let dirty=pending.is_some();let (draft,base)=pending.map(|p|(Some(p.record),p.base)).unwrap_or((None,None));let app=App{data,path,draft,base,conflict:None,sync_due:None,dirty,status,ip:local_ip().map(|i|i.to_string()).unwrap_or_default(),port:PORT,search:String::new(),discard:None,prefs,prefs_path,drag:None,show_mode:false,sort:0,year:String::new(),kind:String::new(),selected:None,details:false,planning:false,folded_acts:Default::default(),folded_scenes:Default::default(),pair_open:false,filters:false,network_error,scene_act:1,scene_code:String::new(),scene_label:String::new(),scene_choice:None,crew_specs:BTreeMap::new()};
 eframe::run_native("CueSheet Companion",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1280.,850.]).with_min_inner_size([1000.,650.]),..Default::default()},Box::new(move |cc|{install_icons(&cc.egui_ctx);Ok(Box::new(app))}))
}
struct ErrorApp(String);
impl eframe::App for ErrorApp{fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){egui::CentralPanel::default().show(ctx,|ui|{ui.heading("Cannot open library");ui.label(&self.0);ui.label("Original library was not overwritten.");});}}
