use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, net::{Ipv4Addr, UdpSocket}, path::{Path,PathBuf}, sync::{Arc,Mutex}, time::{SystemTime,UNIX_EPOCH}};
use subtle::ConstantTimeEq;
use tiny_http::{Header,Method,Response,Server,StatusCode};

pub const MAX_BYTES:usize=8*1024*1024;
pub const PORT:u16=8765;
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
pub struct Position {pub action:String,pub notes:String,#[serde(default,skip_serializing_if="Option::is_none")]pub assigned:Option<bool>,#[serde(default,skip_serializing_if="BTreeMap::is_empty")]pub values:BTreeMap<String,String>}
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
pub struct CrewSlot{pub name:String,pub person:String,pub fields:BTreeMap<String,Vec<String>>,#[serde(default,skip_serializing_if="BTreeMap::is_empty")]pub defaults:BTreeMap<String,String>}
impl CrewSlot{pub fn clean_defaults(&mut self){self.defaults.retain(|key,value|self.fields.get(key).is_some_and(|choices|choices.contains(value)));}pub fn cue_defaults(&self)->BTreeMap<String,String>{self.defaults.iter().filter(|(key,value)|self.fields.get(*key).is_some_and(|choices|choices.contains(*value))).map(|(k,v)|(k.clone(),v.clone())).collect()}}
pub fn crew_mode(s:&Show)->bool{s.crew.as_ref().is_some_and(|m|!m.is_empty())}
pub fn spot_fields()->BTreeMap<String,Vec<String>>{BTreeMap::from([("Edge".into(),vec!["Soft".into(),"Hard".into()]),("Shot size".into(),["Full body","Three-quarter","Waist up","Shoulders","Headshot"].into_iter().map(str::to_owned).collect())])}
pub fn crew_slot(s:&Show,i:u32)->CrewSlot{s.crew.as_ref().and_then(|m|m.get(&i.to_string())).cloned().unwrap_or_else(||CrewSlot{name:format!("{} {i}",s.position_type),person:String::new(),fields:if s.position_type.to_lowercase().contains("spot"){spot_fields()}else{BTreeMap::new()},defaults:BTreeMap::new()})}
pub fn crew_name(s:&Show,i:u32)->String{let r=crew_slot(s,i);if r.person.is_empty(){r.name}else{format!("{} · {}",r.name,r.person)}}
pub fn assigned(v:&Position)->bool{v.assigned.unwrap_or(!v.action.is_empty()||!v.notes.is_empty()||!v.values.is_empty())}
pub fn variable_summary(slot:&CrewSlot,v:&Position)->String{slot.fields.keys().filter_map(|k|v.values.get(k).filter(|x|!x.is_empty()).map(|x|format!("{k}: {x}"))).collect::<Vec<_>>().join(" · ")}
pub fn parse_fields(raw:&str)->Option<BTreeMap<String,Vec<String>>>{let mut m=BTreeMap::new();if raw.trim().is_empty(){return Some(m)}for part in raw.split(';'){let(k,v)=part.split_once('=')?;let k=k.trim();if k.is_empty()||k.chars().count()>64||m.contains_key(k)||m.len()>=8{return None}let choices:Vec<String>=v.split(',').map(|x|x.trim().to_owned()).collect();if choices.is_empty()||choices.len()>20||choices.iter().any(|v|v.is_empty()||v.chars().count()>128||v.contains('='))||choices.iter().collect::<std::collections::BTreeSet<_>>().len()!=choices.len(){return None}m.insert(k.into(),choices);}Some(m)}
pub fn field_definition(slot:&CrewSlot)->String{slot.fields.iter().map(|(k,v)|format!("{k}={}",v.join(", "))).collect::<Vec<_>>().join("; ")}
pub fn role_events(s:&Show,i:u32)->Vec<usize>{let key=i.to_string();let mut last=String::new();let mut notes=String::new();let mut events=Vec::new();let slot=crew_slot(s,i);for(p,c)in s.cues.iter().enumerate(){if let Some(v)=c.positions.get(&key){let changed=v.assigned.unwrap_or((!v.action.is_empty()&&v.action!=last)||(!v.notes.is_empty()&&v.notes!=notes)||!variable_summary(&slot,v).is_empty());if changed{events.push(p*2);}if v.assigned!=Some(false){if !v.action.is_empty(){last=v.action.clone();}notes=v.notes.clone();}}else{notes.clear();}if act_break(&s.cues,p){events.push(p*2+1);}}events.push(s.cues.len()*2);events}
pub fn role_normalize(s:&Show,i:u32,p:&mut usize,pause:&mut bool){let current=*p*2+usize::from(*pause);let e=role_events(s,i).into_iter().find(|x|*x>=current).unwrap_or(s.cues.len()*2);*p=e/2;*pause=e%2!=0;}
pub fn role_step(s:&Show,i:u32,p:&mut usize,pause:&mut bool,forward:bool,filtered:bool){if !filtered{if forward{step_next(&s.cues,p,pause)}else{step_back(&s.cues,p,pause)}return}let cur=*p*2+usize::from(*pause);let events=role_events(s,i);let e=if forward{events.iter().copied().find(|x|*x>cur)}else{events.iter().rev().copied().find(|x|*x<cur)};if let Some(e)=e{*p=e/2;*pause=e%2!=0;}}

// Scene IDs keep numeric JSON values for old shows, and use strings for alphanumeric scenes.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct SceneId { bytes:[u8;16], len:u8 }
impl SceneId {
 pub fn parse(raw:&str)->Option<Self>{
  let raw=raw.trim().to_ascii_uppercase();if raw.is_empty()||raw.len()>16||!raw.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()){return None}
  let normalized=if raw.bytes().all(|b|b.is_ascii_digit()){let n=raw.parse::<u32>().ok()?;if !(1..=999).contains(&n){return None}n.to_string()}else{raw};
  let mut bytes=[0;16];bytes[..normalized.len()].copy_from_slice(normalized.as_bytes());Some(Self{bytes,len:normalized.len() as u8})
 }
 pub fn as_str(&self)->&str{std::str::from_utf8(&self.bytes[..self.len as usize]).expect("validated ASCII")}
}
impl Default for SceneId{fn default()->Self{Self::parse("1").unwrap()}}
impl std::fmt::Display for SceneId{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.as_str())}}
impl Ord for SceneId{fn cmp(&self,other:&Self)->std::cmp::Ordering{
 use std::cmp::Ordering;let a=self.as_str().as_bytes();let b=other.as_str().as_bytes();let(mut i,mut j)=(0,0);
 while i<a.len()&&j<b.len(){if a[i].is_ascii_digit()&&b[j].is_ascii_digit(){let(mut e,mut f)=(i,j);while e<a.len()&&a[e].is_ascii_digit(){e+=1}while f<b.len()&&b[f].is_ascii_digit(){f+=1}let(mut x,mut y)=(i,j);while x<e&&a[x]==b'0'{x+=1}while y<f&&b[y]==b'0'{y+=1}let order=(e-x).cmp(&(f-y)).then_with(||a[x..e].cmp(&b[y..f])).then_with(||(e-i).cmp(&(f-j)));if order!=Ordering::Equal{return order}i=e;j=f;}else{let order=a[i].cmp(&b[j]);if order!=Ordering::Equal{return order}i+=1;j+=1;}}
 (a.len()-i).cmp(&(b.len()-j))
}}
impl PartialOrd for SceneId{fn partial_cmp(&self,other:&Self)->Option<std::cmp::Ordering>{Some(self.cmp(other))}}
impl Serialize for SceneId{fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{if let Ok(n)=self.as_str().parse::<u32>(){s.serialize_u32(n)}else{s.serialize_str(self.as_str())}}}
impl<'de> Deserialize<'de> for SceneId{fn deserialize<D:serde::Deserializer<'de>>(d:D)->Result<Self,D::Error>{
 #[derive(Deserialize)]#[serde(untagged)]enum Raw{Number(u32),Code(String)}
 let raw=match Raw::deserialize(d)?{Raw::Number(n)=>n.to_string(),Raw::Code(s)=>s};
 Self::parse(&raw).filter(|id|id.as_str()==raw).ok_or_else(||serde::de::Error::custom("Invalid scene identifier"))
}}
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq,PartialOrd,Ord)]
pub struct SceneSection{pub act:u32,pub scene:SceneId}
pub fn scene_plan(s:&Show)->Vec<SceneSection>{let mut v=s.scene_plan.clone().unwrap_or_default();v.extend(s.cues.iter().map(|c|SceneSection{act:c.act,scene:c.scene}));v.sort();v.dedup();v}
pub fn required_acts(s:&Show)->u32{scene_plan(s).iter().map(|p|p.act).max().unwrap_or(1).max(1)}
pub fn act_count(s:&Show)->u32{s.act_count.unwrap_or(1).max(required_acts(s))}
pub fn retain_plan(s:&mut Show){s.scene_plan=Some(scene_plan(s));}

