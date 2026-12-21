use crate::art::*;
use crate::broadcast::{best_five,settle_reason};
use crate::duel::{Beat,Game,Input,Mode,Page,Session,FINALISTS};
use crate::objects::{Camera,Deck,bankroll,stack};
use crate::poker::{rank,small_blind,Move,NAMES};
use tiny_skia::{IntRect,Pixmap,PixmapPaint,Transform,FilterQuality};
use std::f32::consts::PI;
mod finals;

pub fn money(value:i32)->String{
    let digits=value.unsigned_abs().to_string();
    let mut result=String::new();
    if value<0{result.push('−');}
    for (index,character) in digits.chars().enumerate(){
        if index!=0 && (digits.len()-index)%3==0{result.push(',');}
        result.push(character);
    }
    result
}
fn depth(chips:i32,bb:i32)->String{
    let units=(chips*10+bb/2)/bb;
    if units==0 && chips>0{"<0.1 BB".into()}else if units%10==0{format!("{} BB",units/10)}else{format!("{}.{} BB",units/10,units%10)}
}
fn pot_odds(game:&Game)->Option<String>{
    let call=game.hand.due().min(game.chips[0]);
    if call<=0{return None;}
    let total=game.pot()+call;
    if total<=0{return None;}
    let percent=(call*100+total/2)/total;
    Some(format!("跟注 {}  ·  底池赔率 {}%",money(call),percent))
}
fn category(score:u32)->&'static str{
    ["高牌","一对","两对","三条","顺子","同花","葫芦","四条","同花顺"][(score>>20) as usize]
}
fn player(state:&Session,seat:usize)->String{
    if seat==0{"你".into()}
    else if state.career.final_duel{crate::poker::NAMES[state.career.championship_opponent].into()}
    else{"Vega".into()}
}
fn tournament(state:&Session)->bool{state.mode==Mode::Tournament}
pub(crate) fn player_name(state:&Session,seat:usize)->&'static str{
    let id=state.table_player(seat);
    if tournament(state){NAMES[id]}else{FINALISTS[id]}
}
pub(crate) fn opponent_style(state:&Session,seat:usize)->&'static str{
    crate::strategy::style(state.table_player(seat))
}
fn stage(visible:usize)->&'static str{match visible{3=>"翻牌",4=>"转牌",5=>"河牌",_=>"翻牌前"}}
fn button_role(game:&Game,seat:usize)->&'static str{
    if game.hand.button==seat{"庄家 · 小盲"}else{"大盲"}
}
fn banner(state:&Session,game:&Game)->String{
    let hand=&game.hand;
    if let Some(line)=hand.announcements.last(){
        return format!("{}  {}",player(state,line.seat),line.label(true));
    }
    if let Some(event)=hand.all_ins.last(){
        return format!("{}  强制下注后全下  {}",player(state,event.seat),money(event.amount));
    }
    format!("大盲前注  {}",money(hand.ante))
}

#[derive(Clone,Copy)]
pub enum Target{
    Key(Input),Enter(Mode),Action(usize),Menu(usize),Preset(usize),Slider(f32),
}
impl Target{
    pub fn select(self,state:&mut Session){
        match self{
            Self::Key(key)=>state.key(key),
            Self::Enter(mode)=>state.enter(mode,crate::duel::seed()),
            Self::Action(index)=>{state.choice=index;state.key(Input::Ok);}
            Self::Menu(index)=>{state.menu=index;state.key(Input::Ok);}
            Self::Preset(index)=>state.amount=state.preset(index),
            Self::Slider(portion)=>{
                let game=state.game();let hand=&game.hand;
                let minimum=state.preset(0);
                let amount=minimum+((hand.max_bet(&game.chips)-minimum) as f32*portion).round() as i32;
                state.amount=hand.raise_target(amount,&game.chips);
            }
        }
    }
}

const CONFIRM_LEFT:i32=274;
const CONFIRM_RIGHT:i32=663;
const CONFIRM_WIDTH:i32=343;
const CONFIRM_TOP:i32=566;
const SLIDER_LEFT:i32=287;
const SLIDER_WIDTH:i32=706;
const SLIDER_TOP:i32=490;

pub fn slider(across:i32)->Target{
    Target::Slider(((across-SLIDER_LEFT) as f32/SLIDER_WIDTH as f32).clamp(0.,1.))
}

