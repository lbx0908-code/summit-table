use super::*;
use crate::dealer::Verb;
use crate::stats::position;

pub(super) struct Arena{
    full:Pixmap,empty:Pixmap,sides:Pixmap,scene:Pixmap,present:u16,
}

const SEAMS:[&[(usize,usize)];7]=[
    &[(0,95),(114,95),(119,107),(127,119),(151,136),(177,144),(199,145),(224,159),(231,156),(235,146),(251,151),(261,148),(274,149),(284,143),(291,132),(292,107),(293,101),(309,125),(336,176),(343,203),(355,221),(375,233),(403,236),(430,224),(530,248)],
    &[(0,295),(166,295),(191,293),(220,305),(250,309),(285,312),(530,316)],
    &[(0,518),(147,515),(246,533),(530,540)],
    &[(0,757),(530,757)],
    &[(0,1006),(530,1008)],
    &[(0,1231),(176,1231),(216,1222),(256,1218),(530,1190)],
    &[(0,1435),(123,1435),(136,1412),(152,1393),(172,1387),(194,1402),(211,1402),(229,1396),(246,1388),(254,1396),(270,1391),(288,1403),(304,1426),(333,1387),(345,1360),(366,1340),(388,1326),(414,1323),(530,1299)],
];

fn seam(points:&[(usize,usize)],row:usize)->usize{
    let next=points.partition_point(|&(down,_)|down<=row);
    let (start,left)=points[next-1];
    let (end,right)=points[next];
    (left*(end-row)+right*(row-start))/(end-start)
}

impl Arena{
    pub(super) fn new()->Self{
        let full=Pixmap::decode_png(include_bytes!("../../assets/scene/final.png")).unwrap();
        let empty=Pixmap::decode_png(include_bytes!("../../assets/scene/chairs.png")).unwrap();
        let sides=Pixmap::decode_png(include_bytes!("../../assets/scene/sides.png")).unwrap();
        for plate in [&full,&empty,&sides]{assert_eq!((plate.width(),plate.height()),(1536,1024));}
        Self{scene:full.clone(),full,empty,sides,present:0x1ff}
    }
    fn arrange(&mut self,ids:&[usize]){
        let occupied=ids.iter().fold(0u16,|mask,id|mask | (1<<id));
        if self.present==occupied{return;}
        self.present=occupied;
        let stride=self.full.width() as usize;
        for row in 0..530{
            let spans=SEAMS.map(|points|seam(points,row));
            let mut left=0;
            for (index,right) in spans.into_iter().chain([stride]).enumerate(){
                let id=index+1;
                let offset=(row*stride+left)*4;
                let range=offset..(row*stride+right)*4;
                let source=match id{
                    1|2 if !ids.contains(&1) && ids.contains(&2)=>&self.sides,
                    7|8 if !ids.contains(&8) && ids.contains(&7)=>&self.sides,
                    _ if occupied&(1<<id)!=0=>&self.full,
                    _=>&self.empty,
                };
                self.scene.data_mut()[range.clone()].copy_from_slice(&source.data()[range]);
                left=right;
            }
        }
    }
    fn draw(&mut self,canvas:&mut Painter,camera:Camera,ids:&[usize]){
        self.arrange(ids);
        let zoom=camera.zoom*1280./self.scene.width() as f32;
        let view=Transform::from_row(zoom,0.,0.,zoom,640.*(1.-camera.zoom)+camera.slide,534.-483.*camera.zoom);
        canvas.buffer.draw_pixmap(0,0,self.scene.as_ref(),&PixmapPaint{quality:FilterQuality::Bilinear,..Default::default()},view,None);
    }
}

