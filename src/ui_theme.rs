//! CueSheet's shared visual language, matching the iPad v1.13+ semantic palette.
use eframe::egui::{self, Color32, FontId, TextStyle};
pub const PAD:i8=16;
pub const GAP:f32=12.;
pub const RADIUS:u8=8;
pub const CONTROL:f32=44.;
pub const FIELD:f32=48.;
pub const NAV:f32=60.;
#[derive(Clone,Copy)]
pub struct Palette{pub canvas:Color32,pub surface:Color32,pub raised:Color32,pub ink:Color32,pub muted:Color32,pub accent:Color32,pub border:Color32}
fn rgb(c:u32)->Color32{Color32::from_rgb((c>>16) as u8,(c>>8) as u8,c as u8)}
pub fn primary_fill()->Color32{rgb(0x21676D)}
pub fn danger()->Color32{rgb(0xBC3041)}
pub fn palette(dark:bool)->Palette{if dark{Palette{canvas:rgb(0x141719),surface:rgb(0x202427),raised:rgb(0x2C3236),ink:rgb(0xF0F2F3),muted:rgb(0xB2B8BD),accent:rgb(0x7CD8CC),border:rgb(0x3C444A)}}else{Palette{canvas:rgb(0xF2F4F5),surface:rgb(0xFFFFFF),raised:rgb(0xE5EAEC),ink:rgb(0x20262B),muted:rgb(0x58636D),accent:rgb(0x17686D),border:rgb(0xC8D0D5)}}}
pub fn colors(ui:&egui::Ui)->Palette{palette(ui.visuals().dark_mode)}
pub fn apply(ctx:&egui::Context,dark:bool){
 let p=palette(dark);let mut style=(*ctx.style()).clone();let mut v=if dark{egui::Visuals::dark()}else{egui::Visuals::light()};
 v.override_text_color=Some(p.ink);v.panel_fill=p.canvas;v.window_fill=p.surface;v.extreme_bg_color=p.surface;v.faint_bg_color=p.raised;v.code_bg_color=p.raised;v.hyperlink_color=p.accent;v.error_fg_color=danger();v.window_stroke=egui::Stroke::new(1.,p.border);v.window_corner_radius=egui::CornerRadius::same(RADIUS);v.menu_corner_radius=egui::CornerRadius::same(RADIUS);
 v.selection.bg_fill=primary_fill();v.selection.stroke=egui::Stroke::new(1.,Color32::WHITE);
 for w in [&mut v.widgets.noninteractive,&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active,&mut v.widgets.open]{
  w.bg_fill=p.raised;w.weak_bg_fill=p.raised;w.bg_stroke=egui::Stroke::new(1.,p.border);w.fg_stroke=egui::Stroke::new(1.,p.ink);w.corner_radius=egui::CornerRadius::same(RADIUS);w.expansion=0.;
 }
 v.widgets.noninteractive.bg_fill=p.surface;v.widgets.noninteractive.weak_bg_fill=p.surface;v.widgets.noninteractive.fg_stroke=egui::Stroke::new(1.,p.muted);
 for w in [&mut v.widgets.hovered,&mut v.widgets.active,&mut v.widgets.open]{w.bg_stroke=egui::Stroke::new(1.,p.accent);}
 style.visuals=v;style.spacing.item_spacing=egui::vec2(GAP,GAP);style.spacing.button_padding=egui::vec2(12.,8.);style.spacing.interact_size=egui::vec2(44.,CONTROL);style.spacing.window_margin=egui::Margin::same(PAD);style.spacing.indent=0.;style.spacing.combo_width=180.;
 style.text_styles.insert(TextStyle::Heading,FontId::proportional(26.));style.text_styles.insert(TextStyle::Body,FontId::proportional(16.));style.text_styles.insert(TextStyle::Button,FontId::proportional(17.));style.text_styles.insert(TextStyle::Small,FontId::proportional(14.));
 ctx.set_style(style);
}
pub fn surface(p:Palette)->egui::Frame{egui::Frame::new().fill(p.surface).stroke(egui::Stroke::new(1.,p.border)).corner_radius(RADIUS).inner_margin(egui::Margin::same(PAD))}
pub fn panel(p:Palette)->egui::Frame{egui::Frame::new().fill(p.canvas).inner_margin(egui::Margin::same(PAD))}
pub fn section_title(ui:&mut egui::Ui,title:&str){ui.label(egui::RichText::new(title).size(14.).strong().color(colors(ui).muted));}
pub fn action(ui:&mut egui::Ui,label:&str)->egui::Response{ui.add(egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong()).fill(primary_fill()).stroke(egui::Stroke::NONE).min_size(egui::vec2(90.,CONTROL)))}
pub fn destructive(ui:&mut egui::Ui,label:&str)->egui::Response{ui.add(egui::Button::new(egui::RichText::new(label).color(Color32::WHITE)).fill(danger()).stroke(egui::Stroke::NONE).min_size(egui::vec2(90.,CONTROL)))}
/// Full-width, left-aligned disclosure rows. No nested egui indent or leading spacer.
pub fn disclosure(ui:&mut egui::Ui,id:egui::Id,title:&str,meta:&str,act:bool,open:bool)->egui::Response{
 let p=colors(ui);let (rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width().max(1.),if act{56.}else{48.}),egui::Sense::hover());
 let r=ui.interact(rect,id,egui::Sense::click());let painter=ui.painter();
 painter.rect(rect,RADIUS,if act||r.hovered(){p.raised}else{p.surface},egui::Stroke::new(1.,if r.hovered()||r.has_focus(){p.accent}else{p.border}),egui::StrokeKind::Inside);
 let y=rect.center().y;let right=rect.right()-12.;let left=rect.left()+12.;
 let meta_galley=painter.layout_no_wrap(meta.to_owned(),FontId::proportional(14.),p.muted);let meta_w=meta_galley.size().x;
 painter.text(egui::pos2(left,y),egui::Align2::LEFT_CENTER,if open{"▾"}else{"▸"},FontId::proportional(19.),p.accent);
 let text_rect=egui::Rect::from_min_max(egui::pos2(left+24.,rect.top()),egui::pos2((right-meta_w-12.).max(left+24.),rect.bottom()));
 painter.with_clip_rect(text_rect).text(egui::pos2(left+24.,y),egui::Align2::LEFT_CENTER,title,FontId::proportional(if act{20.}else{17.}),p.ink);
 painter.galley(egui::pos2(right-meta_w,y-meta_galley.size().y/2.),meta_galley,p.muted);
 r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,format!("{title}, {meta}, {}",if open{"expanded"}else{"collapsed"})));
 r.on_hover_text(title)
}
/// Cue content starts on the same left edge as all headings; drag affordance lives on the right.
pub fn cue_row(ui:&mut egui::Ui,id:egui::Id,title:&str,detail:&str,selected:bool,grip:&str)->(egui::Response,egui::Response,egui::Rect){
 let p=colors(ui);let width=ui.available_width().max(1.);let text_w=(width-64.).max(1.);let painter=ui.painter().clone();
 let title_g=painter.layout_no_wrap(title.to_owned(),FontId::proportional(17.),p.ink);
 let detail_g=painter.layout(detail.to_owned(),FontId::proportional(14.),p.muted,text_w);
 let detail_h=detail_g.size().y.min(42.);let height=(12.+title_g.size().y+4.+detail_h+12.).max(64.);
 let (rect,_)=ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::hover());
 let grip_rect=egui::Rect::from_min_max(egui::pos2((rect.right()-44.).max(rect.left()),rect.top()),rect.max);
 let row_rect=egui::Rect::from_min_max(rect.min,egui::pos2(grip_rect.left(),rect.bottom()));
 let r=ui.interact(row_rect,id,egui::Sense::click());let drag=ui.interact(grip_rect,id.with("drag"),egui::Sense::drag());
 painter.rect(rect,RADIUS,if selected||r.hovered()||drag.hovered(){p.raised}else{p.surface},egui::Stroke::new(if selected{2.}else{1.},if selected||r.has_focus(){p.accent}else{p.border}),egui::StrokeKind::Inside);
 let x=rect.left()+12.;let y=rect.top()+12.;let clip=egui::Rect::from_min_max(egui::pos2(x,y),egui::pos2((grip_rect.left()-8.).max(x),rect.bottom()-8.));let text_painter=painter.with_clip_rect(clip);
 let title_h=title_g.size().y;text_painter.galley(egui::pos2(x,y),title_g,p.ink);
 text_painter.with_clip_rect(egui::Rect::from_min_max(egui::pos2(x,y+title_h+4.),egui::pos2(clip.right(),(y+title_h+4.+detail_h).min(clip.bottom())))).galley(egui::pos2(x,y+title_h+4.),detail_g,p.muted);
 painter.text(grip_rect.center(),egui::Align2::CENTER_CENTER,grip,FontId::proportional(20.),p.muted);
 r.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::Button,true,selected,title));
 (r.on_hover_text(format!("{title}\n{detail}")),drag.on_hover_text("Drag to move cue").on_hover_cursor(egui::CursorIcon::Grab),rect)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn ipad_palette(){let d=palette(true);let l=palette(false);assert_eq!(d.canvas,rgb(0x141719));assert_eq!(d.surface,rgb(0x202427));assert_eq!(d.accent,rgb(0x7CD8CC));assert_eq!(l.canvas,rgb(0xF2F4F5));assert_eq!(l.accent,rgb(0x17686D));assert_eq!(primary_fill(),rgb(0x21676D));assert_eq!((PAD,GAP,RADIUS,CONTROL,FIELD,NAV),(16,12.,8,44.,48.,60.));}
 #[test]fn rows_share_edges(){let ctx=egui::Context::default();apply(&ctx,true);let _=ctx.run(egui::RawInput::default(),|ctx|{egui::CentralPanel::default().show(ctx,|ui|{let a=disclosure(ui,egui::Id::new("act"),"Act 1","1 scene",true,true);let b=disclosure(ui,egui::Id::new("scene"),"Scene 7A","1 cue",false,true);let (_,_,c)=cue_row(ui,egui::Id::new("cue"),"Cue 1","Follow Spot 1: On",false,"::");assert_eq!(a.rect.left(),b.rect.left());assert_eq!(b.rect.left(),c.left());assert_eq!(a.rect.right(),c.right());});});}
}