pub fn hit(state:&Session,across:i32,down:i32)->Option<Target>{
    let inside=|left,top,width,height|(left..left+width).contains(&across)&&(top..top+height).contains(&down);
    let button=|left,top,width|inside(left,top,width,72);
    let key=|event|Some(Target::Key(event));
    match state.page{
        Page::Harbor=>{
            if button(70,742,292){return Some(Target::Enter(Mode::Final));}
            if button(378,742,292){return Some(Target::Enter(Mode::Duel));}
            if button(686,742,292){return Some(Target::Enter(Mode::Tournament));}
            if inside(65,828,140,55){return key(Input::Right);}
            if inside(205,828,144,55){return key(Input::Ok);}
            if inside(349,828,119,55){return key(Input::Book);}
            if inside(468,828,112,55){return key(Input::Back);}
        }
        Page::Ending=>if button(70,742,386)||inside(65,828,140,55){return key(Input::Ok);},
        Page::Table=>{
            if state.mode!=Mode::Duel{
                if inside(1056,0,224,61){return key(Input::Book);}
                if state.beat!=Beat::Choice && state.beat!=Beat::Result && button(869,853,377){return key(Input::Ok);}
            }else if inside(936,63,308,145){return key(Input::Book);}
            if inside(1153,790,106,60){return key(Input::Back);}
            match state.beat{
                Beat::Choice=>{
                    for index in state.action_slots(){
                        if button(30+index as i32*411,856,397){return Some(Target::Action(index));}
                    }
                }
                Beat::Result=>if button(869,853,377){return key(Input::Ok);},
                _=>if inside(890,790,263,60){return key(Input::Ok);},
            }
        }
        Page::Amount=>{
            if inside(SLIDER_LEFT-12,SLIDER_TOP-24,SLIDER_WIDTH+24,48){
                return Some(slider(across));
            }
            for index in 0..4{
                if inside(287+index*180,543,166,51){return Some(Target::Preset(index as usize));}
            }
            if button(CONFIRM_LEFT,656,CONFIRM_WIDTH){return key(Input::Back);}
            if button(CONFIRM_RIGHT,656,CONFIRM_WIDTH){return key(Input::Ok);}
        }
        Page::Confirm=>{
            if button(CONFIRM_LEFT,CONFIRM_TOP,CONFIRM_WIDTH){return Some(Target::Menu(0));}
            if button(CONFIRM_RIGHT,CONFIRM_TOP,CONFIRM_WIDTH){return Some(Target::Menu(1));}
        }
        Page::Pause=>{
            for index in 0..4{
                if button(320,353+index*88,640){return Some(Target::Menu(index as usize));}
            }
            if inside(465,700,350,50){return key(Input::Sound);}
        }
        Page::Notes if state.mode!=Mode::Duel && state.return_to!=Page::Harbor=>{
            if inside(246,748,380,78){return key(Input::Right);}
            if inside(654,748,380,78){return key(Input::Ok);}
        }
        Page::Notes=>if inside(462,675,356,75){return key(Input::Ok);},
    }
    None
}