#[derive(Clone,Copy)]
struct Seat{
    center:i32,top:i32,across:f32,down:f32,
}
const SEATS:[Seat;9]=[
    Seat{center:1006,top:641,across:640.,down:701.},
    Seat{center:107,top:448,across:148.,down:565.},
    Seat{center:187,top:314,across:243.,down:419.},
    Seat{center:350,top:253,across:370.,down:350.},
    Seat{center:543,top:241,across:549.,down:338.},
    Seat{center:737,top:241,across:731.,down:338.},
    Seat{center:930,top:253,across:910.,down:350.},
    Seat{center:1093,top:314,across:1037.,down:419.},
    Seat{center:1173,top:448,across:1132.,down:565.},
];
fn table_name(count:usize)->&'static str{
    match count{2=>"冠军单挑",3=>"三强争夺",_=>"决赛桌"}
}
fn name(state:&Session,seat:usize)->&'static str{super::player_name(state,seat)}
fn public_stack(state:&Session,seat:usize)->i32{
    let game=state.game();
    if state.beat==Beat::Result{game.chips[game.hand.ids[seat]]}else{game.behind(seat)}
}
fn seat_note(state:&Session,seat:usize)->(String,u32){
    let game=state.game();let hand=&game.hand;
    let id=hand.ids[seat];
    if state.beat==Beat::Result{
        if game.chips[id]==0{return (format!("第 {} 名",game.places[id]),RED);}
        let payout=game.award(seat);
        if payout>0{return (format!("收 {}",money(payout)),MINT);}
    }
    if !hand.live[seat]{return ("弃牌".into(),0xa69d9a);}
    if state.beat==Beat::Think && hand.actor==seat{return ("思考中".into(),GOLD);}
    if state.revealed(seat) && state.face_up_board()==5{return (category(best_five(hand,seat).1).into(),CREAM);}
    if game.behind(seat)==0{return ("全下".into(),RED);}
    let street=match state.visible{0=>0,3=>1,4=>2,_=>3};
    if let Some(line)=hand.announcements.iter().rev().find(|line|line.seat==seat && line.street==street){
        let action=match line.verb{
            Verb::Bet=>"下注",Verb::Raise|Verb::ThreeBet=>"加至",Verb::Call=>"跟注",Verb::Check=>"过牌",_=>"",
        };
        let label=if line.amount>0{format!("{} {}",action,money(line.amount))}else{action.into()};
        return (label,MINT);
    }
    if street==0 && hand.bets[seat]>0{return (money(hand.bets[seat]),CREAM);}
    ("".into(),QUIET)
}
fn nameplate(canvas:&mut Painter,state:&Session,seat:usize){
    let game=state.game();let hand=&game.hand;
    let id=hand.ids[seat];let at=SEATS[id];
    let acting=state.beat==Beat::Think && hand.actor==seat;
    let winner=matches!(state.beat,Beat::Collect|Beat::Result) && game.award(seat)>0;
    let gone=!hand.live[seat];
    let shade=if gone{0x19151a}else if acting{0x402719}else if winner{0x10382e}else{0x121621};
    let line=if acting{LIGHT}else if winner{MINT}else if gone{0x5e4542}else{0xad834b};
    let left=at.center-90;let top=at.top;
    canvas.plaque(left as f32,top as f32,180.,60.,line,shade,245);
    let cash=money(public_stack(state,seat));
    canvas.text(left+12,top+25,name(state,seat),22,if gone{QUIET}else{LIGHT});
    canvas.right(left+168,top+25,&cash,21,if gone{QUIET}else{CREAM});
    let tag=position(hand.ids.len(),hand.button,seat,false);
    let label=if state.table_player(seat)==0{tag.to_owned()}else{format!("{} · {}",tag,super::opponent_style(state,seat))};
    let (note,color)=seat_note(state,seat);
    let width=canvas.measure(&label,16,false);
    canvas.text(left+12,top+50,&label,16,if gone{QUIET}else{GOLD});
    let size=if canvas.measure(&note,19,false)+width>151{15}else{19};
    canvas.right(left+168,top+51,&note,size,color);
    if acting{
        canvas.rect((left+9) as f32,(top+56) as f32,162.*(1.-state.age/state.wait).max(0.),4.,GOLD,255);
    }
}

