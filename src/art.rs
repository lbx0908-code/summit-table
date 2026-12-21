use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;
use tiny_skia::{FillRule,Paint,PathBuilder,Pixmap,Rect,Stroke,Transform};

pub const WIDTH:usize=1280;
pub const HEIGHT:usize=960;
pub const GOLD:u32=0xf2c27b;
pub const LIGHT:u32=0xffe9bd;
pub const CREAM:u32=0xfff6e6;
pub const QUIET:u32=0xd0c4b5;
pub const RED:u32=0xf07861;
pub const INK:u32=0x140f11;
pub const MINT:u32=0x9ee3c4;

pub fn mix(first:u32,second:u32,weight:f32)->u32{
    let factor=(weight.clamp(0.,1.)*256.) as u32;
    let band=|shift:u32| ((((first>>shift)&255)*(256-factor)+((second>>shift)&255)*factor)>>8)<<shift;
    band(16)|band(8)|band(0)
}
pub fn shade(color:u32,light:f32)->u32{
    if light<1.{mix(0,color,light)}else{mix(color,0xffefcd,light-1.)}
}
pub fn smooth(value:f32)->f32{
    let progress=value.clamp(0.,1.);
    progress*progress*(3.-2.*progress)
}
fn brush(color:u32,opacity:u8)->Paint<'static>{
    let mut paint=Paint::default();
    paint.set_color_rgba8((color>>16) as u8,(color>>8) as u8,color as u8,opacity);
    paint.anti_alias=true;paint
}
pub struct Painter{
    pub buffer:Pixmap,
    font:Font,serif:Option<Font>,
    cache:HashMap<(char,u16,bool),(Metrics,Vec<u8>)>,
}
impl Painter{
    pub fn new()->Self{
        let font=Font::from_bytes(include_bytes!("../assets/scoreboard.ttf") as &[u8],FontSettings::default()).unwrap();
        let serif=std::fs::read("/System/Library/Fonts/Supplemental/Georgia Bold.ttf").ok().and_then(|bytes|Font::from_bytes(bytes,FontSettings::default()).ok());
        Self{buffer:Pixmap::new(WIDTH as u32,HEIGHT as u32).unwrap(),font,serif,cache:HashMap::new()}
    }
    pub fn rect(&mut self,left:f32,top:f32,width:f32,height:f32,color:u32,opacity:u8){
        if let Some(area)=Rect::from_xywh(left,top,width,height){self.buffer.fill_rect(area,&brush(color,opacity),Transform::identity(),None);}
    }
    pub fn oval(&mut self,cx:f32,cy:f32,wide:f32,high:f32,color:u32,opacity:u8){
        if let Some(shape)=Rect::from_xywh(cx-wide,cy-high,wide*2.,high*2.).and_then(PathBuilder::from_oval){
            self.buffer.fill_path(&shape,&brush(color,opacity),FillRule::Winding,Transform::identity(),None);
        }
    }
    pub fn polygon(&mut self,points:&[(f32,f32)],color:u32,opacity:u8){
        let mut shape=PathBuilder::new();shape.move_to(points[0].0,points[0].1);
        for &(px,py) in &points[1..]{shape.line_to(px,py);}
        shape.close();
        if let Some(outline)=shape.finish(){self.buffer.fill_path(&outline,&brush(color,opacity),FillRule::Winding,Transform::identity(),None);}
    }
    pub fn line(&mut self,points:&[(f32,f32)],width:f32,color:u32,opacity:u8){
        let mut shape=PathBuilder::new();shape.move_to(points[0].0,points[0].1);
        for &(px,py) in &points[1..]{shape.line_to(px,py);}
        if let Some(path)=shape.finish(){self.buffer.stroke_path(&path,&brush(color,opacity),&Stroke{width,..Default::default()},Transform::identity(),None);}
    }
    pub fn fade(&mut self,left:i32,top:i32,width:i32,height:i32,color:u32,from:u8,to:u8,across:bool){
        let count=if across{width}else{height};
        for offset in 0..count{
            let alpha=(from as i32+(to as i32-from as i32)*offset/count) as u8;
            if across{self.rect((left+offset) as f32,top as f32,1.,height as f32,color,alpha);}
            else{self.rect(left as f32,(top+offset) as f32,width as f32,1.,color,alpha);}
        }
    }
    pub fn plaque(&mut self,left:f32,top:f32,width:f32,height:f32,edge:u32,bg:u32,opacity:u8){
        let corners=|pad:f32|{
            let cut=9.;let right=left+width-pad;let bottom=top+height-pad;
            let left=left+pad;let top=top+pad;
            [(left+cut,top),(right-cut,top),(right,top+cut),(right,bottom-cut),(right-cut,bottom),(left+cut,bottom),(left,bottom-cut),(left,top+cut)]
        };
        self.polygon(&corners(0.),edge,opacity);
        self.polygon(&corners(1.5),bg,255);
        self.rect(left+12.,top+2.,width-24.,1.,LIGHT,58);
    }
    pub fn measure(&self,text:&str,size:u16,display:bool)->i32{
        text.chars().map(|glyph|{
            let face=if display&&glyph.is_ascii(){self.serif.as_ref().unwrap_or(&self.font)}else{&self.font};
            face.metrics(glyph,size as f32).advance_width.round() as i32
        }).sum()
    }
    pub fn text(&mut self,left:i32,baseline:i32,text:&str,size:u16,color:u32){
        self.letters(left,baseline,text,size,color,false);
    }
    pub fn letters(&mut self,left:i32,baseline:i32,text:&str,size:u16,color:u32,display:bool){
        let mut cursor=left;let width=self.buffer.width() as i32;let height=self.buffer.height() as i32;
        let pixels=self.buffer.data_mut();
        for glyph in text.chars(){
            let use_serif=display&&glyph.is_ascii();
            let face=if use_serif{self.serif.as_ref().unwrap_or(&self.font)}else{&self.font};
            let (metrics,coverage)=self.cache.entry((glyph,size,use_serif)).or_insert_with(||face.rasterize(glyph,size as f32));
            let start=cursor+metrics.xmin;let top=baseline-metrics.height as i32-metrics.ymin;
            for row in 0..metrics.height{
                let py=top+row as i32;if !(0..height).contains(&py){continue;}
                for column in 0..metrics.width{
                    let px=start+column as i32;if !(0..width).contains(&px){continue;}
                    let alpha=coverage[row*metrics.width+column] as u32;if alpha==0{continue;}
                    let offset=((py*width+px)*4) as usize;
                    for (component,shift) in [16,8,0].iter().enumerate(){
                        pixels[offset+component]=(((color>>shift&255)*alpha+pixels[offset+component] as u32*(255-alpha)+127)/255) as u8;
                    }
                    pixels[offset+3]=255;
                }
            }
            cursor+=metrics.advance_width.round() as i32;
        }
    }
    pub fn mid(&mut self,center:i32,baseline:i32,text:&str,size:u16,color:u32){
        self.text(center-self.measure(text,size,false)/2,baseline,text,size,color);
    }
    pub fn right(&mut self,right:i32,baseline:i32,text:&str,size:u16,color:u32){
        self.text(right-self.measure(text,size,false),baseline,text,size,color);
    }
    pub fn display(&mut self,center:i32,baseline:i32,text:&str,size:u16,color:u32){
        self.letters(center-self.measure(text,size,true)/2,baseline,text,size,color,true);
    }
    pub fn button(&mut self,left:i32,top:i32,width:i32,title:&str,active:bool,enabled:bool){
        let edge=if active{LIGHT}else if enabled{0x9c7750}else{0x403337};
        let fill=if active{0xe8a449}else if enabled{0x1b1920}else{0x151417};
        self.plaque(left as f32,top as f32,width as f32,72.,edge,fill,235);
        if active{
            self.fade(left+7,top+4,width-14,57,0xffe6a2,224,0,false);
            self.rect((left+12) as f32,(top+68) as f32,(width-24) as f32,2.,0xffdc91,220);
        }
        let size=if self.measure(title,29,false)>width-24{24}else{29};
        self.mid(left+width/2,top+46,title,size,if active{0x281304}else if enabled{CREAM}else{0x756b65});
    }
    pub fn emblem(&mut self,cx:f32,cy:f32,radius:f32,color:u32){
        let mut ring=Vec::new();
        for step in 0..=48{let angle=step as f32*std::f32::consts::TAU/48.;ring.push((cx+radius*angle.cos(),cy+radius*angle.sin()));}
        self.line(&ring,1.7,color,255);
        let point=|across:f32,up:f32|(cx+across*radius,cy+up*radius);
        self.line(&[point(-0.77,0.31),point(-0.23,-0.39),point(0.05,-0.02),point(0.28,-0.25),point(0.77,0.31)],radius*0.11,color,255);
        self.line(&[point(-0.42,0.48),point(0.42,0.48)],1.6,color,255);
    }
}
