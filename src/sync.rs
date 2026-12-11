//! Three-way scene-level merge. No wall-clock comparison or last-writer-wins.
use super::*;
use serde_json::Value;
use std::collections::BTreeSet;
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct MergeRequest{pub id:String,pub server_id:String,pub expected_revision:u32,pub show:Show,#[serde(default)]pub base:Option<Show>,#[serde(default)]pub choices:BTreeMap<String,String>}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Conflict{pub key:String,pub title:String,pub local:Value,pub remote:Value}
#[derive(Debug)]
pub enum MergeOutcome{Synced(Record),Conflicts{record:Record,conflicts:Vec<Conflict>}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
struct Scene{planned:bool,name:Option<String>,cues:Vec<Cue>}
fn scenes(s:&Show)->BTreeMap<SceneSection,Scene>{
 let mut out=BTreeMap::new();
 for section in scene_plan(s){let key=format!("{}/{}",section.act,section.scene);out.insert(section,Scene{planned:true,name:s.scene_names.as_ref().and_then(|n|n.get(&key)).cloned(),cues:Vec::new()});}
 for cue in &s.cues{out.entry(SceneSection{act:cue.act,scene:cue.scene}).or_insert_with(||Scene{planned:true,name:None,cues:vec![]}).cues.push(cue.clone());}
 out
}
fn canonical(mut s:Show)->Show{let count=act_count(&s);s.scene_plan=Some(scene_plan(&s));s.scene_names=Some(s.scene_names.unwrap_or_default());s.act_count=Some(count);s.live_sync=Some(s.live_sync.unwrap_or(false));s.crew=Some(s.crew.unwrap_or_default());s}
struct Resolver<'a>{choices:&'a BTreeMap<String,String>,conflicts:Vec<Conflict>}
impl Resolver<'_>{
 fn choose<T:Clone+PartialEq+Serialize>(&mut self,key:&str,title:&str,b:&T,l:&T,r:&T)->T{
  if l==r||r==b{return l.clone()}if l==b{return r.clone()}
  self.conflicts.push(Conflict{key:key.into(),title:title.into(),local:serde_json::to_value(l).unwrap_or(Value::Null),remote:serde_json::to_value(r).unwrap_or(Value::Null)});
  if self.choices.get(key).is_some_and(|v|v=="remote"){r.clone()}else{l.clone()}
 }
}
pub fn merge(base:Option<&Show>,local:&Show,remote:&Show,choices:&BTreeMap<String,String>)->(Show,Vec<Conflict>){
 let l=canonical(local.clone());let r=canonical(remote.clone());
 if l==r{return(l,vec![])}
 let Some(base)=base else{let c=Conflict{key:"show".into(),title:"No shared revision — choose a starting version".into(),local:serde_json::to_value(&l).unwrap(),remote:serde_json::to_value(&r).unwrap()};return(if choices.get("show").is_some_and(|v|v=="remote"){r}else{l},vec![c])};
 let b=canonical(base.clone());let mut m=Resolver{choices,conflicts:vec![]};let mut out=b.clone();
 macro_rules! field {($f:ident,$key:literal,$title:literal)=>{out.$f=m.choose($key,$title,&b.$f,&l.$f,&r.$f);}}
 field!(name,"name","Show name");field!(show_year,"year","Show year");field!(show_type,"type","Show type");field!(position_type,"positionType","Position type");field!(quantity,"quantity","Number of positions");field!(created_at,"createdAt","Creation date");field!(act_count,"actCount","Number of acts");field!(live_sync,"liveSync","Live sync setting");field!(crew,"crew","Crew roles, people and variables");
 let (bs,ls,rs)=(scenes(&b),scenes(&l),scenes(&r));let keys:BTreeSet<_>=bs.keys().chain(ls.keys()).chain(rs.keys()).copied().collect();let mut plan=vec![];let mut names=BTreeMap::new();let mut cues=vec![];
 for section in keys{let key=format!("scene:{}/{}",section.act,section.scene);let title=format!("Act {} · Scene {}",section.act,section.scene);let selected=m.choose(&key,&title,&bs.get(&section).cloned(),&ls.get(&section).cloned(),&rs.get(&section).cloned());if let Some(scene)=selected{plan.push(section);if let Some(name)=scene.name{names.insert(format!("{}/{}",section.act,section.scene),name);}cues.extend(scene.cues);}}
 out.scene_plan=Some(plan);out.scene_names=Some(names);out.cues=cues;
 // A concurrent act-count reduction must not remove another device's new scenes.
 out.act_count=Some(act_count(&out));(out,m.conflicts)
}
pub fn merge_publish(data:&mut Library,path:&Path,p:MergeRequest)->Result<MergeOutcome,(u16,String)>{
 if p.server_id!=data.server_id||!valid_id(&p.id)||!valid_show(&p.show)||p.base.as_ref().is_some_and(|b|!valid_show(b))||p.choices.len()>10010||p.choices.values().any(|v|v!="local"&&v!="remote"){return Err((400,"Invalid merge request".into()))}
 let Some(current)=data.shows.iter().find(|r|r.id==p.id).cloned() else{
  if p.expected_revision!=0||p.base.is_some(){return Err((409,"The linked show no longer exists; local copy retained".into()))}
  return publish(data,path,Publish{id:p.id,expected_revision:0,server_id:p.server_id,show:canonical(p.show)}).map(MergeOutcome::Synced)
 };
 // Conflict decisions apply only to the exact remote revision displayed to the user.
 let empty=BTreeMap::new();let choices=if p.expected_revision==current.revision{&p.choices}else{&empty};
 let (merged,conflicts)=merge(p.base.as_ref(),&p.show,&current.show,choices);
 if conflicts.iter().any(|c|!choices.contains_key(&c.key)){return Ok(MergeOutcome::Conflicts{record:current,conflicts})}
 if !valid_show(&merged){return Err((400,"Merged show exceeds limits; both versions retained".into()))}
 publish(data,path,Publish{id:p.id,expected_revision:current.revision,server_id:p.server_id,show:merged}).map(MergeOutcome::Synced)
}
#[cfg(test)]mod tests{
 use super::*;
 fn show()->Show{let mut s=Show{name:"Test".into(),position_type:"Spot".into(),quantity:2,act_count:Some(2),live_sync:Some(true),..Default::default()};for(a,b)in [(1,"5"),(1,"7"),(2,"9")]{add_cue(&mut s,a,SceneId::parse(b).unwrap());}s}
 #[test]fn crew_merge(){let b=show();let(mut l,mut r)=(b.clone(),b.clone());l.crew=Some(BTreeMap::from([("1".into(),CrewSlot{name:"Follow Spot 1".into(),person:"Alex".into(),fields:spot_fields(),defaults:BTreeMap::new()})]));r.cues[1].positions.get_mut("1").unwrap().values.insert("Edge".into(),"Soft".into());let(m,c)=merge(Some(&b),&l,&r,&BTreeMap::new());assert!(c.is_empty());assert_eq!(m.crew,l.crew);assert_eq!(m.cues[1].positions["1"].values["Edge"],"Soft");}
 #[test]fn entrance_merge(){let b=show();let(mut l,mut r)=(b.clone(),b.clone());l.cues[1].entrance=Some(Entrance::AuditoriumLeft);r.cues[0].trigger="Desktop".into();let(m,c)=merge(Some(&b),&l,&r,&BTreeMap::new());assert!(c.is_empty());assert_eq!(m.cues[1].entrance,Some(Entrance::AuditoriumLeft));assert_eq!(m.cues[0].trigger,"Desktop");r.cues[1].entrance=Some(Entrance::StageRight);assert_eq!(merge(Some(&b),&l,&r,&BTreeMap::new()).1.len(),1);}
 #[test]fn independent_scenes(){let b=show();let(mut l,mut r)=(b.clone(),b.clone());l.cues[1].trigger="iPad".into();r.cues[0].trigger="Desktop 5".into();r.cues[2].trigger="Desktop 9".into();let(m,c)=merge(Some(&b),&l,&r,&BTreeMap::new());assert!(c.is_empty());assert_eq!(m.cues.iter().map(|c|c.trigger.as_str()).collect::<Vec<_>>(),vec!["Desktop 5","iPad","Desktop 9"]);}
 #[test]fn overlap_and_resolution(){let b=show();let(mut l,mut r)=(b.clone(),b.clone());l.cues[1].trigger="iPad".into();r.cues[1].trigger="Desktop".into();r.cues[2].trigger="Other".into();let(_,c)=merge(Some(&b),&l,&r,&BTreeMap::new());assert_eq!(c.len(),1);assert_eq!(c[0].key,"scene:1/7");let(m,_)=merge(Some(&b),&l,&r,&BTreeMap::from([(c[0].key.clone(),"remote".into())]));assert_eq!(m.cues[1].trigger,"Desktop");assert_eq!(m.cues[2].trigger,"Other");}
 #[test]fn deletion_and_addition(){let b=show();let(mut l,mut r)=(b.clone(),b.clone());l.cues.remove(1);r.cues[1].trigger="Changed".into();assert_eq!(merge(Some(&b),&l,&r,&BTreeMap::new()).1.len(),1);r=b.clone();add_cue(&mut r,2,SceneId::parse("10A").unwrap());let(m,c)=merge(Some(&b),&l,&r,&BTreeMap::new());assert!(c.is_empty());assert_eq!(m.cues.len(),3);assert!(scene_plan(&m).iter().any(|p|p.act==1&&p.scene.as_str()=="7"));}
 #[test]fn conflict_no_write_and_stale_choice(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("library.json");let mut d=load(&path).unwrap();let b=show();let key=id();let server=d.server_id.clone();let first=publish(&mut d,&path,Publish{id:key.clone(),expected_revision:0,server_id:server.clone(),show:b.clone()}).unwrap();let(mut l,mut r)=(b.clone(),b.clone());l.cues[1].trigger="iPad".into();r.cues[1].trigger="Desktop".into();let second=publish(&mut d,&path,Publish{id:key.clone(),expected_revision:first.revision,server_id:server.clone(),show:r}).unwrap();let request=|revision,choices|MergeRequest{id:key.clone(),server_id:server.clone(),expected_revision:revision,show:l.clone(),base:Some(b.clone()),choices};assert!(matches!(merge_publish(&mut d,&path,request(1,BTreeMap::from([("scene:1/7".into(),"local".into())]))).unwrap(),MergeOutcome::Conflicts{..}));assert_eq!(d.shows[0],second);assert!(matches!(merge_publish(&mut d,&path,request(2,BTreeMap::from([("scene:1/7".into(),"local".into())]))).unwrap(),MergeOutcome::Synced(_)));assert_eq!(d.shows[0].show.cues[1].trigger,"iPad");}
}