fn seat_pile(canvas:&mut Painter,camera:Camera,id:usize,amount:i32){
    if amount<=0{return;}
    let at=SEATS[id];
    let near=id==1 || id==8;
    let radius=if near{20.}else{15.};
    let sign=if id<=4{-1.}else{1.};
    let across=at.across+sign*if near{74.}else{59.};
    let pieces=(((amount as f32/60000.).sqrt()*13.).round() as usize).clamp(1,21);
    let second=pieces/3;
    stack(canvas,camera,across,at.down+12.,radius,pieces-second,2,0.,id as f32);
    stack(canvas,camera,across+radius*1.28*sign,at.down+22.,radius*0.91,second,id%2,0.,0.34);
}
fn dealer_button(canvas:&mut Painter,camera:Camera,id:usize){
    let (across,down)=[(405.,738.),(265.,560.),(338.,411.),(396.,404.),(594.,380.),
        (686.,380.),(884.,404.),(942.,411.),(1015.,560.)][id];
    let center=640.+(across-640.)*camera.zoom+camera.slide;
    let base=534.+(down-534.)*camera.zoom;
    let radius=if id==0{31.}else if id==1 || id==8{26.}else{21.};
    let height=radius*0.62;
    canvas.oval(center+3.,base+6.,radius+2.,height+2.,0x15050a,147);
    canvas.oval(center,base+4.,radius,height,0x826849,255);
    canvas.oval(center,base,radius,height,0xffefcb,255);
    canvas.oval(center,base,radius-3.,height-2.,0x685442,255);
    canvas.oval(center,base,radius-5.,height-3.,0xffefcb,255);
    let size=(radius*0.96) as u16;
    canvas.display(center.round() as i32,(base+radius*0.33).round() as i32,"D",size,0x261b14);
}
fn deal_pair(canvas:&mut Painter,deck:&Deck,camera:Camera,state:&Session,seat:usize,five:Option<[u8;5]>){
    let game=state.game();let hand=&game.hand;
    let id=hand.ids[seat];let at=SEATS[id];let hero=id==0;
    let folding=state.beat==Beat::Action && hand.last.is_some_and(|last|last.0==id);
    let discard=if hand.live[seat]{0.}else if folding{smooth(state.age/0.29)}else{1.};
    if discard>=1. && !hero{return;}
    let flipped=state.revealed(seat);
    let turn=if flipped{
        if state.beat==Beat::Reveal{smooth((state.age-seat as f32*0.028)/0.55)}else{1.}
    }else{0.};
    let near=id==1 || id==8;
    let width=if hero{154.}else if near{64.}else{51.};
    let height=if hero{151.}else if near{58.}else{44.};
    let order=(seat+hand.ids.len()-hand.button-1)%hand.ids.len();
    for index in 0..2{
        let delay=(index*hand.ids.len()+order) as f32*0.048;
        let travel=if state.beat==Beat::Deal{smooth((state.age-delay)/0.41)}else{1.};
        if travel==0.{continue;}
        let offset=if index==0{-1.}else{1.};
        let separation=if hero{0.54}else{0.31+turn*0.21};
        let direction=if hero{0.}else if id<5{1.}else{-1.};
        let px=at.across+offset*width*separation+direction*(7.+turn*12.);
        let py=at.down+if hero{discard*28.}else{0.};
        let card=hand.hole[seat][index];
        deck.card(canvas,camera,card,640.+(px-640.)*travel,426.+(py-426.)*travel,
            width*if hero{1.-discard*0.24}else{1.-discard},height*if hero{1.-discard*0.26}else{1.-discard},
            offset*if hero{0.104}else{0.10-turn*0.07}+(1.-travel)*1.2,
            if hero{travel}else{turn},(1.-travel)*24.,five.is_some_and(|best|best.contains(&card)));
    }
}

