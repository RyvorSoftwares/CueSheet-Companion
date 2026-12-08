use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, net::{Ipv4Addr, UdpSocket}, path::{Path,PathBuf}, sync::{Arc,Mutex}, time::{SystemTime,UNIX_EPOCH}};
use subtle::ConstantTimeEq;
use tiny_http::{Header,Method,Response,Server,StatusCode};

pub const MAX_BYTES:usize=8*1024*1024;
pub const PORT:u16=8765;
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
pub struct Position { pub action:String,pub notes:String }
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Cue {pub act:u32,pub scene:u32,pub trigger:String,pub positions:BTreeMap<String,Position>}
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct Show {pub name:String,pub show_year:String,pub show_type:String,pub position_type:String,pub quantity:u32,#[serde(skip_serializing_if="Option::is_none")] pub created_at:Option<u64>,pub cues:Vec<Cue>}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Record {pub id:String,pub revision:u32,pub show:Show}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Library {pub server_id:String,pub key:String,pub shows:Vec<Record>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Publish {pub id:String,pub expected_revision:u32,pub server_id:String,pub show:Show}
pub fn id()->String {uuid::Uuid::new_v4().to_string()}
pub fn now()->u64 {SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()}
fn valid_id(s:&str)->bool{uuid::Uuid::parse_str(s).map(|u|u.to_string()==s).unwrap_or(false)}
fn text(s:&str,n:usize)->bool{s.chars().count()<=n}
pub fn valid_show(s:&Show)->bool {
 if s.name.trim().is_empty()||s.position_type.trim().is_empty()||!text(&s.name,512)||!text(&s.position_type,128)||!text(&s.show_type,512)||!text(&s.show_year,16)||!(1..=24).contains(&s.quantity)||s.cues.len()>5000||s.created_at.is_some_and(|n|n>253402300799){return false}
 let mut previous=(0,0);
 for c in &s.cues {let section=(c.act,c.scene);if !(1..=999).contains(&c.act)||!(1..=999).contains(&c.scene)||section<previous||!text(&c.trigger,8192)||c.positions.len()>24{return false}previous=section;
 for (k,v) in &c.positions{if !k.parse::<u32>().is_ok_and(|n|(1..=24).contains(&n)&&n.to_string()==*k)||!text(&v.action,8192)||!text(&v.notes,8192){return false}}
 }true
}
pub fn add_cue(s:&mut Show,act:u32,scene:u32){let mut positions=BTreeMap::new();for i in 1..=s.quantity.min(24){let key=i.to_string();let action=s.cues.iter().rev().filter(|c|(c.act,c.scene)<=(act,scene)).filter_map(|c|c.positions.get(&key)).find(|p|!p.action.is_empty()).map(|p|p.action.clone()).unwrap_or_default();positions.insert(key,Position{action,notes:String::new()});}s.cues.push(Cue{act,scene,trigger:String::new(),positions});s.cues.sort_by_key(|c|(c.act,c.scene));}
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
pub fn publish(data:&mut Library,path:&Path,p:Publish)->Result<Record,(u16,String)>{
 if p.server_id!=data.server_id||!valid_id(&p.id)||!valid_show(&p.show){return Err((400,"Invalid show or server identity".into()))}
 let index=data.shows.iter().position(|r|r.id==p.id);let revision=index.map(|i|data.shows[i].revision).unwrap_or(0);
 if revision!=p.expected_revision{return Err((409,"Newer revision exists; reload or keep a separate copy.".into()))}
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
 else if req.method()==&Method::Get{let d=data.lock().unwrap();(200,serde_json::json!({"serverId":d.server_id,"shows":d.shows}))}
 else if req.method()==&Method::Post{
  let valid_len=req.body_length().is_some_and(|n|n>0&&n<=MAX_BYTES);
  if !valid_len{(400,serde_json::json!({"error":"Invalid size"}))}else{let mut bytes=Vec::new();let read=std::io::Read::take(req.as_reader(),(MAX_BYTES+1) as u64).read_to_end(&mut bytes);
   if read.is_err()||bytes.len()>MAX_BYTES{(400,serde_json::json!({"error":"Invalid body"}))}else{match serde_json::from_slice::<Publish>(&bytes){Ok(p)=>{let mut d=data.lock().unwrap();match publish(&mut d,&path,p){Ok(r)=>(200,serde_json::json!({"serverId":d.server_id,"record":r})),Err((code,error))=>(code,serde_json::json!({"error":error}))}},Err(_)=>(400,serde_json::json!({"error":"Invalid JSON"}))}}}
 }else{(405,serde_json::json!({"error":"Method not allowed"}))};
 let response=Response::from_string(value.to_string()).with_status_code(StatusCode(status)).with_header(Header::from_bytes("Content-Type","application/json").unwrap()).with_header(Header::from_bytes("Cache-Control","no-store").unwrap());let _=req.respond(response);
 }});Ok(())
}
use std::io::Read;
#[cfg(test)]mod tests{use super::*;
 #[test]fn code(){assert_eq!(pairing_code("192.168.1.10".parse().unwrap(),8765,"00112233445566778899aabbccddeeff").unwrap(),"CS1-wKgBCiI9ABEiM0RVZneImaq7zN3u_w");assert!(pairing_code("8.8.8.8".parse().unwrap(),8765,"00112233445566778899aabbccddeeff").is_none());}
 #[test]fn revisions_and_inheritance(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("library.json");let mut d=load(&path).unwrap();let mut s=Show{name:"Test".into(),position_type:"Follow Spot".into(),quantity:2,..Default::default()};add_cue(&mut s,1,1);s.cues[0].positions.get_mut("2").unwrap().action="On comics".into();add_cue(&mut s,1,2);assert_eq!(s.cues[1].positions["2"].action,"On comics");assert_eq!(s.cues[1].trigger,"");let key=id();let p=||Publish{id:key.clone(),expected_revision:0,server_id:d.server_id.clone(),show:s.clone()};let first=p();let stale=p();assert_eq!(publish(&mut d,&path,first).unwrap().revision,1);assert_eq!(publish(&mut d,&path,stale).unwrap_err().0,409);assert_eq!(load(&path).unwrap().shows,d.shows);}
}
