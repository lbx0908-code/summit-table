use crate::art::*;
use std::f32::consts::{TAU,PI};
use tiny_skia::{Color,Pixmap};

#[derive(Clone,Copy)]
struct Point{across:f32,depth:f32,up:f32}
#[derive(Clone,Copy)]
pub struct Camera {pub zoom:f32,pub slide:f32}
impl Camera {
    fn project(self,point:Point)->(f32,f32){
        let scale=self.zoom*1320./(1320.+point.depth*0.69-point.up*0.42);
        (640.+point.across*scale+self.slide,534.-(point.depth*0.71+point.up*0.83)*scale)
    }
    fn world(self,px:f32,py:f32)->Point{
        let depth=(534.-py)*1320./(0.71*1320.-(534.-py)*0.69);
        Point{across:(px-640.)*(1.+depth*0.69/1320.),depth,up:0.}
    }
}

pub struct Deck {faces:Vec<Pixmap>}
impl Deck{
    pub fn new(painter:&mut Painter)->Self{
        let mut faces=Vec::new();
        for id in 0..=52{
            let mut face=Pixmap::new(192,258).unwrap();
            std::mem::swap(&mut face,&mut painter.buffer);
            let back=id==52;
            painter.buffer.fill(Color::from_rgba8(253,243,221,255));
            if back{
                painter.rect(5.,5.,182.,248.,0x131e31,255);
                painter.rect(10.,10.,172.,238.,0xcda465,255);painter.rect(13.,13.,166.,232.,0x111c30,255);
                for row in 0..12{for column in 0..8{
                    let cx=25.+column as f32*20.;let cy=22.+row as f32*19.5;
                    painter.line(&[(cx-7.,cy),(cx,cy-8.),(cx+7.,cy),(cx,cy+8.),(cx-7.,cy)],2.,GOLD,56);
                }}
                painter.oval(96.,129.,57.,57.,0xc7a268,255);
                painter.oval(96.,129.,54.,54.,0x161e2e,255);painter.emblem(96.,129.,45.,GOLD);
            }else{
                let value=id%13;let suit=id/13;let ink=if suit==1||suit==2{0xb01d29}else{0x161721};
                painter.fade(0,0,192,258,0xfffef9,165,0,false);
                painter.fade(0,165,192,93,0xb18a55,0,36,false);
                let label=["2","3","4","5","6","7","8","9","10","J","Q","K","A"][value];
                let pip=["♠","♥","♦","♣"][suit];
                painter.letters(13,100,label,if value==8{85}else{106},ink,true);
                painter.mid(118,218,pip,121,ink);
                painter.mid(33,154,pip,39,ink);
            }
            std::mem::swap(&mut face,&mut painter.buffer);faces.push(face);
        }
        Self{faces}
    }

    pub fn card(&self,canvas:&mut Painter,camera:Camera,id:u8,px:f32,py:f32,width:f32,height:f32,angle:f32,turn:f32,lift:f32,marked:bool){
        let anchor=camera.world(px,py);let size=1.+anchor.depth*0.69/1320.;
        let rotation=turn.clamp(0.,1.)*PI;
        let side=rotation.cos().abs().max(0.016);
        let raise=rotation.sin()*width*0.46;
        let corner=|across:f32,away:f32|{
            let wide=across*width*size;
            let deep=away*height*size/0.71;
            camera.project(Point{
                across:anchor.across+wide*side*angle.cos()-deep*angle.sin(),
                depth:anchor.depth+deep*angle.cos()+wide*side*angle.sin(),
                up:lift+raise+wide*rotation.sin()*if turn<0.5{1.}else{-1.},
            })
        };
        let points=[corner(-0.5,0.5),corner(0.5,0.5),corner(0.5,-0.5),corner(-0.5,-0.5)];
        let texture=&self.faces[if turn<0.5{52}else{id as usize}];
        let light=0.78+side*0.22;
        project_texture(&mut canvas.buffer,texture,points,corner(0.,0.),light,marked);
    }
}