fn community(canvas:&mut Painter,deck:&Deck,camera:Camera,state:&Session,five:Option<[u8;5]>){
    let game=state.game();let hand=&game.hand;
    let pool=if matches!(state.beat,Beat::Collect|Beat::Result){game.settled_pot()}else{game.pot()};
    let label=format!("底池   {}",money(pool));
    canvas.oval(640.,410.,153.,26.,0x30040f,135);
    canvas.mid(640,420,&label,31,LIGHT);
    if !matches!(state.beat,Beat::Collect|Beat::Result){
        let count=((pool as f32/1200.).sqrt().round() as usize).clamp(2,11);
        for (offset,size,kind) in [(-177.,count,0),(-148.,count/2,1),(154.,count/2,2),(182.,count,3)]{
            stack(canvas,camera,640.+offset,419.,17.,size,kind,0.,offset);
        }
    }
    for index in 0..5{
        let center=640.+(index as f32-2.)*132.;
        if index<state.visible{
            let progress=state.board_progress(index);
            if progress==0.{continue;}
            let card=hand.board[index];
            deck.card(canvas,camera,card,center+(1020.-center)*(1.-progress),510.-(1.-progress)*40.,118.,102.,0.,progress,0.,five.is_some_and(|best|best.contains(&card)));
        }else{
            canvas.rect(center-57.,459.,114.,100.,0x290410,50);
            canvas.line(&[(center-55.,480.),(center-55.,459.),(center-33.,459.)],1.8,0xefad86,140);
            canvas.line(&[(center+34.,559.),(center+56.,559.),(center+56.,540.)],1.8,0xefad86,140);
        }
    }
    let status=if state.beat==Beat::Result{
        let winner=hand.main_winners[0];
        if hand.showdown{format!("{}    ·    {}",if hand.main_winners.len()>1{"平分主池"}else{name(state,winner)},category(best_five(hand,winner).1))}
        else{format!("{}  赢得底池",name(state,winner))}
    }else{format!("{}    ·    {} 人在局",stage(state.visible),hand.live.iter().filter(|&&live|live).count())};
    canvas.mid(640,603,&status,23,CREAM);
}

fn header(canvas:&mut Painter,state:&Session){
    let game=state.game();let hand=&game.hand;
    let count=hand.ids.len();
    canvas.rect(0.,0.,1280.,52.,0x0b0e17,255);
    canvas.fade(0,52,1280,32,0x0b0e17,242,0,false);
    canvas.emblem(34.,28.,19.,GOLD);
    let title=if state.mode==Mode::Tournament{"海港赛"}else{table_name(count)};
    canvas.text(65,37,&format!("{}  ·  {} 人    /    第 {:02} 手",title,count,game.number),23,LIGHT);
    canvas.mid(666,36,&format!("盲注  {} / {}     前注  {}",money(small_blind(hand.bb)),money(hand.bb),money(hand.ante)),21,CREAM);
    canvas.right(1248,37,"U   排名与记录",22,GOLD);
}

fn player_panel(canvas:&mut Painter,camera:Camera,state:&Session){
    let game=state.game();let hand=&game.hand;
    let chips=public_stack(state,0);
    let pieces=(((chips as f32/60000.).sqrt()*27.).round() as usize).min(45);
    for (index,fraction) in [0.26,0.45,0.29].into_iter().enumerate(){
        let count=if pieces>0{((pieces as f32*fraction).round() as usize).max(1)}else{0};
        stack(canvas,camera,180.+index as f32*73.,739.-if index==1{21.}else{0.},37.,count,index,0.,index as f32*1.3);
    }
    let revealed=state.face_up_board();
    let detail=if !hand.live[0]{"已弃牌"}else if revealed>=3{
        let mut known=hand.board[..revealed].to_vec();known.extend(hand.hole[0]);
        category(rank(&known))
    }else if chips==0{"全下"}else{"翻牌前"};
    let active=state.beat==Beat::Choice;
    let at=SEATS[0];
    let left=at.center-162;
    canvas.plaque(left as f32,at.top as f32,324.,126.,if active{LIGHT}else{GOLD},0x15131b,235);
    canvas.text(left+21,677,"你",27,LIGHT);
    canvas.text(left+66,676,position(hand.ids.len(),hand.button,0,true),21,QUIET);
    canvas.right(left+303,677,detail,22,MINT);
    canvas.text(left+21,719,&money(chips),31,CREAM);
    canvas.right(left+303,716,&depth(chips,hand.bb),23,GOLD);
    let line=if state.beat==Beat::Result{format!("本手投入  {}",money(game.before[0]-game.behind(0)))}
        else if game.behind(0)==0{"ALL IN".into()}else{format!("本轮投入  {}",money(hand.bets[0]))};
    canvas.text(left+21,751,&line,20,QUIET);
}

