use fontdue::{Font, FontSettings, Metrics};
use std::cell::RefCell;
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

#[inline(always)]
pub fn div255(value:u32)->u8{
    let t=value+128;
    ((t+(t>>8))>>8) as u8
}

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
    scale:f32,
    offset_x:f32,
    offset_y:f32,
    font:Font,serif:Option<Font>,
    cache:HashMap<(char,u16,bool),(Metrics,Vec<u8>)>,
    advances:RefCell<HashMap<(char,u16,bool),i32>>,
}
impl Painter{
    pub fn with_scale(scale:f32)->Self{
        let font=Font::from_bytes(include_bytes!("../assets/scoreboard.ttf") as &[u8],FontSettings::default()).unwrap();
        let serif=std::fs::read("/System/Library/Fonts/Supplemental/Georgia Bold.ttf").ok().and_then(|bytes|Font::from_bytes(bytes,FontSettings::default()).ok());
        let width=((WIDTH as f32*scale).round() as u32).max(1);
        let height=((HEIGHT as f32*scale).round() as u32).max(1);
        Self{
            buffer:Pixmap::new(width,height).unwrap(),
            scale,
            offset_x:0.,
            offset_y:0.,
            font,
            serif,
            cache:HashMap::with_capacity(512),
            advances:RefCell::new(HashMap::with_capacity(512)),
        }
    }
    #[inline]
    pub fn scale(&self)->f32{self.scale}
    #[inline]
    pub fn offset(&self)->(f32,f32){(self.offset_x,self.offset_y)}
    #[inline]
    pub fn pixel_width(&self)->u32{self.buffer.width()}
    #[inline]
    pub fn pixel_height(&self)->u32{self.buffer.height()}
    pub fn with_surface<R>(&mut self,mut target:Pixmap,scale:f32,offset:(f32,f32),f:impl FnOnce(&mut Self)->R)->(Pixmap,R){
        let prev_scale=self.scale;
        let prev_offset=(self.offset_x,self.offset_y);
        std::mem::swap(&mut self.buffer,&mut target);
        self.scale=scale;
        self.offset_x=offset.0;
        self.offset_y=offset.1;
        let result=f(self);
        std::mem::swap(&mut self.buffer,&mut target);
        self.scale=prev_scale;
        self.offset_x=prev_offset.0;
        self.offset_y=prev_offset.1;
        (target,result)
    }
    #[inline]
    fn transform(&self)->Transform{
        if self.scale==1.0 && self.offset_x==0.0 && self.offset_y==0.0{
            Transform::identity()
        }else{
            Transform::from_row(self.scale,0.,0.,self.scale,self.offset_x,self.offset_y)
        }
    }
    pub fn rect(&mut self,left:f32,top:f32,width:f32,height:f32,color:u32,opacity:u8){
        let s=self.scale;
        let x=left*s+self.offset_x;
        let y=top*s+self.offset_y;
        if let Some(area)=Rect::from_xywh(x,y,width*s,height*s){
            self.buffer.fill_rect(area,&brush(color,opacity),Transform::identity(),None);
        }
    }
    pub fn oval(&mut self,cx:f32,cy:f32,wide:f32,high:f32,color:u32,opacity:u8){
        let s=self.scale;
        let x=(cx-wide)*s+self.offset_x;
        let y=(cy-high)*s+self.offset_y;
        if let Some(shape)=Rect::from_xywh(x,y,wide*2.*s,high*2.*s).and_then(PathBuilder::from_oval){
            self.buffer.fill_path(&shape,&brush(color,opacity),FillRule::Winding,Transform::identity(),None);
        }
    }
    pub fn polygon(&mut self,points:&[(f32,f32)],color:u32,opacity:u8){
        let mut shape=PathBuilder::new();shape.move_to(points[0].0,points[0].1);
        for &(px,py) in &points[1..]{shape.line_to(px,py);}
        shape.close();
        if let Some(outline)=shape.finish(){self.buffer.fill_path(&outline,&brush(color,opacity),FillRule::Winding,self.transform(),None);}
    }
    pub fn line(&mut self,points:&[(f32,f32)],width:f32,color:u32,opacity:u8){
        let mut shape=PathBuilder::new();shape.move_to(points[0].0,points[0].1);
        for &(px,py) in &points[1..]{shape.line_to(px,py);}
        if let Some(path)=shape.finish(){self.buffer.stroke_path(&path,&brush(color,opacity),&Stroke{width,..Default::default()},self.transform(),None);}
    }
    pub fn fade(&mut self,left:i32,top:i32,width:i32,height:i32,color:u32,from:u8,to:u8,across:bool){
        if width<=0 || height<=0{return;}
        let s=self.scale;
        let bw=self.buffer.width() as i32;
        let bh=self.buffer.height() as i32;
        let x_start=(left as f32*s+self.offset_x).floor() as i32;
        let y_start=(top as f32*s+self.offset_y).floor() as i32;
        let x_end=((left+width) as f32*s+self.offset_x).ceil() as i32;
        let y_end=((top+height) as f32*s+self.offset_y).ceil() as i32;
        let cx0=x_start.clamp(0,bw);
        let cx1=x_end.clamp(0,bw);
        let cy0=y_start.clamp(0,bh);
        let cy1=y_end.clamp(0,bh);
        if cx0>=cx1 || cy0>=cy1{return;}
        let sr=(color>>16)&255;
        let sg=(color>>8)&255;
        let sb=color&255;
        let stride=bw as usize*4;
        let pixels=self.buffer.data_mut();
        if across{
            let span=(x_end-x_start).max(1);
            let cols=(cx1-cx0) as usize;
            let mut alphas=[0u16;WIDTH+2];
            let mut heap_alphas;
            let table:&mut [u16]=if cols<=alphas.len(){
                &mut alphas[..cols]
            }else{
                heap_alphas=vec![0u16;cols];
                &mut heap_alphas[..]
            };
            for i in 0..cols{
                let offset=cx0+i as i32-x_start;
                table[i]=(from as i32+(to as i32-from as i32)*offset/span).clamp(0,255) as u16;
            }
            for y in cy0 as usize..cy1 as usize{
                let row=&mut pixels[y*stride+cx0 as usize*4..y*stride+cx1 as usize*4];
                for (px,&a) in row.chunks_exact_mut(4).zip(table.iter()){
                    if a==0{continue;}
                    let a=a as u32;
                    let inv=255-a;
                    px[0]=div255(sr*a+px[0] as u32*inv);
                    px[1]=div255(sg*a+px[1] as u32*inv);
                    px[2]=div255(sb*a+px[2] as u32*inv);
                    px[3]=255;
                }
            }
        }else{
            let span=(y_end-y_start).max(1);
            for y in cy0..cy1{
                let offset=y-y_start;
                let a=(from as i32+(to as i32-from as i32)*offset/span).clamp(0,255) as u32;
                if a==0{continue;}
                let row=&mut pixels[y as usize*stride+cx0 as usize*4..y as usize*stride+cx1 as usize*4];
                if a==255{
                    let solid=[sr as u8,sg as u8,sb as u8,255];
                    for px in row.chunks_exact_mut(4){px.copy_from_slice(&solid);}
                }else{
                    let inv=255-a;
                    let pr=sr*a;
                    let pg=sg*a;
                    let pb=sb*a;
                    for px in row.chunks_exact_mut(4){
                        px[0]=div255(pr+px[0] as u32*inv);
                        px[1]=div255(pg+px[1] as u32*inv);
                        px[2]=div255(pb+px[2] as u32*inv);
                        px[3]=255;
                    }
                }
            }
        }
    }
    pub fn blit_pixmap(&mut self,ox:i32,oy:i32,src:&Pixmap){
        let bw=self.buffer.width() as i32;
        let bh=self.buffer.height() as i32;
        let sw=src.width() as i32;
        let sh=src.height() as i32;
        let dx0=ox.max(0);
        let dy0=oy.max(0);
        let dx1=(ox+sw).min(bw);
        let dy1=(oy+sh).min(bh);
        if dx0>=dx1 || dy0>=dy1{return;}
        let sx0=(dx0-ox) as usize;
        let copy_w=(dx1-dx0) as usize;
        let d_stride=bw as usize*4;
        let s_stride=sw as usize*4;
        let dst=self.buffer.data_mut();
        let src_data=src.data();
        for dy in dy0..dy1{
            let sy=(dy-oy) as usize;
            let d_row=&mut dst[dy as usize*d_stride+dx0 as usize*4..dy as usize*d_stride+(dx0 as usize+copy_w)*4];
            let s_row=&src_data[sy*s_stride+sx0*4..sy*s_stride+(sx0+copy_w)*4];
            for (d,s) in d_row.chunks_exact_mut(4).zip(s_row.chunks_exact(4)){
                let sa=s[3] as u32;
                if sa==0{continue;}
                if sa==255{
                    d.copy_from_slice(s);
                }else{
                    let inv=255-sa;
                    d[0]=(s[0] as u32+div255(d[0] as u32*inv) as u32).min(255) as u8;
                    d[1]=(s[1] as u32+div255(d[1] as u32*inv) as u32).min(255) as u8;
                    d[2]=(s[2] as u32+div255(d[2] as u32*inv) as u32).min(255) as u8;
                    d[3]=255;
                }
            }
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
        let mut advances=self.advances.borrow_mut();
        text.chars().map(|glyph|{
            let use_serif=display&&glyph.is_ascii();
            *advances.entry((glyph,size,use_serif)).or_insert_with(||{
                let face=if use_serif{self.serif.as_ref().unwrap_or(&self.font)}else{&self.font};
                face.metrics(glyph,size as f32).advance_width.round() as i32
            })
        }).sum()
    }
    pub fn text(&mut self,left:i32,baseline:i32,text:&str,size:u16,color:u32){
        self.letters(left,baseline,text,size,color,false);
    }
    pub fn letters(&mut self,left:i32,baseline:i32,text:&str,size:u16,color:u32,display:bool){
        let s=self.scale;
        let scaled_size=(size as f32*s).max(1.0);
        let size_key=(scaled_size*4.0).round() as u16;
        let mut cursor_f=left as f32*s+self.offset_x;
        let base_y=(baseline as f32*s+self.offset_y).round() as i32;
        let width=self.buffer.width() as i32;
        let height=self.buffer.height() as i32;
        let stride=width as usize*4;
        let sr=(color>>16)&255;
        let sg=(color>>8)&255;
        let sb=color&255;
        let pixels=self.buffer.data_mut();
        for glyph in text.chars(){
            let use_serif=display&&glyph.is_ascii();
            let face=if use_serif{self.serif.as_ref().unwrap_or(&self.font)}else{&self.font};
            let (metrics,coverage)=self.cache.entry((glyph,size_key,use_serif)).or_insert_with(||face.rasterize(glyph,scaled_size));
            let start=cursor_f.round() as i32+metrics.xmin;
            let top=base_y-metrics.height as i32-metrics.ymin;
            let r0=(-top).max(0) as usize;
            let r1=(height-top).clamp(0,metrics.height as i32) as usize;
            let c0=(-start).max(0) as usize;
            let c1=(width-start).clamp(0,metrics.width as i32) as usize;
            if r0<r1 && c0<c1{
                let gw=metrics.width;
                for row in r0..r1{
                    let py=(top+row as i32) as usize;
                    let cov_row=&coverage[row*gw+c0..row*gw+c1];
                    let dst_row=&mut pixels[py*stride+(start+c0 as i32) as usize*4..py*stride+(start+c1 as i32) as usize*4];
                    for (px,&cov) in dst_row.chunks_exact_mut(4).zip(cov_row.iter()){
                        let alpha=cov as u32;
                        if alpha==0{continue;}
                        if alpha==255{
                            px[0]=sr as u8;
                            px[1]=sg as u8;
                            px[2]=sb as u8;
                            px[3]=255;
                        }else{
                            let inv=255-alpha;
                            px[0]=div255(sr*alpha+px[0] as u32*inv);
                            px[1]=div255(sg*alpha+px[1] as u32*inv);
                            px[2]=div255(sb*alpha+px[2] as u32*inv);
                            px[3]=255;
                        }
                    }
                }
            }
            if s==1.0{
                cursor_f+=metrics.advance_width.round();
            }else{
                cursor_f+=metrics.advance_width;
            }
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
        let mut ring=[(0.0f32,0.0f32);49];
        for step in 0..=48{let angle=step as f32*std::f32::consts::TAU/48.;ring[step]=(cx+radius*angle.cos(),cy+radius*angle.sin());}
        self.line(&ring,1.7,color,255);
        let point=|across:f32,up:f32|(cx+across*radius,cy+up*radius);
        self.line(&[point(-0.77,0.31),point(-0.23,-0.39),point(0.05,-0.02),point(0.28,-0.25),point(0.77,0.31)],radius*0.11,color,255);
        self.line(&[point(-0.42,0.48),point(0.42,0.48)],1.6,color,255);
    }
}