fn project_texture(target:&mut Pixmap,texture:&Pixmap,quad:[(f32,f32);4],center:(f32,f32),light:f32,marked:bool){
    let bounds=|values:[f32;4],limit:u32|{
        let low=values.into_iter().fold(f32::MAX,f32::min);
        let high=values.into_iter().fold(f32::MIN,f32::max);
        (low-2.).max(0.) as usize..(high+13.).ceil().min(limit as f32) as usize
    };
    let columns=bounds(quad.map(|point|point.0),target.width());
    let rows=bounds(quad.map(|point|point.1),target.height());
    let normals:[(f32,f32,f32);4]=std::array::from_fn(|index|{
        let start=quad[index];let end=quad[(index+1)%4];
        let across=start.1-end.1;let down=end.0-start.0;
        let distance=(center.0-start.0)*across+(center.1-start.1)*down;
        let scale=distance.signum()/across.hypot(down).max(0.001);
        (across*scale,down*scale,distance*scale)
    });
    let [top,right,bottom,left]=normals.map(|normal|normal.2);
    if left.min(right).min(top).min(bottom)<0.05{return;}
    let horizontal=left/right;let vertical=top/bottom;
    let radius=(left+right).min(top+bottom)*0.048;
    let width=texture.width() as usize;let height=texture.height() as usize;
    let stride=target.width() as usize*4;
    let source=texture.data();let output=target.data_mut();
    for row in rows{
        let down=row as f32+0.5-center.1;
        let offsets=normals.map(|normal|normal.1*down+normal.2);
        for column in columns.clone(){
            let across=column as f32+0.5-center.0;
            let distances:[f32;4]=std::array::from_fn(|index|normals[index].0*across+offsets[index]);
            let [north,east,south,west]=distances;
            let inset=west.min(east).min(north.min(south));
            if inset < -12.{continue;}
            let dest=row*stride+column*4;
            let pixel=&mut output[dest..dest+4];
            let blend=|pixel:&mut [u8],rgb:[f32;3],alpha:f32|{
                for channel in 0..3{
                    let old=pixel[channel] as f32;
                    pixel[channel]=(old+(rgb[channel]-old)*alpha+0.5) as u8;
                }
            };
            let rounded=|edges:[f32;4]|{
                let side=edges[1].min(edges[3]);let end=edges[0].min(edges[2]);
                if side>=radius || end>=radius{side.min(end)}
                else{radius-((radius-side).powi(2)+(radius-end).powi(2)).sqrt()}
            };
            let edge=rounded(distances);
            if edge<0.55{
                let offset=|dx:f32,dy:f32|rounded(std::array::from_fn(|index|distances[index]-dx*normals[index].0-dy*normals[index].1));
                let shadow=smooth((offset(2.5,5.)+5.)/10.)*0.46;
                if shadow>0.{blend(pixel,[14.,3.,6.],shadow);}
                let stock=(offset(0.,2.3)+0.5).clamp(0.,1.);
                if stock>0.{blend(pixel,[171.,146.,112.],stock);}
                if edge<=-0.55{continue;}
            }
            let coord=|near:f32,far:f32,ratio:f32,length:usize|{
                let pos=(near/(near+far*ratio)*(length as f32)-0.5).clamp(0.,(length-1) as f32);
                let base=(pos as usize).min(length-2);
                (base,pos-base as f32)
            };
            let (tx,fx)=coord(west,east,horizontal,width);
            let (ty,fy)=coord(north,south,vertical,height);
            let start=(ty*width+tx)*4;
            let sample=|index:usize|source[index] as f32+(source[index+4] as f32-source[index] as f32)*fx;
            let mut color=std::array::from_fn(|channel|{
                let upper=sample(start+channel);let lower=sample(start+width*4+channel);
                (upper+(lower-upper)*fy)*light
            });
            if marked && edge<4.5{
                let accent=(4.5-edge).min(1.);
                for (channel,gold) in [255.,187.,59.].into_iter().enumerate(){
                    color[channel]+=(gold-color[channel])*accent;
                }
            }
            blend(pixel,color,(edge/1.1+0.5).clamp(0.,1.));
            pixel[3]=255;
        }
    }
}