fn footer(canvas:&mut Painter,state:&Session){
    let game=state.game();let hand=&game.hand;
    let action=hand.announcements.last().map(|line|format!("{}    {}",name(state,line.seat),line.label(true)));
    canvas.fade(0,778,1280,77,0x080910,0,252,false);
    canvas.rect(0.,855.,1280.,105.,0x080910,255);
    canvas.right(1246,835,"J  暂停",21,QUIET);
    if state.beat==Beat::Choice{
        canvas.text(35,836,"轮到你",26,GOLD);
        let last=action.unwrap_or_else(||{
            if let Some(event)=hand.all_ins.last(){format!("{}  盲注全下  {}",name(state,event.seat),money(event.amount))}
            else{format!("大盲前注  {}",money(hand.ante))}
        });
        canvas.text(157,835,&last,23,CREAM);
        canvas.right(1114,835,"← →  选择    Enter  确认",20,QUIET);
        Screen::actions(canvas,state,true,&state.action_slots());
    }else if state.beat==Beat::Result{
        let net=game.chips[0]-game.before[0];
        let remaining=state.match_survivors();
        let out=if state.mode==Mode::Tournament{
            hand.ids.iter().filter(|&&id|game.chips[id]==0).count()
        }else{hand.ids.len()-game.survivors()};
        let pools=hand.pots.iter().filter(|pot|!pot.refund).count();
        let summary=if state.match_over(){
            let place=if state.mode==Mode::Tournament{state.tournament().finish.unwrap_or(0)}else{game.places[0]};
            format!("你的名次    第 {} 名",place)
        }
            else if out>0{format!("{} 人出局    ·    剩余 {} 人",out,remaining)}
            else{format!("第 {} 手结束    ·    剩余 {} 人",game.number,remaining)};
        canvas.text(35,835,&summary,26,LIGHT);
        canvas.text(35,891,"本手净变化",21,QUIET);
        canvas.text(179,893,&format!("{}{}",if net>0{"+"}else{""},money(net)),32,if net>=0{MINT}else{RED});
        let pool=if pools>1{format!("主池 + {} 个边池",pools-1)}else if hand.showdown{"摊牌结算".into()}else{"未摊牌".into()};
        let refund=game.pot()-game.settled_pot();
        let message=if refund>0{format!("{}    ·    退回 {}",pool,money(refund))}else{pool};
        canvas.text(422,889,&message,23,CREAM);
        canvas.text(35,929,"U  查看排名、本手复盘和淘汰名次",20,QUIET);
        let title=if state.match_over(){"查看赛果"}else if out>0 && remaining==2{"进入冠军单挑"}else if out>0 && remaining==3{"进入三强争夺"}else{"下一手"};
        canvas.button(869,853,377,title,true,true);
    }else{
        let caption=match state.beat{
            Beat::Deal=>format!("正在发牌    ·    第 {} 手",game.number),
            Beat::Board=>format!("{}    ·    发出公共牌",stage(state.visible)),
            Beat::Think=>format!("{}  正在思考",name(state,hand.actor)),
            Beat::Reveal=>"摊牌    ·    亮出未弃牌选手的底牌".into(),
            Beat::Collect=>"分配底池".into(),
            _=>action.unwrap_or_default(),
        };
        canvas.text(35,835,if state.mode==Mode::Tournament{"海港邀请赛    /    27 人锦标赛"}else{"海港邀请赛    /    九人决赛桌"},21,GOLD);
        canvas.text(35,898,&caption,30,CREAM);
        canvas.button(869,853,377,if hand.live[0] && game.behind(0)>0{"Enter  跳过动画"}else{"Enter  直接看结果"},false,true);
    }
}