/// The stage map is always viewed from the audience. Stage left is the actor's left.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub enum Entrance{HouseLeft,HouseRight,AuditoriumLeft,AuditoriumRight,StageLeft,StageRight}
impl Entrance{
 pub const ALL:[Self;6]=[Self::HouseLeft,Self::HouseRight,Self::AuditoriumLeft,Self::AuditoriumRight,Self::StageLeft,Self::StageRight];
 pub fn label(self)->&'static str{match self{Self::HouseLeft=>"House left",Self::HouseRight=>"House right",Self::AuditoriumLeft=>"Auditorium left",Self::AuditoriumRight=>"Auditorium right",Self::StageLeft=>"Stage left",Self::StageRight=>"Stage right"}}
 pub fn arrow(self)->([f32;2],[f32;2]){match self{
 Self::HouseLeft=>([0.04,0.59],[0.38,0.59]),Self::HouseRight=>([0.96,0.59],[0.62,0.59]),
 Self::AuditoriumLeft=>([0.35,0.91],[0.35,0.52]),Self::AuditoriumRight=>([0.65,0.91],[0.65,0.52]),
 Self::StageLeft=>([0.96,0.35],[0.62,0.35]),Self::StageRight=>([0.04,0.35],[0.38,0.35])}}
}

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Cue {pub act:u32,pub scene:SceneId,pub trigger:String,pub positions:BTreeMap<String,Position>,#[serde(default,skip_serializing_if="Option::is_none")] pub entrance:Option<Entrance>}
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct Show {pub name:String,pub show_year:String,pub show_type:String,pub position_type:String,pub quantity:u32,#[serde(skip_serializing_if="Option::is_none")] pub created_at:Option<u64>,pub cues:Vec<Cue>,#[serde(default,skip_serializing_if="Option::is_none")] pub scene_names:Option<BTreeMap<String,String>>,#[serde(default,skip_serializing_if="Option::is_none")] pub scene_plan:Option<Vec<SceneSection>>,#[serde(default,skip_serializing_if="Option::is_none")] pub act_count:Option<u32>,#[serde(default,skip_serializing_if="Option::is_none")] pub live_sync:Option<bool>,#[serde(default,skip_serializing_if="Option::is_none")] pub crew:Option<BTreeMap<String,CrewSlot>>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Record {pub id:String,pub revision:u32,pub show:Show}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Library {pub server_id:String,pub key:String,pub shows:Vec<Record>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Publish {pub id:String,pub expected_revision:u32,pub server_id:String,pub show:Show}
pub mod sync;
pub use sync::{merge_publish,MergeOutcome,MergeRequest,Conflict};
pub fn id()->String {uuid::Uuid::new_v4().to_string()}
pub fn now()->u64 {SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()}
fn valid_id(s:&str)->bool{uuid::Uuid::parse_str(s).map(|u|u.to_string()==s).unwrap_or(false)}
fn text(s:&str,n:usize)->bool{s.chars().count()<=n}
pub fn valid_show(s:&Show)->bool {
 if s.name.trim().is_empty()||s.position_type.trim().is_empty()||!text(&s.name,512)||!text(&s.position_type,128)||!text(&s.show_type,512)||!text(&s.show_year,16)||!(1..=24).contains(&s.quantity)||s.cues.len()>5000||s.created_at.is_some_and(|n|n>253402300799){return false}
 if let Some(crew)=&s.crew{if crew.len()>24||crew.iter().any(|(k,v)|!k.parse::<u32>().is_ok_and(|n|(1..=24).contains(&n)&&n.to_string()==*k)||v.name.trim().is_empty()||!text(&v.name,128)||!text(&v.person,128)||v.defaults.len()>8||v.defaults.iter().any(|(k,x)|!v.fields.get(k).is_some_and(|choices|choices.contains(x)))||v.fields.len()>8||v.fields.iter().any(|(k,vs)|k.is_empty()||!text(k,64)||vs.is_empty()||vs.len()>20||vs.iter().any(|x|x.is_empty()||!text(x,128)))){return false}}
 if let Some(names)=&s.scene_names{if names.len()>5000||names.iter().any(|(k,v)|{let parts:Vec<_>=k.split('/').collect();parts.len()!=2||!parts[0].parse::<u32>().is_ok_and(|n|(1..=999).contains(&n)&&n.to_string()==parts[0])||!SceneId::parse(parts[1]).is_some_and(|id|id.as_str()==parts[1])||!text(v,512)}){return false}}
 if let Some(plan)=&s.scene_plan{if plan.len()>5000||plan.iter().any(|p|!(1..=999).contains(&p.act))||plan.iter().collect::<std::collections::BTreeSet<_>>().len()!=plan.len(){return false}}
 if scene_plan(s).len()>5000||s.act_count.is_some_and(|n|n<required_acts(s)||n>999){return false}
 let mut previous:Option<(u32,SceneId)>=None;
 for c in &s.cues {let section=(c.act,c.scene);if !(1..=999).contains(&c.act)||previous.is_some_and(|p|section<p)||!text(&c.trigger,8192)||c.positions.len()>24{return false}previous=Some(section);
 for (k,v) in &c.positions{if !k.parse::<u32>().is_ok_and(|n|(1..=24).contains(&n)&&n.to_string()==*k)||!text(&v.action,8192)||!text(&v.notes,8192)||v.values.len()>64||v.values.iter().any(|(k,v)|k.is_empty()||v.is_empty()||!text(k,64)||!text(v,128)){return false}}
 }true
}
pub fn act_break(cues:&[Cue],p:usize)->bool{p+1<cues.len()&&cues[p].act!=cues[p+1].act}
pub fn step_next(cues:&[Cue],p:&mut usize,pause:&mut bool){if *pause{*pause=false;*p=(*p+1).min(cues.len());}else if act_break(cues,*p){*pause=true;}else{*p=(*p+1).min(cues.len());}}
pub fn step_back(cues:&[Cue],p:&mut usize,pause:&mut bool){if *pause{*pause=false;}else if *p>0{*p-=1;*pause=act_break(cues,*p);}}
pub fn scene_title(s:&Show,a:u32,b:SceneId)->String{let key=format!("{a}/{b}");let name=s.scene_names.as_ref().and_then(|m|m.get(&key)).filter(|x|!x.is_empty());match name{Some(n)=>format!("Act {a} · Scene {b} · {n}"),None=>format!("Act {a} · Scene {b}")}}
pub fn move_cue(s:&mut Show,from:usize,to:usize)->bool{if from==to||from>=s.cues.len()||to>=s.cues.len(){return false}let (a,b)=(s.cues[to].act,s.cues[to].scene);let mut cue=s.cues.remove(from);cue.act=a;cue.scene=b;s.cues.insert(to,cue);true}
pub fn add_cue(s:&mut Show,act:u32,scene:SceneId){let mut positions=BTreeMap::new();for i in 1..=s.quantity.min(24){let key=i.to_string();let action=s.cues.iter().rev().filter(|c|(c.act,c.scene)<=(act,scene)).filter_map(|c|c.positions.get(&key)).find(|p|p.assigned!=Some(false)&&!p.action.is_empty()).map(|p|p.action.clone()).unwrap_or_default();positions.insert(key,Position{action:if crew_mode(s){String::new()}else{action},notes:String::new(),assigned:crew_mode(s).then_some(false),values:crew_slot(s,i).cue_defaults()});}s.cues.push(Cue{act,scene,trigger:String::new(),positions,entrance:None});s.cues.sort_by_key(|c|(c.act,c.scene));retain_plan(s);}
fn new_key()->String{let mut b=[0u8;16];rand::thread_rng().fill_bytes(&mut b);b.iter().map(|v|format!("{v:02x}")).collect()}
pub fn pairing_code(ip:Ipv4Addr,port:u16,key:&str)->Option<String>{
 if !private_ip(ip)||port==0||key.len()!=32||!key.is_ascii(){return None}
 let mut bytes=ip.octets().to_vec();bytes.extend_from_slice(&port.to_be_bytes());for i in (0..32).step_by(2){bytes.push(u8::from_str_radix(&key[i..i+2],16).ok()?)}Some(format!("CS1-{}",URL_SAFE_NO_PAD.encode(bytes)))
}
pub fn private_ip(ip:Ipv4Addr)->bool{ip.is_private()||ip.is_link_local()}
pub fn local_ip()->Option<Ipv4Addr>{let s=UdpSocket::bind("0.0.0.0:0").ok()?;s.connect("192.0.2.1:80").ok()?;match s.local_addr().ok()?.ip(){std::net::IpAddr::V4(ip) if private_ip(ip)=>Some(ip),_=>None}}
pub fn load(path:&Path)->Result<Library,String>{
 if path.exists(){let data:Library=serde_json::from_slice(&fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 if !valid_id(&data.server_id)||data.key.len()!=32||!data.key.bytes().all(|b|b.is_ascii_hexdigit())||data.shows.len()>500||data.shows.iter().any(|r|!valid_id(&r.id)||r.revision==0||!valid_show(&r.show)){return Err("Invalid library; original left unchanged.".into())}return Ok(data)}
 let data=Library{server_id:id(),key:new_key(),shows:vec![]};save(path,&data)?;Ok(data)
}
pub fn save(path:&Path,data:&Library)->Result<(),String>{
 let payload=serde_json::to_vec(data).map_err(|e|e.to_string())?;if payload.len()>MAX_BYTES-1024{return Err("Library exceeds 8 MB".into())}
 let parent=path.parent().ok_or("Invalid path")?;fs::create_dir_all(parent).map_err(|e|e.to_string())?;
 if path.exists(){fs::copy(path,path.with_extension("bak")).map_err(|e|e.to_string())?;}
 let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;tmp.write_all(&payload).map_err(|e|e.to_string())?;tmp.as_file().sync_all().map_err(|e|e.to_string())?;tmp.persist(path).map_err(|e|e.to_string())?;Ok(())
}
pub fn publish(data:&mut Library,path:&Path,mut p:Publish)->Result<Record,(u16,String)>{
 if p.server_id!=data.server_id||!valid_id(&p.id)||!valid_show(&p.show){return Err((400,"Invalid show or server identity".into()))}
 let index=data.shows.iter().position(|r|r.id==p.id);let revision=index.map(|i|data.shows[i].revision).unwrap_or(0);
 if revision!=p.expected_revision{return Err((409,"Newer revision exists; reload or keep a separate copy.".into()))}
 if let Some(i)=index{if p.show.scene_names.is_none(){p.show.scene_names=data.shows[i].show.scene_names.clone();}if p.show.scene_plan.is_none(){p.show.scene_plan=data.shows[i].show.scene_plan.clone();}if p.show.act_count.is_none(){p.show.act_count=data.shows[i].show.act_count.map(|n|n.max(required_acts(&p.show)));}if p.show.live_sync.is_none(){p.show.live_sync=data.shows[i].show.live_sync;}}
 if !valid_show(&p.show){return Err((400,"Invalid merged scene plan or act count".into()))}
 if let Some(i)=index{if data.shows[i].show==p.show{return Ok(data.shows[i].clone())}}
 if revision>=2147483647||index.is_none()&&data.shows.len()>=500{return Err((400,"Library or revision limit reached".into()))}
 let record=Record{id:p.id,revision:revision+1,show:p.show};let mut next=data.clone();if let Some(i)=index{next.shows[i]=record.clone()}else{next.shows.push(record.clone())}
 save(path,&next).map_err(|e|(500,e))?;*data=next;Ok(record)
}
pub fn start_server(data:Arc<Mutex<Library>>,path:PathBuf,port:u16)->Result<(),String>{
 let server=Server::http(("0.0.0.0",port)).map_err(|e|e.to_string())?;
 std::thread::spawn(move||{for mut req in server.incoming_requests(){
 let remote_ok=req.remote_addr().is_some_and(|a|match a.ip(){std::net::IpAddr::V4(ip)=>private_ip(ip)||ip.is_loopback(),_=>false});
 let valid_key={let d=data.lock().unwrap();req.headers().iter().find(|h|h.field.equiv("X-CueSheet-Key")).is_some_and(|h|bool::from(h.value.as_str().as_bytes().ct_eq(d.key.as_bytes())))};
 let (status,value)=if !remote_ok||!valid_key{(401,serde_json::json!({"error":"Pairing key rejected"}))}
 else if req.url()!="/api/shows"{(404,serde_json::json!({"error":"Not found"}))}
 else if req.method()==&Method::Get{let d=data.lock().unwrap();(200,serde_json::json!({"serverId":d.server_id,"shows":d.shows,"syncProtocol":5}))}
 else if req.method()==&Method::Post{
  let valid_len=req.body_length().is_some_and(|n|n>0&&n<=MAX_BYTES);
  if !valid_len{(400,serde_json::json!({"error":"Invalid size"}))}else{let mut bytes=Vec::new();let read=std::io::Read::take(req.as_reader(),(MAX_BYTES+1) as u64).read_to_end(&mut bytes);
   if read.is_err()||bytes.len()>MAX_BYTES{(400,serde_json::json!({"error":"Invalid body"}))}else{match serde_json::from_slice::<serde_json::Value>(&bytes){Ok(value)=>{let mut d=data.lock().unwrap();if value.get("merge").and_then(|v|v.as_bool())==Some(true){match serde_json::from_value::<MergeRequest>(value){Ok(p)=>match merge_publish(&mut d,&path,p){Ok(MergeOutcome::Synced(r))=>(200,serde_json::json!({"serverId":d.server_id,"record":r})),Ok(MergeOutcome::Conflicts{record,conflicts})=>(200,serde_json::json!({"serverId":d.server_id,"record":record,"conflicts":conflicts})),Err((code,error))=>(code,serde_json::json!({"error":error}))},Err(_)=>(400,serde_json::json!({"error":"Invalid merge request"}))}}else{match serde_json::from_value::<Publish>(value){Ok(p)=>match publish(&mut d,&path,p){Ok(r)=>(200,serde_json::json!({"serverId":d.server_id,"record":r})),Err((code,error))=>(code,serde_json::json!({"error":error}))},Err(_)=>(400,serde_json::json!({"error":"Invalid JSON"}))}}},Err(_)=>(400,serde_json::json!({"error":"Invalid JSON"}))}}}
 }else{(405,serde_json::json!({"error":"Method not allowed"}))};
 let response=Response::from_string(value.to_string()).with_status_code(StatusCode(status)).with_header(Header::from_bytes("Content-Type","application/json").unwrap()).with_header(Header::from_bytes("Cache-Control","no-store").unwrap());let _=req.respond(response);
 }});Ok(())
}
use std::io::Read;
#[cfg(test)]mod tests{use super::*;
 #[test]fn named_scene_move_and_legacy_publish(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("library.json");let mut d=load(&path).unwrap();let mut s=Show{name:"Test".into(),position_type:"Spot".into(),quantity:2,..Default::default()};add_cue(&mut s,1,SceneId::parse("1").unwrap());add_cue(&mut s,2,SceneId::parse("1").unwrap());s.cues[0].trigger="move me".into();s.scene_names=Some(BTreeMap::from([("2/1".into(),"Finale".into())]));assert!(move_cue(&mut s,0,1));assert_eq!(s.cues[1].act,2);assert_eq!(s.cues[1].trigger,"move me");assert!(valid_show(&s));let key=id();let server_id=d.server_id.clone();let first=publish(&mut d,&path,Publish{id:key.clone(),expected_revision:0,server_id:server_id.clone(),show:s.clone()}).unwrap();assert_eq!(first.show.scene_names,s.scene_names);s.scene_names=None;let legacy=publish(&mut d,&path,Publish{id:key.clone(),expected_revision:1,server_id:server_id.clone(),show:s.clone()}).unwrap();assert_eq!(legacy.show.scene_names,first.show.scene_names);s.scene_names=Some(BTreeMap::new());let cleared=publish(&mut d,&path,Publish{id:key,expected_revision:1,server_id,show:s}).unwrap();assert!(cleared.show.scene_names.unwrap().is_empty());}
 #[test]fn http_wire_roundtrip(){use std::net::{TcpListener,TcpStream};let dir=tempfile::tempdir().unwrap();let path=dir.path().join("library.json");let d=load(&path).unwrap();let key=d.key.clone();let server_id=d.server_id.clone();let listener=TcpListener::bind("127.0.0.1:0").unwrap();let port=listener.local_addr().unwrap().port();drop(listener);let data=Arc::new(Mutex::new(d));start_server(data,path,port).unwrap();let request=|method:&str,token:&str,body:&str|{let mut sock=TcpStream::connect(("127.0.0.1",port)).unwrap();sock.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();write!(sock,"{method} /api/shows HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nX-CueSheet-Key: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();let mut response=String::new();sock.read_to_string(&mut response).unwrap();response};assert!(request("GET","bad","").starts_with("HTTP/1.1 401"));let mut show=Show{name:"Test".into(),position_type:"Spot".into(),quantity:2,scene_names:Some(BTreeMap::from([("1/1".into(),"Village".into())])),..Default::default()};add_cue(&mut show,1,SceneId::parse("1").unwrap());let body=serde_json::json!({"serverId":server_id,"id":id(),"expectedRevision":0,"show":show}).to_string();assert!(request("POST",&key,&body).starts_with("HTTP/1.1 200"));assert!(request("GET",&key,"").contains("Village"));assert!(request("POST",&key,&body).starts_with("HTTP/1.1 409"));}
 #[test]fn act_intermission(){let mut s=Show{quantity:1,..Default::default()};add_cue(&mut s,1,SceneId::parse("1").unwrap());add_cue(&mut s,1,SceneId::parse("2").unwrap());add_cue(&mut s,2,SceneId::parse("1").unwrap());let(mut p,mut pause)=(0,false);step_next(&s.cues,&mut p,&mut pause);assert_eq!((p,pause),(1,false));step_next(&s.cues,&mut p,&mut pause);assert_eq!((p,pause),(1,true));step_next(&s.cues,&mut p,&mut pause);assert_eq!((p,pause),(2,false));step_back(&s.cues,&mut p,&mut pause);assert_eq!((p,pause),(1,true));step_back(&s.cues,&mut p,&mut pause);assert_eq!((p,pause),(1,false));}
 #[test]fn scene_catalogue_wire(){let ids=["7","7A","7B","8","9","10"];let v:Vec<_>=ids.iter().map(|s|SceneId::parse(s).unwrap()).collect();assert!(v.windows(2).all(|w|w[0]<w[1]));assert!(SceneId::parse("7/A").is_none());assert_eq!(serde_json::to_string(&v[0]).unwrap(),"7");assert_eq!(serde_json::to_string(&v[1]).unwrap(),"\"7A\"");let mut s=Show{name:"Test".into(),position_type:"Spot".into(),quantity:1,scene_plan:Some(vec![SceneSection{act:1,scene:v[1]},SceneSection{act:1,scene:v[2]}]),..Default::default()};add_cue(&mut s,1,v[1]);assert!(valid_show(&s));let round:Show=serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();assert_eq!(s,round);s.cues.clear();assert_eq!(scene_plan(&s).len(),2);assert!(valid_show(&s));}
 #[test]fn act_count_wire_and_legacy(){let mut s=Show{name:"Test".into(),position_type:"Spot".into(),quantity:1,act_count:Some(3),..Default::default()};assert_eq!(act_count(&s),3);let json=serde_json::to_string(&s).unwrap();assert!(json.contains("\"actCount\":3"));let round:Show=serde_json::from_str(&json).unwrap();assert_eq!(round.act_count,Some(3));let dir=tempfile::tempdir().unwrap();let path=dir.path().join("library.json");let mut d=load(&path).unwrap();let server_id=d.server_id.clone();let key=id();let first=publish(&mut d,&path,Publish{id:key.clone(),expected_revision:0,server_id:server_id.clone(),show:s.clone()}).unwrap();s.act_count=None;assert_eq!(publish(&mut d,&path,Publish{id:key,expected_revision:first.revision,server_id,show:s.clone()}).unwrap().show.act_count,Some(3));add_cue(&mut s,2,SceneId::parse("7A").unwrap());assert_eq!(act_count(&s),2);s.act_count=Some(1);assert!(!valid_show(&s));}
 #[test]fn entrance_geometry_and_wire(){for (i,e) in Entrance::ALL.into_iter().enumerate(){let(a,b)=e.arrow();assert!((0.24..0.76).contains(&b[0])&&(0.24..0.70).contains(&b[1]));if i==2||i==3{assert!(a[1]>0.70&&a[1]>b[1]);}assert_eq!(serde_json::from_str::<Entrance>(&serde_json::to_string(&e).unwrap()).unwrap(),e);}assert!(Entrance::StageLeft.arrow().0[0]>0.76);assert!(Entrance::StageRight.arrow().0[0]<0.24);assert_eq!(serde_json::to_string(&Entrance::AuditoriumLeft).unwrap(),"\"auditoriumLeft\"");let mut s=Show{name:"Test".into(),position_type:"Spot".into(),quantity:1,..Default::default()};add_cue(&mut s,1,SceneId::parse("1").unwrap());assert!(!serde_json::to_string(&s).unwrap().contains("entrance"));s.cues[0].entrance=Some(Entrance::StageLeft);let round:Show=serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();assert_eq!(round,s);}
 #[test]fn variable_defaults_are_snapshots(){let mut s=Show{name:"Test".into(),position_type:"Follow Spot".into(),quantity:2,crew:Some(BTreeMap::from([("1".into(),CrewSlot{name:"Spot 1".into(),person:String::new(),fields:spot_fields(),defaults:BTreeMap::from([("Edge".into(),"Soft".into()),("Shot size".into(),"Full body".into())])}),("2".into(),CrewSlot{name:"Spot 2".into(),person:String::new(),fields:spot_fields(),defaults:BTreeMap::from([("Edge".into(),"Hard".into())])})])),..Default::default()};add_cue(&mut s,1,SceneId::parse("1").unwrap());assert_eq!(s.cues[0].positions["1"].values["Edge"],"Soft");assert_eq!(s.cues[0].positions["2"].values["Edge"],"Hard");assert!(!assigned(&s.cues[0].positions["1"]));s.crew.as_mut().unwrap().get_mut("1").unwrap().defaults.insert("Edge".into(),"Hard".into());add_cue(&mut s,1,SceneId::parse("1").unwrap());assert_eq!(s.cues[0].positions["1"].values["Edge"],"Soft");assert_eq!(s.cues[1].positions["1"].values["Edge"],"Hard");assert!(valid_show(&s));assert_eq!(serde_json::from_str::<Show>(&serde_json::to_string(&s).unwrap()).unwrap(),s);let slot=s.crew.as_mut().unwrap().get_mut("1").unwrap();slot.fields.remove("Edge");slot.clean_defaults();assert!(!slot.defaults.contains_key("Edge"));assert!(valid_show(&s));let legacy:CrewSlot=serde_json::from_str(r#"{"name":"Spot","person":"","fields":{}}"#).unwrap();assert!(legacy.defaults.is_empty());}
 #[test]fn crew_roles_and_variables(){let mut s=Show{name:"Test".into(),position_type:"Follow Spot".into(),quantity:3,crew:Some(BTreeMap::from([("3".into(),CrewSlot{name:"Flys".into(),person:"Alex".into(),fields:parse_fields("Bar=1,2; Direction=In,Out").unwrap(),defaults:BTreeMap::new()})])),..Default::default()};for a in [1,1,2]{add_cue(&mut s,a,SceneId::parse("1").unwrap());}s.cues[0].positions.get_mut("1").unwrap().assigned=Some(true);s.cues[0].positions.get_mut("1").unwrap().values.insert("Edge".into(),"Soft".into());s.cues[1].positions.get_mut("3").unwrap().assigned=Some(true);s.cues[1].positions.get_mut("3").unwrap().action="Fly in".into();s.cues[2].positions.get_mut("1").unwrap().assigned=Some(true);assert_eq!(role_events(&s,1),vec![0,3,4,6]);assert_eq!(role_events(&s,3),vec![2,3,6]);let(mut p,mut pause)=(0,false);role_normalize(&s,3,&mut p,&mut pause);assert_eq!((p,pause),(1,false));role_step(&s,3,&mut p,&mut pause,true,true);assert_eq!((p,pause),(1,true));role_step(&s,3,&mut p,&mut pause,true,true);assert_eq!((p,pause),(3,false));assert!(valid_show(&s));assert_eq!(serde_json::from_str::<Show>(&serde_json::to_string(&s).unwrap()).unwrap(),s);assert!(parse_fields("Edge=Soft,Soft").is_none());assert_eq!(crew_name(&s,3),"Flys · Alex");}
 #[test]fn code(){assert_eq!(pairing_code("192.168.1.10".parse().unwrap(),8765,"00112233445566778899aabbccddeeff").unwrap(),"CS1-wKgBCiI9ABEiM0RVZneImaq7zN3u_w");assert!(pairing_code("8.8.8.8".parse().unwrap(),8765,"00112233445566778899aabbccddeeff").is_none());}
 #[test]fn revisions_and_inheritance(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("library.json");let mut d=load(&path).unwrap();let mut s=Show{name:"Test".into(),position_type:"Follow Spot".into(),quantity:2,..Default::default()};add_cue(&mut s,1,SceneId::parse("1").unwrap());s.cues[0].positions.get_mut("2").unwrap().action="On comics".into();add_cue(&mut s,1,SceneId::parse("2").unwrap());assert_eq!(s.cues[1].positions["2"].action,"On comics");assert_eq!(s.cues[1].trigger,"");let key=id();let p=||Publish{id:key.clone(),expected_revision:0,server_id:d.server_id.clone(),show:s.clone()};let first=p();let stale=p();assert_eq!(publish(&mut d,&path,first).unwrap().revision,1);assert_eq!(publish(&mut d,&path,stale).unwrap_err().0,409);assert_eq!(load(&path).unwrap().shows,d.shows);}
}