struct Portrait{
    stage:Pixmap,lowered:Pixmap,focus:Pixmap,area:IntRect,
}
impl Portrait{
    fn new()->Self{
        let stage=Pixmap::decode_png(include_bytes!("../assets/scene/vega.png")).unwrap();
        let thinking=Pixmap::decode_png(include_bytes!("../assets/scene/consider.png")).unwrap();
        let area=IntRect::from_xywh(544,0,376,320).unwrap();
        let mut lowered=thinking.clone_rect(area).unwrap();
        let mut focus=thinking.clone_rect(area).unwrap();
        let paint=PixmapPaint{quality:FilterQuality::Bilinear,..Default::default()};
        for _ in 0..3{
            let mut small=Pixmap::new(focus.width()/2,focus.height()/2).unwrap();
            small.draw_pixmap(0,0,focus.as_ref(),&paint,Transform::from_scale(0.5,0.5),None);
            focus=small;
        }
        let mut soft=Pixmap::new(area.width(),area.height()).unwrap();
        soft.draw_pixmap(0,0,focus.as_ref(),&paint,Transform::from_scale(8.,8.),None);
        for layer in [&mut lowered,&mut soft]{
            for (index,pixel) in layer.data_mut().chunks_exact_mut(4).enumerate(){
                let column=(index%area.width() as usize) as f32;
                let row=(index/area.width() as usize) as f32;
                let weight=smooth((column.min(area.width() as f32-column))/54.)*smooth((area.height() as f32-row)/72.);
                for channel in pixel{*channel=(*channel as f32*weight).round() as u8;}
            }
        }
        Self{stage,lowered,focus:soft,area}
    }
    fn draw(&self,canvas:&mut Painter,camera:Camera,gaze:f32){
        let matrix=Screen::scene(canvas,&self.stage,camera.zoom,camera.slide);
        if gaze<=0.{return;}
        for (layer,opacity) in [(&self.lowered,smooth((gaze-0.34)/0.32)),(&self.focus,smooth(1.-(gaze*2.-1.).abs()))]{
            if opacity>0.{
                canvas.buffer.draw_pixmap(self.area.x(),self.area.y(),layer.as_ref(),
                    &PixmapPaint{opacity,quality:FilterQuality::Bilinear,..Default::default()},matrix,None);
            }
        }
    }
}
pub struct Screen{
    pub art:Painter,deck:Deck,room:Pixmap,vega:Portrait,arena:finals::Arena,
}
impl Screen{
    pub fn new()->Self{
        let mut art=Painter::new();
        let deck=Deck::new(&mut art);
        Self{art,deck,room:Pixmap::decode_png(include_bytes!("../assets/scene/harbor.png")).unwrap(),vega:Portrait::new(),arena:finals::Arena::new()}
    }
    pub fn multiplayer(&mut self,app:&crate::lan::App){
        Self::scene(&mut self.art,&self.room,1.02,0.);
        app.draw(&mut self.art,&self.deck);
    }
    pub fn draw(&mut self,state:&Session){
        let room=matches!(state.page,Page::Harbor|Page::Ending) || state.page==Page::Notes&&state.return_to==Page::Harbor;
        if room {self.harbor(state);}else if state.mode!=Mode::Duel{self.final_table(state);}else{self.table(state);}
        match state.page{
            Page::Amount=>self.wager(state),
            Page::Confirm=>self.confirm(state),
            Page::Pause=>self.pause(state),
            Page::Notes if state.mode!=Mode::Duel=>self.standings(state),
            Page::Notes=>self.notebook(state),
            _=>{}
        }
        if state.message>0. || state.save_error{
            self.art.plaque(435.,22.,410.,54.,GOLD,INK,255);
            self.art.mid(640,58,if state.save_error{"保存失败 · 请检查可用空间"}else if state.career.muted{"音效已关闭"}else{"音效已开启"},22,CREAM);
        }
    }
    fn scene(canvas:&mut Painter,photo:&Pixmap,scale:f32,shift:f32)->Transform{
        let zoom=WIDTH as f32/photo.width() as f32*scale;
        let matrix=Transform::from_row(zoom,0.,0.,zoom,640.*(1.-scale)+shift,480.*(1.-scale));
        canvas.buffer.draw_pixmap(0,0,photo.as_ref(),&PixmapPaint{quality:FilterQuality::Bilinear,..Default::default()},matrix,None);
        matrix
    }
    fn sparks(canvas:&mut Painter,time:f32,amount:usize){
        for index in 0..amount{
            let phase=index as f32*21.74;
            let across=(phase*77.3+time*6.).rem_euclid(1290.)-5.;
            let top=(phase*12.31-time*(4.+(index%7) as f32)).rem_euclid(730.);
            let brightness=((phase+time*0.87).sin()+1.)*0.5;
            canvas.oval(across,top,1.+brightness,1.+brightness,GOLD,(95.*brightness) as u8);
        }
    }
    fn harbor(&mut self,state:&Session){
        let canvas=&mut self.art;
        Self::scene(canvas,&self.room,1.018+0.006*(state.time*0.35).sin(),3.*(state.time*0.33).sin());
        canvas.fade(0,0,890,960,0x050914,232,0,true);
        canvas.fade(0,717,1280,243,0x070912,0,200,false);
        Self::sparks(canvas,state.time,31);
        canvas.emblem(91.,83.,30.,GOLD);
        canvas.letters(142,91,"S U M M I T    T A B L E",24,GOLD,true);
        let ending=state.page==Page::Ending;
        let finals=state.mode==Mode::Final;
        let championship=state.career.tournament_last_won.is_some()
            && matches!(state.mode,Mode::Duel|Mode::Tournament);
        let tournament=tournament(state)||championship;
        let record=&state.career.record;
        let tournament_record=&state.career.tournament_record;
        let won=if tournament{tournament_record.last_place==1}else if finals{record.last_place==1}else{state.career.hero_last_won==Some(true)};
        let name=if ending{
            if championship{if won{"冠军之夜".into()}else{"决赛落幕".into()}}
            else if won{"冠军之夜".into()}else if tournament{format!("第 {} 名",tournament_record.last_place)}else if finals{format!("第 {} 名",record.last_place)}else{"再会，海港".into()}
        }else{"巅峰牌桌".into()};
        canvas.text(65,279,&name,101,LIGHT);
        canvas.text(69,353,if ending{"海港邀请赛  /  终场"}else{"冠军之路"},45,CREAM);
        canvas.rect(70.,393.,60.,3.,GOLD,250);canvas.rect(140.,394.,316.,1.,GOLD,122);
        let current=state.career.active(state.mode);
        let resume=state.career.has_active(state.mode);
        let title=if championship{
            if ending{"冠军单挑    /    最终结果"}else{"冠军单挑    /    赛后记录"}
        }else if tournament{
            if ending{"27 人海港赛    /    最终名次"}else if resume{"27 人海港赛    /    牌局未完"}else{"海港邀请赛    /    27 人锦标赛"}
        }else if finals{if ending{"九人决赛桌    /    最终名次"}else if resume{"九人决赛桌    /    牌局未完"}else{"海港邀请赛    /    九人决赛桌"}}
            else if ending{if won{"VEGA    /    赛后留言"}else{"VEGA    /    留给你的字条"}}else if resume{"海港邀请赛    /    牌局未完"}else{"序章    /    第十名"};
        canvas.text(71,459,title,24,GOLD);
        let lines=if championship && ending{
            if won{["你把初赛带来的筹码推过线。","Vega 最后一张牌落下，灯光亮了起来。","今晚的冠军属于你。"]}
            else{["Vega 把最后一摞筹码收回身前。","你在冠军单挑里停下脚步。","海港酒店会记住这场决赛。"]}
        }else if championship{
            ["你从二十七人的牌桌走到 Vega 面前。","初赛筹码仍在桌上，新的底牌已经发下。","“这次，我们打到最后。”"]
        }else if finals{
            if ending && won{["最后一摞筹码推到你面前。","540,000 枚，一枚不少。","你把那张写着第十名的旧票根收了起来。"]}
            else if ending{["聚光灯从你的座位上移开。","你在邀请函背面记下了最后一手牌。","下一次，还能走得更远。"]}
            else if resume{["你回到红宝石牌桌前。","上次离开时的筹码和底牌都还在。","拉开椅子，继续比赛。"]}
            else{["三年前，你离决赛桌只差一个席位。","今晚，Vega 和另外七名牌手已经入座。","最后一把空椅子留给了你。"]}
        }else if tournament && ending{
            if won{["三张牌桌合成一张。","27 名选手只剩你还站在灯下。","这一次，邀请函上没有写第十名。"]}
            else{["最后一张公共牌落下。","你在第 27 人海港赛里走到了这里。","下一次，从第一张桌子开始。"]}
        }else if tournament{
            if resume{["三张牌桌已经开局。","你所在的牌桌由你亲自决定。","另外两桌的筹码变化会在下一手汇总。"]}
            else{["海港酒店今晚开三张牌桌。","二十七名牌手从同一摞筹码出发。","先赢下你面前的这一桌。"]}
        }else if ending{
            if won{["“三年前，你离决赛桌差一个座位。","今晚，最后那个座位是你的。”","你收好冠军筹码，窗外已经天亮。"]}
            else{["“上次你消失了三年。","这次，明晚再来？”","她把那枚黑金筹码留在你手边。"]}
        }else if resume{["桌上的筹码和底牌都还在。","Vega 合上手册，抬头看了你一眼。","“我们刚才说到哪儿了？”"]}
        else if state.career.hero_last_won.is_some(){if won{["新邀请函送到了前台。","“卫冕冠军，敢再来一场吗？”","落款还是那两个字母，V.G."]}else{["第二天傍晚，电话准时响起。","“我还坐在老位置。”","你拿起那枚黑金筹码，走进电梯。"]}}
        else{["三年前，Vega 让你止步第十名。","今晚，她寄来一张双人赛邀请函。","“这次，我们打到最后。”"]};
        for (index,line) in lines.iter().enumerate(){canvas.text(70,520+index as i32*48,line,26,if index==2{LIGHT}else{CREAM});}
        if ending && won{Self::sparks(canvas,state.time,76);}
        if championship && ending{
            let opponent=crate::poker::NAMES[state.career.tournament_record.last_opponent];
            let event_count=state.career.tournament_record.last_events.len();
            canvas.text(72,690,&format!("对手 {}    ·    {} 次赛事记录    ·    冠军赛 {} 胜 {} 负",
                opponent,event_count,tournament_record.championship_wins,tournament_record.championship_losses),23,QUIET);
        }else if tournament{
            if let Some(tour)=state.career.tournament.as_ref(){
                canvas.text(72,690,&format!("第 {} 手    ·    {} 人在赛    ·    {} 张桌",tour.number,tour.alive(),tour.tables.len()),23,QUIET);
            }
        }else if let Some(game)=current{
            canvas.text(72,690,&format!("第 {} 手    ·    {}    ·    {}",game.number,money(game.chips[0]),depth(game.chips[0],game.hand.bb)),23,QUIET);
        }else if finals{
            let detail=if ending{format!("共 {} 手    ·    累计夺冠 {} 次",record.last_hands,record.places[0])}
                else{format!("9 人    ·    60,000 起始筹码    ·    夺冠 {} 次",record.places[0])};
            canvas.text(72,690,&detail,23,QUIET);
        }else{
            canvas.text(72,690,&format!("交锋记录    {} 胜    {} 负",state.career.wins,state.career.losses),23,QUIET);
        }
        if ending{
            canvas.button(70,742,386,"返回酒店",true,true);
            canvas.text(73,866,"Enter  返回",21,CREAM);
        }else{
            canvas.button(70,742,292,if state.career.finals.is_some(){"继续九人桌"}else{"九人决赛桌"},finals,true);
            canvas.button(378,742,292,if state.career.has_active(Mode::Duel){"继续单挑"}else{"Vega 单挑"},state.mode==Mode::Duel,true);
            canvas.button(686,742,292,if state.career.tournament.is_some(){"继续海港赛"}else{"27 人海港赛"},tournament,true);
            canvas.text(73,866,"← →  切换",21,CREAM);canvas.text(218,866,"Enter  入座",21,CREAM);
            canvas.text(365,866,if state.mode==Mode::Duel && !championship{"U  手册"}else{"U  战绩"},21,CREAM);canvas.text(484,866,"J  联机大厅",21,CREAM);
        }
        canvas.right(1212,899,if tournament{"海港邀请赛    /    27 人锦标赛"}else if finals{"海港邀请赛    /    九人决赛桌"}else{"海港邀请赛    /    冠军单挑"},22,GOLD);
        canvas.right(1212,930,"ROAD TO GLORY    ·    2.1  /  SOLO",16,QUIET);
    }
    fn table(&mut self,state:&Session){
        let game=state.game();let hand=&game.hand;
        let canvas=&mut self.art;
        let time=state.time;let age=state.age;
        let think=state.beat==Beat::Think;
        let push=match state.beat{
            Beat::Reveal=>0.035*(PI*(age/1.02).min(1.)).sin(),
            Beat::Board if state.visible==5=>0.023*(PI*(age/0.86).min(1.)).sin(),
            Beat::Think=>0.010*(PI*(age/state.wait).min(1.)).sin(),
            Beat::Action if hand.all_ins.last().is_some_and(|event|Some(event.seat)==hand.last.map(|last|last.0))=>0.03*(PI*(age/1.45).min(1.)).sin(),
            _=>0.,
        };
        let camera=Camera{zoom:1.009+push+0.002*(time*0.8).sin(),slide:1.45*(time*0.67).sin()};
        self.vega.draw(canvas,camera,state.gaze);
        canvas.fade(0,0,440,302,0x030812,178,0,true);
        canvas.fade(870,0,410,310,0x030812,0,138,true);
        let flicker=(time*0.93).sin()*0.5+0.5;
        canvas.polygon(&[(52.,0.),(112.,0.),(439.,353.),(214.,313.)],GOLD,(12.+flicker*10.) as u8);
        canvas.polygon(&[(1206.,0.),(1233.,0.),(1044.,287.),(922.,314.)],0xc0dfff,(11.+(1.-flicker)*9.) as u8);
        Self::sparks(canvas,time,13);
        canvas.emblem(51.,54.,26.,GOLD);
        canvas.text(95,67,"巅峰牌桌",36,LIGHT);
        let opponent=if state.career.final_duel{
            crate::poker::NAMES[state.career.championship_opponent]
        }else{"Vega"};
        canvas.text(31,118,&format!("{}   /   第 {:02} 手",
            if state.career.final_duel{format!("冠军之路 · {} 单挑",opponent)}else{"冠军单挑".into()},game.number),23,CREAM);
        canvas.text(31,154,&format!("盲注  {} / {}",money(small_blind(hand.bb)),money(hand.bb)),21,QUIET);
        canvas.text(31,188,&format!("前注  {}    ·    {}",money(hand.ante),stage(state.visible)),18,QUIET);
        let payout=matches!(state.beat,Beat::Result);
        let display_stack=|seat:usize|if payout{game.chips[seat]}else{game.behind(seat)};
        let vega_stack=display_stack(1);let hero_stack=display_stack(0);
        canvas.plaque(936.,63.,308.,145.,if think{LIGHT}else{0xad854f},0x15141c,239);
        canvas.letters(962,110,opponent.to_uppercase().as_str(),32,LIGHT,true);
        canvas.right(1221,108,button_role(game,1),19,QUIET);
        canvas.text(962,151,&money(vega_stack),30,CREAM);
        canvas.right(1222,151,&depth(vega_stack,hand.bb),23,GOLD);
        let rival_note=if think{"思考中".into()}else if payout{if hand.main_winners.len()>1{"平分底池".into()}else if hand.main_winners.contains(&1){"赢得底池".into()}else if !hand.live[1]{"已弃牌".into()}else{"摊牌".into()}}
            else if vega_stack==0{"ALL IN".into()}
            else{hand.announcements.iter().rev().find(|entry|entry.seat==1).map(|entry|entry.label(true)).unwrap_or_else(||"等待行动".into())};
        canvas.text(962,189,&rival_note,21,if vega_stack==0{RED}else{MINT});
        if think{
            canvas.rect(959.,198.,260.*(1.-age/state.wait).max(0.),3.,GOLD,246);
            canvas.right(1221,189,&format!("{:.1} s",(state.wait-age).max(0.)),19,GOLD);
        }
        bankroll(canvas,camera,1,vega_stack);
        bankroll(canvas,camera,0,hero_stack);
        if matches!(state.beat,Beat::Choice|Beat::Action|Beat::Think){
            for seat in 0..2{
                if hand.bets[seat]>0 && !(state.beat==Beat::Action && hand.last.is_some_and(|item|item.0==seat) && age<0.6){
                    let (across,down)=if seat==0{(859.,696.)}else{(429.,427.)};
                    stack(canvas,camera,across,down,22.,(hand.bets[seat]/1800+1).clamp(1,6) as usize,seat,0.,time*0.015);
                }
            }
        }
        if state.beat==Beat::Action{
            if let Some((seat,_,amount))=hand.last{if amount>0{
                let (from,to)=if seat==0{((213.,742.),(849.,659.))}else{((265.,412.),(427.,448.))};
                Self::push(canvas,camera,from,to,age/0.58,amount);
            }}
        }
        let settled=state.beat==Beat::Result||state.beat==Beat::Collect;
        let five=if settled && hand.showdown{Some(best_five(hand,hand.main_winners[0]).0)}else{None};
        for index in 0..2{
            let delay=(index*2+usize::from(hand.button==1)) as f32*0.14;
            let travel=if state.beat==Beat::Deal{smooth((age-delay)/0.49)}else{1.};
            if travel==0.{continue;}
            let turn=if state.beat==Beat::Reveal{smooth((age-index as f32*0.18)/0.55)}else if state.face_up(){1.}else{0.};
            let card=hand.hole[1][index];
            self.deck.card(canvas,camera,card,1410.+(581.+index as f32*117.-1410.)*travel,447.-travel*56.,106.,84.,
                (1.-travel)*1.1+if index==0{-0.036}else{0.036},turn,(1.-travel)*27.,five.is_some_and(|best|best.contains(&card)));
        }
        let pool=if settled{game.settled_pot()}else{game.pot()};
        canvas.oval(640.,467.,165.,26.,0x1d060e,108);
        canvas.mid(640,478,&format!("{}   {}",if settled{"争夺底池"}else{"底池"},money(pool)),29,LIGHT);
        canvas.line(&[(439.,467.),(481.,467.)],1.5,GOLD,200);canvas.line(&[(799.,467.),(841.,467.)],1.5,GOLD,200);
        for index in 0..5{
            let center=640.+(index as f32-2.)*154.;
            if index<state.visible{
                let progress=state.board_progress(index);
                if progress==0.{continue;}
                let card=hand.board[index];
                self.deck.card(canvas,camera,card,center+(1430.-center)*(1.-progress),557.-(1.-progress)*45.,135.,107.,0.,progress,0.,five.is_some_and(|best|best.contains(&card)));
            }else{
                canvas.rect(center-64.,504.,128.,105.,0x2b0309,40);
                canvas.line(&[(center-63.,525.),(center-63.,505.),(center-40.,505.)],1.7,0xd79a7e,148);
                canvas.line(&[(center+40.,608.),(center+63.,608.),(center+63.,588.)],1.7,0xd79a7e,148);
            }
        }
        for index in 0..2{
            let delay=(index*2+usize::from(hand.button==0)) as f32*0.14;
            let travel=if state.beat==Beat::Deal{smooth((age-delay)/0.62)}else{1.};
            if travel==0.{continue;}
            let offset=if index==0{-1.}else{1.};
            let card=hand.hole[0][index];
            self.deck.card(canvas,camera,card,1440.+(640.+offset*83.-1440.)*travel,460.+251.*travel,167.,156.,
                offset*0.12+(1.-travel)*1.6,travel,(1.-travel)*38.,five.is_some_and(|best|best.contains(&card)));
        }
        if state.beat==Beat::Collect{
            for &seat in &hand.main_winners{
                Self::push(canvas,camera,(851.,501.),if seat==0{(179.,741.)}else{(291.,400.)},age/0.81,game.award(seat));
            }
        }
        canvas.plaque(916.,640.,327.,137.,if game.hero_acts(){GOLD}else{0xa77e50},0x16131a,226);
        canvas.text(941,684,"你",29,LIGHT);canvas.right(1219,681,button_role(game,0),20,QUIET);
        canvas.text(941,724,&money(hero_stack),29,CREAM);
        canvas.right(1219,724,&depth(hero_stack,hand.bb),23,GOLD);
        let revealed=state.face_up_board();
        let own=if !hand.live[0]{"已弃牌".into()}else if revealed>=3 && (hero_stack>0 || settled){
            let mut known=hand.board[..revealed].to_vec();known.extend(hand.hole[0]);
            category(rank(&known)).into()
        }else if hero_stack==0{"ALL IN".into()}else{format!("本轮投入  {}",money(hand.bets[0]))};
        canvas.text(941,759,&own,21,if hero_stack==0{RED}else{MINT});
        if state.beat==Beat::Deal && age>=0.91 && !game.quote(&state.career.memory).is_empty(){
            canvas.plaque(256.,514.,768.,72.,GOLD,0x211317,225);
            canvas.mid(640,560,&format!("{}   “{}”",opponent,game.quote(&state.career.memory)),24,CREAM);
        }
        if state.beat==Beat::Action && hand.last.is_some_and(|last|hand.all_ins.iter().any(|entry|entry.seat==last.0)){
            canvas.plaque(387.,267.,506.,69.,RED,0x511624,255);
            canvas.mid(640,311,&format!("ALL IN    ·    {}",banner(state,game)),26,LIGHT);
        }
        canvas.fade(0,783,1280,72,0x06050a,0,235,false);
        canvas.rect(0.,855.,1280.,105.,0x070609,255);
        if state.beat==Beat::Result{
            let gain=game.chips[0]-game.before[0];let won=gain>0;
            let winner=hand.main_winners[0];
            let title=if hand.main_winners.len()>1{"平分底池".to_owned()}else{format!("{}赢得底池",player(state,winner))};
            let explanation=if hand.showdown{
                let win=best_five(hand,winner).1;let rival=best_five(hand,1-winner).1;
                if win>>20!=rival>>20{format!("{}  >  {}",category(win),category(rival))}
                else{format!("{}    {}",category(win),settle_reason(win,rival,true))}
            }else{format!("{}弃牌",player(state,1-winner))};
            canvas.text(35,837,&title,27,GOLD);canvas.text(35,883,&explanation,23,CREAM);
            canvas.text(35,925,&format!("本手净变化   {}{}",if won{"+"}else{""},money(gain)),22,if gain>=0{MINT}else{RED});
            let refund=game.pot()-pool;
            if refund>0{
                let recipient=usize::from(hand.paid[1]>hand.paid[0]);
                canvas.text(477,885,"未跟注部分已退还",21,QUIET);
                canvas.text(477,925,&format!("{}    +{}",player(state,recipient),money(refund)),23,LIGHT);
            }
            canvas.right(1245,834,"J 暂停",20,QUIET);
            canvas.button(869,853,377,if game.chips.contains(&0){"查看冠军归属"}else{"下一手"},true,true);
        }else{
            let choice=state.beat==Beat::Choice;let available=state.action_slots();
            let caption=match state.beat{
                Beat::Deal=>format!("第 {} 手   ·   开始发牌",game.number),
                Beat::Board=>format!("{}  ·  发出公共牌",stage(state.visible)),
                Beat::Think=>format!("{} 正在思考",opponent),
                Beat::Reveal=>"双方亮牌".into(),Beat::Collect=>"分配底池".into(),
                _=>banner(state,game),
            };
            canvas.text(34,834,&caption,23,CREAM);
            if choice{
                if let Some(odds)=pot_odds(game){canvas.right(1245,812,&odds,18,GOLD);}
            }
            canvas.right(1245,834,if choice{"← → 选择    Enter 确认    J 暂停"}else{"Enter 跳过动画    J 暂停"},20,QUIET);
            Self::actions(canvas,state,choice,&available);
        }
    }
    fn actions(canvas:&mut Painter,state:&Session,choice:bool,available:&[usize]){
        let game=state.game();let hand=&game.hand;
        let call=hand.due().min(game.chips[0]);
        let middle=if !choice{"等待行动".into()}else if call==0{"过牌".into()}else if call==game.chips[0]{format!("全下跟注 {}",money(call))}else{format!("跟注 {}",money(call))};
        let action_titles=["弃牌",&middle,if hand.price==0{"下注"}else{"加注"}];
        for (index,title) in action_titles.iter().enumerate(){
            canvas.button(30+index as i32*411,856,397,title,choice && state.choice==index,choice&&available.contains(&index));
        }
    }
    fn push(canvas:&mut Painter,camera:Camera,from:(f32,f32),to:(f32,f32),progress:f32,amount:i32){
        let pieces=if amount>=12000{4}else{2};
        for index in 0..pieces{
            let local=smooth(progress*1.35-index as f32*0.09);
            let px=from.0+(to.0-from.0)*local+index as f32*14.;
            let py=from.1+(to.1-from.1)*local+index as f32*7.;
            stack(canvas,camera,px,py,25.,1+index%3,index%3,(local*PI).sin()*28.,local*3.+index as f32);
        }
    }
    fn modal(&mut self,title:&str){
        self.art.rect(0.,0.,1280.,960.,0x03050c,169);
        self.art.plaque(203.,211.,874.,554.,GOLD,0x11141b,254);
        self.art.mid(640,287,title,38,LIGHT);
        self.art.rect(284.,324.,712.,1.,GOLD,147);
    }
    fn wager(&mut self,state:&Session){
        let game=state.game();let hand=&game.hand;let maximum=hand.max_bet(&game.chips);
        self.modal(if state.amount==maximum{"全下 / ALL IN"}else if hand.price==0{"下注金额"}else{"本轮加注至"});
        let canvas=&mut self.art;
        canvas.display(640,395,&money(state.amount),57,GOLD);
        let additional=state.amount-hand.bets[0];
        canvas.mid(640,445,&format!("再投 {}    ·    余 {}    ·    {}",money(additional),money(game.chips[0]-additional),depth(game.chips[0]-additional,hand.bb)),25,CREAM);
        let minimum=state.preset(0);
        let progress=if maximum==minimum{1.}else{(state.amount-minimum) as f32/(maximum-minimum) as f32};
        let filled=SLIDER_WIDTH as f32*progress;
        let left=SLIDER_LEFT as f32;let top=SLIDER_TOP as f32;
        canvas.rect(left,top-3.,SLIDER_WIDTH as f32,6.,0x493b31,255);canvas.rect(left,top-3.,filled,6.,GOLD,255);
        canvas.oval(left+filled,top,10.,10.,LIGHT,255);
        canvas.text(SLIDER_LEFT,526,&money(minimum),21,QUIET);canvas.right(SLIDER_LEFT+SLIDER_WIDTH,526,&money(maximum),21,QUIET);
        for (index,label) in ["最小","半池","满池","全下"].iter().enumerate(){
            let active=state.preset(index)==state.amount && (index==3 || state.amount<maximum && (index==0||state.preset(index-1)!=state.amount));
            let start=287+index as i32*180;
            canvas.plaque(start as f32,543.,166.,51.,if active{GOLD}else{0x6C5743},if active{0x432f1c}else{0x1b1920},255);
            canvas.mid(start+83,577,label,23,if active{LIGHT}else{CREAM});
        }
        canvas.mid(640,630,"← →  调整 100     ↑ ↓  一个大盲     Q / E  快捷档位",21,QUIET);
        canvas.button(CONFIRM_LEFT,656,CONFIRM_WIDTH,"J  返回",false,true);
        canvas.button(CONFIRM_RIGHT,656,CONFIRM_WIDTH,if state.amount==maximum{"Enter  下一步"}else{"Enter  确认"},true,true);
    }
    fn confirm(&mut self,state:&Session){
        self.modal("确认全下？");let canvas=&mut self.art;
        let game=state.game();
        let call=matches!(state.request,Some(Move::Call));
        let total=game.hand.bets[0]+game.chips[0];
        let action=if call{"全下跟注"}else if game.hand.price==0{"全下下注"}else{"全下加注"};
        canvas.mid(640,368,&format!("{}    ·    本轮共投入 {}",action,money(total)),25,CREAM);
        canvas.mid(640,411,"本次再投入",21,QUIET);
        canvas.display(640,476,&money(game.chips[0]),60,GOLD);
        let detail=if state.mode!=Mode::Duel{
            "投入后剩余 0 筹码，按实际投入参与底池分配。".into()
        }else if call && game.hand.due()>game.chips[0]{
            format!("超出部分 {} 退还 Vega，双方直接摊牌。",money(game.hand.due()-game.chips[0]))
        }else{"投入后剩余 0 筹码，仍可参与摊牌。".into()};
        canvas.mid(640,529,&detail,24,QUIET);
        canvas.button(CONFIRM_LEFT,CONFIRM_TOP,CONFIRM_WIDTH,"返回",state.menu==0,true);
        canvas.button(CONFIRM_RIGHT,CONFIRM_TOP,CONFIRM_WIDTH,"确认全下",state.menu==1,true);
        canvas.mid(640,706,"← →  选择      Enter  确认      J  返回",22,QUIET);
    }
    fn pause(&mut self,state:&Session){
        self.modal("中场休息");let canvas=&mut self.art;
        for (index,title) in ["回到牌桌",if state.mode!=Mode::Duel{"排名与本手记录"}else{"交锋手册"},if state.quick{"动画速度    快速"}else{"动画速度    标准"},"保存并回酒店"].iter().enumerate(){
            canvas.button(320,353+index as i32*88,640,title,state.menu==index,true);
        }
        canvas.mid(640,733,if state.career.muted{"I  开启音效"}else{"I  关闭音效"},20,QUIET);
    }
    fn notebook(&mut self,state:&Session){
        self.modal("交锋手册    /    VEGA");let canvas=&mut self.art;let memory=&state.career.memory;
        let notes=[("冠军单挑",format!("{} 胜  {} 负",state.career.wins,state.career.losses)),
                   ("已完成手数",memory.total.hands.to_string()),("最大争夺底池",money(memory.best_pot)),
                   ("翻前加注 / 行动机会",format!("{} / {}",memory.raised,memory.opportunities)),
                   ("河牌主动下注后亮牌",format!("{} 次，其中失利 {} 次",memory.river_shown,memory.caught))];
        for (index,(key,value)) in notes.iter().enumerate(){
            canvas.text(278,382+index as i32*56,key,24,QUIET);canvas.right(1002,382+index as i32*56,value,24,CREAM);
        }
        canvas.mid(640,663,"Vega 会根据公开的交锋调整对你的打法。",22,GOLD);
        canvas.mid(640,719,"Enter  返回",23,CREAM);
    }
}