impl Screen{
    pub(super) fn final_table(&mut self,state:&Session){
        let game=state.game();let hand=&game.hand;let canvas=&mut self.art;
        let zoom=match state.beat{
            Beat::Reveal=>0.018*(PI*(state.age/1.02).min(1.)).sin(),
            Beat::Board=>0.008*(PI*(state.age/0.86).min(1.)).sin(),
            _=>0.,
        };
        let camera=Camera{zoom:1.004+zoom+0.0015*(state.time*0.56).sin(),slide:1.3*(state.time*0.47).sin()};
        self.arena.draw(canvas,camera,&hand.ids);
        header(canvas,state);
        let five=if hand.showdown && matches!(state.beat,Beat::Collect|Beat::Result){Some(best_five(hand,hand.main_winners[0]).0)}else{None};
        for (seat,&id) in hand.ids.iter().enumerate().skip(1){
            seat_pile(canvas,camera,id,public_stack(state,seat));
            deal_pair(canvas,&self.deck,camera,state,seat,five);
            nameplate(canvas,state,seat);
        }
        community(canvas,&self.deck,camera,state,five);
        player_panel(canvas,camera,state);
        dealer_button(canvas,camera,hand.ids[hand.button]);
        deal_pair(canvas,&self.deck,camera,state,0,five);
        let pile=|id:usize|{
            let at=SEATS[id];
            if id==0{(242.,722.)}else{(at.across+if id<5{-60.}else{60.},at.down+8.)}
        };
        if state.beat==Beat::Action{
            if let Some((id,_,amount))=hand.last{
                if amount>0 && state.age<0.53{Self::push(canvas,camera,pile(id),(470.,410.),state.age/0.52,amount);}
            }
        }
        if state.beat==Beat::Collect{
            for (seat,&id) in hand.ids.iter().enumerate(){
                let amount=game.award(seat);
                if amount>0{Self::push(canvas,camera,(620.,407.),pile(id),state.age/0.82,amount);}
            }
        }
        footer(canvas,state);
    }