pub fn stack(canvas:&mut Painter,camera:Camera,px:f32,py:f32,radius:f32,count:usize,kind:usize,lift:f32,spin:f32){
    if count==0{return;}
    let base=camera.world(px,py);
    let size=1.+base.depth*0.69/1320.;
    let radius=radius*size;
    let thickness=radius*0.21;
    let body=[0xb13434,0xead5ac,0x232531,0x326775][kind%4];
    let inset=[0xf5d9aa,0x91522e,0xf5ba66,0xeed8a2][kind%4];
    let point=|angle:f32,level:f32,scale:f32|camera.project(Point{
        across:base.across+angle.cos()*radius*scale,
        depth:base.depth+angle.sin()*radius*scale*0.61,up:level+lift,
    });
    let (cx,cy)=camera.project(base);
    canvas.oval(cx+6.,cy+7.,radius*1.20/size,radius*0.46/size,0x070104,103);
    canvas.oval(cx+3.,cy+3.,radius*1.07/size,radius*0.40/size,0x000000,145);
    let side_count=32;
    let height=thickness*count as f32;
    let front=|level:f32|(16..=32).map(move |segment|point(TAU*segment as f32/32.,level,1.));
    let wall:Vec<_>=front(0.).chain(front(height).rev()).collect();
    canvas.polygon(&wall,shade(body,0.56),255);
    for layer in 0..count{
        let low=thickness*layer as f32;let top=low+thickness;
        let phase=spin+layer as f32*0.24;
        for segment in 16..side_count{
            let first=TAU*segment as f32/side_count as f32;let last=first+TAU/side_count as f32;
            let angle=(first+last)*0.5;
            let color=if ((angle+phase)*6.).cos()>0.74{inset}else{body};
            let lighting=0.44+0.40*(angle-4.1).cos()+0.23*(angle-4.0).cos().powi(18);
            canvas.polygon(&[point(first,low,1.),point(last,low,1.),point(last,top,1.),point(first,top,1.)],shade(color,lighting),255);
        }
        let rim:Vec<_>=front(top).collect();
        canvas.line(&rim,1.,0x12070b,204);
        canvas.line(&rim[2..9],0.65,LIGHT,66);
    }
    let disc=|scale:f32|(0..32).map(|segment|point(TAU*segment as f32/32.,height,scale)).collect::<Vec<_>>();
    canvas.polygon(&disc(1.),shade(body,1.12),255);
    for section in 0..6{
        let angle=TAU*section as f32/6.+spin+(count-1) as f32*0.24;
        canvas.polygon(&[point(angle-0.105,height,0.68),point(angle+0.105,height,0.68),point(angle+0.13,height,1.),point(angle-0.13,height,1.)],inset,255);
    }
    canvas.polygon(&disc(0.70),inset,255);canvas.polygon(&disc(0.65),shade(body,0.87),255);
    canvas.line(&[point(3.1,height,0.39),point(1.9,height,0.39),point(4.67,height,0.07),point(0.66,height,0.30),point(0.,height,0.43)],1.5,inset,255);
    let gloss:Vec<_>=(5..17).map(|segment|point(TAU*segment as f32/32.,height,0.97)).collect();
    canvas.line(&gloss,1.4,LIGHT,190);
}
pub fn bankroll(canvas:&mut Painter,camera:Camera,seat:usize,chips:i32){
    if chips==0{return;}
    let scale=if seat==0{1.}else{0.76};
    let (cx,cy)=if seat==0{(165.,755.)}else{(273.,412.)};
    let pieces=((chips as f32/60000.).powf(0.72)*27.).round().max(1.) as usize;
    let counts=[(pieces*45).div_ceil(100),pieces*32/100];
    for (index,count) in [counts[0],counts[1],pieces-counts[0]-counts[1]].into_iter().enumerate(){
        let across=cx+(index as f32-1.)*74.*scale;
        let down=cy+if index==1{9.*scale}else{0.};
        stack(canvas,camera,across,down,37.*scale,count,index,0.,index as f32*0.62);
    }
}