pub fn entrance_map(ui:&mut egui::Ui,entrance:Option<cuesheet_companion::Entrance>){
 let p=colors(ui);let width=ui.available_width().min(224.).max(40.);let height=112.;
 let (rect,_)=ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::hover());
 let painter=ui.painter();painter.rect(rect,RADIUS,p.surface,egui::Stroke::new(1.,p.border),egui::StrokeKind::Inside);
 let map=rect.shrink2(egui::vec2(6.,3.));let point=|x:f32,y:f32|egui::pos2(map.left()+x*map.width(),map.top()+y*map.height());
 let stage=egui::Rect::from_min_max(point(0.24,0.24),point(0.76,0.70));painter.rect(stage,2.,p.raised,egui::Stroke::new(1.5,p.border),egui::StrokeKind::Inside);
 painter.text(point(0.5,0.45),egui::Align2::CENTER_CENTER,"STAGE",FontId::proportional(12.),p.muted);
 painter.text(point(0.5,0.96),egui::Align2::CENTER_CENTER,"AUDIENCE",FontId::proportional(10.),p.muted);
 painter.text(point(0.5,0.10),egui::Align2::CENTER_CENTER,entrance.map(|e|e.label()).unwrap_or("No entrance selected"),FontId::proportional(14.),if entrance.is_some(){p.accent}else{p.muted});
 if let Some(e)=entrance{let(a,b)=e.arrow();let from=point(a[0],a[1]);let to=point(b[0],b[1]);let v=to-from;let u=v.normalized();let n=egui::vec2(-u.y,u.x);let stroke=egui::Stroke::new(3.,p.accent);painter.line_segment([from,to],stroke);painter.line_segment([to-u*10.+n*6.,to],stroke);painter.line_segment([to,to-u*10.-n*6.],stroke);}
}