    pub(super) fn standings(&mut self,state:&Session){
        if state.return_to==Page::Harbor{
            self.modal(if state.mode==Mode::Tournament{"27 人海港赛    /    个人战绩"}else{"九人决赛桌    /    个人战绩"});
            let canvas=&mut self.art;
            if state.mode==Mode::Tournament{
                let record=&state.career.tournament_record;
                if state.career.tournament_last_won.is_some(){
                    let opponent=crate::poker::NAMES[record.last_opponent];
                    let result=if record.last_place==1{"冠军"}else{"亚军"};
                    let rows=[
                        ("最终名次",result.to_owned()),
                        ("冠军赛对手",opponent.to_owned()),
                        ("赛事事件",format!("{} 次",record.last_events.len())),
                        ("决赛起始筹码",format!("你 {}  ·  {}",money(record.last_championship_stacks[0]),money(record.last_championship_stacks[1]))),
                        ("决赛结束筹码",format!("你 {}  ·  {}",money(record.last_championship_result[0]),money(record.last_championship_result[1]))),
                        ("冠军赛记录",format!("{} 胜  {} 负",record.championship_wins,record.championship_losses)),
                    ];
                    for (index,(key,value)) in rows.iter().enumerate(){
                        canvas.text(248,374+index as i32*54,key,24,QUIET);
                        canvas.right(1032,374+index as i32*54,value,24,if index==0{GOLD}else{CREAM});
                    }
                    canvas.mid(640,710,"赛事记录已与普通 Vega 单挑分开统计",21,GOLD);
                    canvas.mid(640,759,"Enter  返回",23,CREAM);
                    return;
                }
                let best=record.places.iter().position(|&count|count>0).map_or(0,|index|index+1);
                let place=|rank:usize|if rank==0{"暂无".into()}else{format!("第 {} 名",rank)};
                let lines=[("完赛",record.places.iter().sum::<u32>().to_string()),("夺冠",record.places[0].to_string()),
                    ("前九名",record.places[..9].iter().sum::<u32>().to_string()),("最佳成绩",place(best)),("上场成绩",place(record.last_place))];
                canvas.text(278,392,"完赛",25,QUIET);canvas.right(1002,392,&lines[0].1,26,LIGHT);
                for (index,(key,value)) in lines.iter().enumerate().skip(1){
                    canvas.text(278,392+index as i32*60,key,25,QUIET);
                    canvas.right(1002,392+index as i32*60,value,26,LIGHT);
                }
                canvas.mid(640,719,"Alpha 5 · 27 人海港赛",23,GOLD);
                canvas.mid(640,759,"Enter  返回",23,CREAM);
                return;
            }
            let record=&state.career.record;
            let place=|rank:usize|if rank==0{"暂无".into()}else{format!("第 {} 名",rank)};
            let best=record.places.iter().position(|&count|count>0).map_or(0,|index|index+1);
            let lines=[("完赛",record.places.iter().sum::<u32>().to_string()),("夺冠",record.places[0].to_string()),
                ("前三名",record.places[..3].iter().sum::<u32>().to_string()),("最佳成绩",place(best)),("上场成绩",place(record.last_place))];
            for (index,(key,value)) in lines.iter().enumerate(){
                canvas.text(278,392+index as i32*60,key,25,QUIET);
                canvas.right(1002,392+index as i32*60,value,26,LIGHT);
            }
            canvas.mid(640,719,"Enter  返回",23,CREAM);
            return;
        }
        if state.mode==Mode::Tournament{
            let canvas=&mut self.art;
            let tour=state.tournament();
            canvas.rect(0.,0.,1280.,960.,0x03050c,169);
            canvas.plaque(133.,70.,1014.,820.,GOLD,0x10151e,254);
            canvas.text(190,139,if state.details{"合桌与淘汰记录"}else{"27 人海港赛    /    筹码排名"},36,LIGHT);
            canvas.right(1075,135,&format!("第 {} 手    ·    {} 人在赛    ·    {} 张桌",tour.number,tour.alive(),tour.tables.len()),22,GOLD);
            canvas.rect(190.,166.,900.,1.,GOLD,150);
            if !state.details{
                let order=tour.rank_order();
                for (index,&id) in order.iter().enumerate(){
                    let column=index/14;
                    let row=index%14;
                    let left=190+column as i32*445;
                    let baseline=207+row as i32*38;
                    let hero=id==0;
                    if hero{canvas.rect((left-12) as f32,(baseline-28) as f32,423.,38.,GOLD,25);}
                    let color=if hero{GOLD}else if tour.chips[id]==0{QUIET}else{CREAM};
                    let rank=if tour.chips[id]==0{
                        if tour.places[id]>0{tour.places[id]}
                        else{tour.last_eliminated.iter().position(|&out|out==id).map_or(27,|place|27-place)}
                    }else{1+tour.chips.iter().filter(|&&chips|chips>tour.chips[id]).count()};
                    canvas.text(left,baseline,&format!("{:02}",rank),19,color);
                    canvas.text(left+49,baseline,NAMES[id],21,color);
                    if tour.chips[id]>0{
                        canvas.right(left+296,baseline,&money(tour.chips[id]),21,color);
                        let table=tour.tables.iter().position(|table|table.ids.contains(&id)).map_or("-",|index|match index{0=>"1",1=>"2",_=>"3"});
                        canvas.right(left+408,baseline,&format!("桌 {}",table),18,QUIET);
                    }else{
                        canvas.right(left+408,baseline,"已出局",18,QUIET);
                    }
                }
                canvas.mid(640,722,"按 ← → 查看合桌记录    ·    金色高亮是你",20,QUIET);
            }else{
                let merge=if tour.last_merge{"刚刚完成合桌"}else{"最近一手的桌面变化"};
                canvas.mid(640,219,merge,29,if tour.last_merge{GOLD}else{CREAM});
                let eliminated=if tour.last_eliminated.is_empty(){"暂无淘汰选手".into()}
                    else{tour.last_eliminated.iter().map(|&id|NAMES[id]).collect::<Vec<_>>().join("    ")};
                canvas.text(230,286,"淘汰",23,QUIET);canvas.text(405,286,&eliminated,24,RED);
                canvas.text(230,351,"你所在的牌桌",23,QUIET);
                let table=tour.hero_table();
                for (index,&id) in table.ids.iter().enumerate(){
                    let baseline=382+index as i32*38;
                    canvas.text(405,baseline,NAMES[id],23,if id==0{GOLD}else{CREAM});
                    canvas.right(1018,baseline,&money(tour.chips[id]),22,if id==0{GOLD}else{QUIET});
                }
                canvas.mid(640,722,"合桌后会在下一手重新分配座位，当前手牌保持不变",20,QUIET);
            }
            canvas.button(246,748,380,if state.details{"← →  筹码排名"}else{"← →  合桌记录"},false,true);
            canvas.button(654,748,380,"Enter  返回",true,true);
            return;
        }
        let canvas=&mut self.art;
        let game=state.game();let hand=&game.hand;
        let settled=state.beat==Beat::Result;
        canvas.rect(0.,0.,1280.,960.,0x03050c,169);
        canvas.plaque(185.,109.,910.,755.,GOLD,0x10151e,254);
        let title=if state.details{if settled{"本手复盘"}else{"最近行动"}}else{"筹码排名"};
        canvas.text(248,183,title,36,LIGHT);
        canvas.right(1030,179,&format!("海港邀请赛    /    第 {} 手",game.number),23,GOLD);
        canvas.rect(248.,206.,782.,1.,GOLD,150);
        if !state.details{
            let stacks=if settled{&game.chips}else{&game.before};
            let mut order:Vec<_>=(0..hand.ids.len()).collect();
            order.sort_by_key(|&id|(std::cmp::Reverse(stacks[id]),game.places[id]));
            for (index,&id) in order.iter().enumerate(){
                let baseline=262+index as i32*49;
                let out=stacks[id]==0;
                let rank=if out{game.places[id]}else{1+stacks.iter().filter(|&&chips|chips>stacks[id]).count()};
                let color=if id==0{GOLD}else if out{0x968e8c}else{CREAM};
                if id==0{canvas.rect(245.,(baseline-33) as f32,790.,45.,GOLD,25);}
                canvas.text(266,baseline,&format!("{:02}",rank),23,color);
                canvas.text(364,baseline,name(state,id),25,color);
                if out{
                    canvas.right(1014,baseline,&format!("第 {} 名出局",rank),22,color);
                }else{
                    canvas.right(761,baseline,&money(stacks[id]),25,color);
                    canvas.right(1014,baseline,&depth(stacks[id],hand.bb),23,color);
                }
            }
            canvas.mid(640,715,if settled{"本手结算后的排名"}else{"按本手开始时的筹码排名，暂不计入本手输赢"},21,QUIET);
        }else if settled{
            let winner=hand.main_winners.first().copied().unwrap_or(0);
            let result=if hand.showdown{
                let kind=category(best_five(hand,winner).1);
                if hand.main_winners.len()>1{format!("平分主池  ·  {}",kind)}else{format!("{}  ·  {}",name(state,winner),kind)}
            }else{format!("{} 弃牌获胜",name(state,winner))};
            let net=game.chips[0]-game.before[0];
            canvas.text(264,238,"结果",21,QUIET);
            canvas.text(388,238,&result,22,GOLD);
            canvas.right(1014,238,&format!("净变化 {}{}",if net>=0{"+"}else{""},money(net)),21,if net>=0{MINT}else{RED});
            let rows=hand.pots.iter().map(|pot|pot.shares.len().div_ceil(3)).sum::<usize>().max(9);
            let mut row=0;let mut side=0;
            for pot in &hand.pots{
                let label=if pot.refund{"退还".into()}else if side==0{"主池".into()}else{format!("边池 {}",side)};
                if !pot.refund{side+=1;}
                let line=pot.shares.iter().map(|&(seat,amount)|format!("{}  {}",name(state,seat),money(amount))).collect::<Vec<_>>();
                for group in line.chunks(3){
                    let baseline=284+(row*404/rows) as i32;
                    canvas.text(264,baseline,&label,23,GOLD);
                    canvas.text(388,baseline,&group.join("     "),22,CREAM);
                    row+=1;
                }
            }
            canvas.mid(640,717,&format!("实际争夺  {}    ·    未跟注退还  {}",money(game.settled_pot()),money(game.pot()-game.settled_pot())),22,QUIET);
        }else{
            if hand.announcements.is_empty(){canvas.mid(640,456,"本手尚无人行动",25,QUIET);}
            for (index,line) in hand.announcements.iter().rev().take(9).enumerate(){
                let baseline=262+index as i32*49;
                canvas.text(265,baseline,stage([0,3,4,5][line.street]),22,QUIET);
                canvas.text(462,baseline,name(state,line.seat),24,CREAM);
                canvas.right(1012,baseline,&line.label(true),23,GOLD);
            }
            canvas.mid(640,717,"最近九次行动，最新一条在上方",21,QUIET);
        }
        canvas.button(246,748,380,if state.details{"← →  筹码排名"}else if settled{"← →  本手分配"}else{"← →  最近行动"},false,true);
        canvas.button(654,748,380,"Enter  返回",true,true);
    }
}
