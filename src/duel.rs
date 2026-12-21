use crate::audio::Cue;
use crate::dealer::Verb;
use crate::poker::{Dice,Hand,Move,Tour,TournamentEvent,TournamentEventKind,CHIP,FIELD,STACK};
use crate::stats::{self,Totals};
use serde::{Deserialize,Serialize};
use std::{fs,io::{self,Write},path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH}};

pub const LEVELS:[i32;15]=[1200,1600,2400,3200,4800,6400,9600,12800,20000,30000,60000,120000,200000,320000,540000];
pub const FINALISTS:[&str;9]=["你","Rio","Alba","Sable","Vega","Cruz","Noor","Wolf","Kai"];
#[derive(Clone,Copy,PartialEq,Debug)]
pub enum Mode{Final,Duel,Tournament}
impl Mode{
    pub fn next(self)->Self{
        match self{Self::Final=>Self::Duel,Self::Duel=>Self::Tournament,Self::Tournament=>Self::Final}
    }
    pub fn previous(self)->Self{
        match self{Self::Final=>Self::Tournament,Self::Duel=>Self::Final,Self::Tournament=>Self::Duel}
    }
}
pub fn seed()->u64{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64}
pub fn location(folder:&str)->PathBuf{
    std::env::var_os("GIZLET_SAVE_DIR").map(PathBuf::from).unwrap_or_else(||{
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
            .join("Library/Application Support")
    }).join(folder).join("career.json")
}

#[derive(Default,Serialize,Deserialize)]
pub struct Record{
    pub places:[u32;9],pub last_place:usize,pub last_hands:usize,
}
#[derive(Default,Serialize,Deserialize)]
pub struct TournamentRecord{
    pub places:[u32;FIELD],pub last_place:usize,pub last_hands:usize,
    #[serde(default)]
    pub last_opponent:usize,
    #[serde(default)]
    pub last_championship_stacks:[i32;2],
    #[serde(default)]
    pub last_championship_result:[i32;2],
    #[serde(default)]
    pub last_events:Vec<crate::poker::TournamentEvent>,
    #[serde(default)]
    pub championship_wins:u32,
    #[serde(default)]
    pub championship_losses:u32,
}
#[derive(Default,Serialize,Deserialize)]
pub struct Career{
    #[serde(rename="game")]
    pub duel:Option<Game>,pub wins:u32,pub losses:u32,pub hero_last_won:Option<bool>,
    pub memory:Memory,pub muted:bool,
    #[serde(default)]
    pub finals:Option<Game>,
    #[serde(default)]
    pub record:Record,
    #[serde(default)]
    pub tournament:Option<Tour>,
    #[serde(default)]
    pub tournament_record:TournamentRecord,
    #[serde(default)]
    pub final_duel:bool,
    #[serde(default)]
    pub tournament_last_won:Option<bool>,
    #[serde(default)]
    pub championship:Option<Game>,
    #[serde(default)]
    pub championship_opponent:usize,
    #[serde(default)]
    pub championship_start:[i32;2],
}
#[derive(Default,Clone,Serialize,Deserialize)]
pub struct Memory{
    pub river_shown:u32,pub caught:u32,pub raised:u32,pub opportunities:u32,
    pub best_pot:i32,pub total:Totals,
}
impl Memory{
    fn observe(&mut self,hand:&Hand,net:i32){
        if let Some(hand_stats)=stats::summarize(hand,net){self.total.add(&hand_stats);}
        if hand.decisions.as_deref().unwrap_or(&[]).iter().any(|step|step.id==0 && step.street==0){
            self.opportunities+=1;
            if hand.announcements.iter().any(|item|item.seat==0 && item.street==0 && matches!(item.verb,Verb::Raise|Verb::ThreeBet|Verb::AllIn)){self.raised+=1;}
        }
        if hand.showdown&&hand.announcements.iter().any(|item|item.seat==0 && item.street==3 && matches!(item.verb,Verb::Bet|Verb::Raise|Verb::AllIn)){
            self.river_shown+=1;
            if net<0{self.caught+=1;}
        }
        self.best_pot=self.best_pot.max(contested(hand));
    }
}
fn contested(hand:&Hand)->i32{
    hand.pots.iter().filter(|pot|!pot.refund).flat_map(|pot|&pot.shares).map(|(_,share)|*share).sum()
}
impl Career{
    pub fn active(&self,mode:Mode)->Option<&Game>{
        match mode{
            Mode::Final=>self.finals.as_ref(),
            Mode::Duel=>if self.final_duel{self.championship.as_ref()}else{self.duel.as_ref()},
            Mode::Tournament=>None,
        }
    }
    pub fn slot(&mut self,mode:Mode)->&mut Option<Game>{
        match mode{
            Mode::Final=>&mut self.finals,
            Mode::Duel=>if self.final_duel{&mut self.championship}else{&mut self.duel},
            Mode::Tournament=>panic!("tournament has no game slot"),
        }
    }
    pub fn has_active(&self,mode:Mode)->bool{
        match mode{
            Mode::Final=>self.finals.is_some(),
            Mode::Duel=>self.active(Mode::Duel).is_some(),
            Mode::Tournament=>self.tournament.is_some(),
        }
    }
    pub fn load(path:&Path)->io::Result<Self>{
        match fs::read(path){
            Ok(bytes)=>Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind()==io::ErrorKind::NotFound=>Ok(Self::default()),
            Err(error)=>Err(error),
        }
    }
    #[allow(dead_code)]
    pub fn load_profile(path:&Path,previous:&Path)->io::Result<Self>{
        if path.try_exists()? || !previous.try_exists()?{return Self::load(path);}
        let career=Self::load(previous)?;
        career.save(path)?;
        Ok(career)
    }
    pub fn save(&self,path:&Path)->io::Result<()>{
        let folder=path.parent().unwrap();fs::create_dir_all(folder)?;
        let mut temp=tempfile::NamedTempFile::new_in(folder)?;
        temp.write_all(&serde_json::to_vec(self)?)?;temp.as_file().sync_all()?;temp.persist(path)?;Ok(())
    }
    fn record_hand(&mut self,mode:Mode){
        if mode==Mode::Tournament{return;}
        let game=self.slot(mode).as_mut().unwrap();
        if !game.hand.done{return;}
        match mode{
            Mode::Final=>game.record_places(),
            Mode::Duel=>{
                let (hand,net)={
                    let game=self.active(Mode::Duel).unwrap();
                    (game.hand.clone(),game.chips[0]-game.before[0])
                };
                self.memory.observe(&hand,net);
            }
            Mode::Tournament=>unreachable!("tournament hands are tracked by Tour"),
        }
    }
    fn vega_action(&mut self)->Move{
        let memory=self.memory.clone();
        self.slot(Mode::Duel).as_mut().unwrap().vega(&memory)
    }
    pub fn finish(&mut self,mode:Mode){
        if mode==Mode::Tournament{
            if let Some(tour)=self.tournament.take(){
                if let Some(place)=tour.finish{
                    self.tournament_record.places[place.saturating_sub(1).min(FIELD-1)]+=1;
                    self.tournament_record.last_place=place;
                    self.tournament_record.last_hands=tour.number;
                }else{
                    self.tournament=Some(tour);
                }
            }
            return;
        }
        if !self.active(mode).is_some_and(Game::over){return;}
        let game=self.slot(mode).take().unwrap();
        match mode{
            Mode::Duel=>{
                let won=game.chips[0]>0;
                let tournament_final=self.final_duel;
                if tournament_final{
                    self.tournament_last_won=Some(won);
                    self.tournament_record.last_championship_stacks=self.championship_start;
                    self.tournament_record.last_championship_result=[game.chips[0],game.chips[1]];
                    if won{self.tournament_record.championship_wins+=1;}
                    else{self.tournament_record.championship_losses+=1;}
                    if let Some(tour)=self.tournament.take(){
                        let place=if won{1}else{2};
                        self.tournament_record.places[place-1]+=1;
                        self.tournament_record.last_place=place;
                        self.tournament_record.last_hands=tour.number;
                        self.tournament_record.last_opponent=self.championship_opponent;
                        self.tournament_record.last_events=tour.events.clone();
                    }
                }else{
                    self.tournament_last_won=None;
                    if won{self.wins+=1;}else{self.losses+=1;}
                }
                self.final_duel=false;
                self.hero_last_won=Some(won);
            }
            Mode::Final=>{
                self.record.places[game.places[0]-1]+=1;
                self.record.last_place=game.places[0];
                self.record.last_hands=game.number;
            }
            Mode::Tournament=>unreachable!("tournament finishes above"),
        }
    }
}

#[derive(Serialize,Deserialize)]
pub struct Game {
    pub chips:Vec<i32>,pub before:Vec<i32>,pub hand:Hand,pub dice:Dice,pub number:usize,
    #[serde(default)]
    pub places:[usize;9],
}
impl Game{
    pub fn new(mode:Mode,start:u64)->Self{
        let size=if mode==Mode::Final{FINALISTS.len()}else{2};
        let mut dice=Dice(start);let mut chips=vec![STACK;size];let before=chips.clone();
        let button=dice.pick(size);
        let hand=Hand::start((0..size).collect(),button,LEVELS[0],&mut chips,&mut dice);
        Self{chips,before,hand,dice,number:1,places:[0;9]}
    }
    pub fn from_stacks(stacks:[i32;2],bb:i32,start:u64)->Self{
        let mut chips=stacks.to_vec();
        let before=chips.clone();
        let mut dice=Dice(start);
        let button=dice.pick(2);
        let hand=Hand::start(vec![0,1],button,bb,&mut chips,&mut dice);
        Self{chips,before,hand,dice,number:1,places:[0;9]}
    }
    pub fn survivors(&self)->usize{self.chips.iter().filter(|&&stack|stack>0).count()}
    pub fn over(&self)->bool{self.hand.done && (self.chips[0]==0 || self.survivors()==1)}
    fn record_places(&mut self){
        let remaining=self.survivors();
        for &id in &self.hand.ids{
            if self.chips[id]==0{
                let higher=self.hand.ids.iter().filter(|&&other|self.chips[other]==0 && self.before[other]>self.before[id]).count();
                self.places[id]=remaining+1+higher;
            }else if remaining==1{self.places[id]=1;}
        }
    }
    fn big_blind(&self)->usize{
        (self.hand.button+if self.hand.ids.len()==2{1}else{2})%self.hand.ids.len()
    }
    pub fn next(&mut self){
        if !self.hand.done || self.over(){return;}
        let ids:Vec<_>=self.hand.ids.iter().copied().filter(|&id|self.chips[id]>0).collect();
        let old_big=self.hand.ids[self.big_blind()];
        let next_big=ids.iter().position(|&id|id>old_big).unwrap_or(0);
        let button=(next_big+ids.len()-if ids.len()==2{1}else{2})%ids.len();
        self.number+=1;self.before.clone_from(&self.chips);
        let blind=LEVELS[((self.number-1)/4).min(LEVELS.len()-1)].min(STACK*self.chips.len() as i32);
        self.hand=Hand::start(ids,button,blind,&mut self.chips,&mut self.dice);
    }
    pub fn behind(&self,seat:usize)->i32{
        self.before[self.hand.ids[seat]]-self.hand.paid[seat]-if seat==self.big_blind(){self.hand.ante}else{0}
    }
    pub fn pot(&self)->i32{self.hand.ante+self.hand.paid.iter().sum::<i32>()}
    pub fn award(&self,seat:usize)->i32{
        self.hand.pots.iter().filter(|pot|!pot.refund).flat_map(|pot|&pot.shares)
            .filter(|(id,_)|*id==seat).map(|(_,amount)|*amount).sum()
    }
    pub fn settled_pot(&self)->i32{contested(&self.hand)}
    pub fn hero_acts(&self)->bool{
        !self.hand.done && self.hand.ids.get(self.hand.actor).copied()==Some(0)
    }
    pub fn quote(&self,memory:&Memory)->&'static str{
        if memory.caught>=2 && self.number%4==1{"上次那笔河牌重注，我还记得。"}
        else if self.number>1 && self.number%4==1{"盲注涨了。你还打算等多久？"}
        else if self.number==1 && memory.total.hands==0{"三年前你倒在第十名。今天只剩我们两个。"}
        else if self.number==1{"上次的牌局，你还记得多少？"}
        else if self.number%6==0{"你看牌的速度，还是和以前一样。"}
        else{""}
    }
    pub fn vega(&mut self,memory:&Memory)->Move{
        let action=self.hand.ai(&self.chips,&mut self.dice);
        let hand=&self.hand;
        let due=hand.due();
        if matches!(action,Move::Fold) && hand.street==3 && memory.caught>=2 &&
            memory.caught*2>=memory.river_shown && due>0 && due<=self.pot()/3 && due<self.chips[1]/3{
            let mut cards=hand.board.to_vec();cards.extend(hand.hole[1]);
            let pair=crate::poker::rank(&cards)>>20;
            if pair>crate::poker::rank(&hand.board)>>20 && self.dice.pick(100)<40{return Move::Call;}
        }
        if matches!(action,Move::Call) && hand.street==0 && memory.opportunities>=6 && memory.raised*2>memory.opportunities &&
            hand.price>hand.bb && hand.price<=hand.bb*3 && hand.may_raise(&self.chips) && self.chips[1]>hand.bb*15 &&
            hand.hole[1].iter().any(|card|card%13>=10) && self.dice.pick(100)<30{
            return Move::Raise(hand.raise_target(hand.price*3,&self.chips));
        }
        action
    }
}

#[derive(Clone,Copy,PartialEq,Debug)]
pub enum Page{Harbor,Table,Amount,Confirm,Pause,Notes,Ending}
#[derive(Clone,Copy,PartialEq,Debug)]
pub enum Beat{Deal,Think,Choice,Action,Board,Reveal,Collect,Result}
#[derive(Clone,Copy,PartialEq,Debug)]
pub enum Input{Left,Right,Up,Down,Ok,Back,Sound,Book,Boost,Lower}

pub struct Session {
    pub mode:Mode,pub details:bool,
    pub career:Career,pub page:Page,pub beat:Beat,pub time:f32,pub age:f32,pub choice:usize,pub amount:i32,
    pub request:Option<Move>,pub visible:usize,pub previous:usize,pub wait:f32,pub changed:bool,pub cue:Option<Cue>,
    pub return_to:Page,pub menu:usize,pub leave:bool,pub save_error:bool,pub message:f32,pub quick:bool,pub gaze:f32,
    pub view:Option<Game>,pub table_players:Vec<usize>,
}
impl Session{
    pub fn auto_action(&mut self,action:Move){
        assert!(self.beat==Beat::Choice && self.game().hero_acts());
        self.offer(action);
        if self.page==Page::Confirm{self.key(Input::Right);self.key(Input::Ok);}
    }
    pub fn new(career:Career)->Self{
        let mode=if career.final_duel && career.championship.is_some(){Mode::Duel}
            else if career.tournament_last_won.is_some(){Mode::Tournament}
            else if career.tournament.is_some(){Mode::Tournament}
            else if career.duel.is_some() && career.finals.is_none(){Mode::Duel}else{Mode::Final};
        Self{career,mode,details:false,page:Page::Harbor,beat:Beat::Deal,time:0.,age:0.,choice:1,amount:0,request:None,visible:0,previous:0,
            wait:0.,changed:false,cue:None,return_to:Page::Table,menu:0,leave:false,save_error:false,message:0.,quick:false,gaze:0.,
            view:None,table_players:vec![]}
    }
    pub fn game(&self)->&Game{
        if self.mode==Mode::Tournament{self.view.as_ref().expect("tournament view is ready")}
        else{self.career.active(self.mode).unwrap()}
    }
    pub fn table_player(&self,seat:usize)->usize{
        self.table_players.get(seat).copied().unwrap_or_else(||self.game().hand.ids[seat])
    }
    pub fn tournament(&self)->&Tour{self.career.tournament.as_ref().expect("tournament is active")}
    pub fn tournament_over(&self)->bool{
        self.mode==Mode::Tournament && self.tournament().finish.is_some()
    }
    pub fn match_over(&self)->bool{
        if self.mode==Mode::Tournament{self.tournament_over()}else{self.game().over()}
    }
    pub fn match_survivors(&self)->usize{
        if self.mode==Mode::Tournament{self.tournament().alive()}else{self.game().survivors()}
    }
    fn sync_tournament_view(&mut self){
        let tour=self.career.tournament.as_ref().expect("tournament is active");
        let source=tour.hand.as_ref().expect("tournament hand is ready");
        let hero=source.ids.iter().position(|&id|id==0).expect("hero is seated");
        let order=(0..source.ids.len()).map(|offset|(hero+offset)%source.ids.len()).collect::<Vec<_>>();
        let players=order.iter().map(|&seat|source.ids[seat]).collect::<Vec<_>>();
        let hand=source.remap_seats(&order,(0..players.len()).collect());
        let chips=players.iter().map(|&id|tour.chips[id]).collect();
        let before=players.iter().map(|&id|tour.before.get(id).copied().unwrap_or(tour.chips[id])).collect();
        let mut places=[0;9];
        if let Some(place)=tour.finish{places[0]=place;}
        self.table_players=players;
        self.view=Some(Game{chips,before,hand,dice:tour.dice.clone(),number:tour.number,places});
    }
    fn start_final_duel(&mut self){
        let (hero,opponent_id,opponent,bb,seed)={
            let tour=self.tournament();
            let opponent=tour.heads_up_opponent().expect("championship opponent must exist");
            (
                tour.chips[0],
                opponent,
                tour.chips[opponent],
                tour.hand.as_ref().map(|hand|hand.bb).unwrap_or(1200),
                tour.dice.0,
            )
        };
        self.career.championship=Some(Game::from_stacks([hero,opponent],bb,seed));
        self.career.final_duel=true;
        self.career.championship_opponent=opponent_id;
        self.career.championship_start=[hero,opponent];
        if let Some(tour)=self.career.tournament.as_mut(){
            tour.events.push(TournamentEvent{
                hand:tour.number,
                kind:TournamentEventKind::Championship,
                players:vec![0,opponent_id],
                from_tables:tour.tables.len(),
                to_tables:1,
            });
        }
        self.mode=Mode::Duel;
        self.page=Page::Table;
        self.table_players=vec![0,1];
        self.view=None;
        self.deal();
        self.changed=true;
    }
    pub fn enter(&mut self,mode:Mode,start:u64){
        self.mode=mode;self.page=Page::Table;self.gaze=0.;self.details=false;
        if mode==Mode::Tournament{
            self.career.tournament_last_won=None;
            let fresh=self.career.tournament.is_none();
            if self.career.tournament.is_none(){
                self.career.tournament=Some(Tour::new(false,start));self.changed=true;
            }
            self.sync_tournament_view();
            if fresh{self.deal();}
            else{
                self.visible=self.game().hand.visible();
                if self.game().hand.done{self.phase(Beat::Result);}else{self.continue_play();}
            }
            return;
        }
        if mode==Mode::Duel && !self.career.final_duel{self.career.tournament_last_won=None;}
        if self.career.active(mode).is_none(){
            *self.career.slot(mode)=Some(Game::new(mode,start));self.changed=true;
            self.table_players=self.game().hand.ids.clone();
            self.deal();
        }else{
            self.table_players=self.game().hand.ids.clone();
            self.visible=self.game().hand.visible();
            if self.game().hand.done{self.phase(Beat::Result);}else{self.continue_play();}
        }
    }
    fn phase(&mut self,beat:Beat){self.beat=beat;self.age=0.;}
    fn deal(&mut self){
        self.visible=0;self.previous=0;self.choice=1;
        self.phase(Beat::Deal);self.cue=Some(Cue::Deal);
        self.career.record_hand(self.mode);
    }
    fn continue_play(&mut self){
        let game=self.game();
        if game.hand.done{
            if game.hand.showdown{self.phase(Beat::Reveal);self.cue=Some(Cue::Flip);}
            else{self.phase(Beat::Collect);self.cue=Some(Cue::Pot);}
        }else if game.hero_acts(){self.choice=1;self.phase(Beat::Choice);}
        else{
            let pressure=(game.hand.due() as f32/game.chips[game.hand.ids[game.hand.actor]].max(1) as f32).min(1.);
            let variation=((game.number*13+game.hand.announcements.len()*7)%10) as f32;
            self.wait=if matches!(self.mode,Mode::Final|Mode::Tournament){
                0.26+variation*0.032+0.42*pressure
            }else{0.95+variation*0.07+0.75*pressure};
            self.phase(Beat::Think);
        }
    }
    fn act(&mut self,action:Move){
        let before;
        let played=if self.mode==Mode::Tournament{
            let tour=self.career.tournament.as_mut().unwrap();
            before=tour.hand.as_ref().unwrap().all_ins.len();
            tour.play(action)
        }else{
            let game=self.career.slot(self.mode).as_mut().unwrap();
            before=game.hand.all_ins.len();
            game.hand.play(action,&mut game.chips)
        };
        if !played{return;}
        if self.mode==Mode::Tournament{self.sync_tournament_view();}
        let game=self.game();
        self.cue=Some(if game.hand.all_ins.len()>before{Cue::AllIn}else{match action{
            Move::Fold=>Cue::Fold,Move::Raise(_)=>Cue::Raise,
            Move::Call if game.hand.last.unwrap().2==0=>Cue::Check,_=>Cue::Chips,
        }});
        self.career.record_hand(self.mode);
        self.changed=true;self.page=Page::Table;self.choice=1;self.phase(Beat::Action);
    }
    fn offer(&mut self,action:Move){
        let game=self.game();
        let all_in=match action{Move::Call=>game.hand.due()>=game.chips[0],Move::Raise(target)=>target==game.hand.max_bet(&game.chips),_=>false};
        if all_in{self.page=Page::Confirm;self.request=Some(action);self.menu=0;self.cue=Some(Cue::Check);}
        else{self.act(action);}
    }
    pub fn face_up(&self)->bool{
        self.game().hand.showdown && matches!(self.beat,Beat::Reveal|Beat::Board|Beat::Collect|Beat::Result)
    }
    pub fn revealed(&self,seat:usize)->bool{
        self.game().hand.live[seat] && self.face_up()
    }
    pub fn board_progress(&self,index:usize)->f32{
        if self.beat!=Beat::Board || index<self.previous{return 1.;}
        crate::art::smooth((self.age-(index-self.previous) as f32*0.115)/0.53)
    }
    pub fn face_up_board(&self)->usize{
        (0..self.visible).take_while(|&index|self.board_progress(index)>=0.5).count()
    }
    pub fn action_slots(&self)->Vec<usize>{
        let game=self.game();
        let mut slots=vec![1];
        if game.hand.due()>0{slots.insert(0,0);}
        if game.hand.may_raise(&game.chips){slots.push(2);}
        slots
    }
    pub fn preset(&self,index:usize)->i32{
        let game=self.game();let hand=&game.hand;
        let pot=game.pot()+hand.due();
        let value=match index{
            0=>hand.minimum(),1=>hand.price+pot/2,2=>hand.price+pot,
            _=>hand.max_bet(&game.chips),
        };
        hand.raise_target(value,&game.chips)
    }
    fn close_confirmation(&mut self){
        let action=self.request.take().unwrap();
        self.page=if matches!(action,Move::Raise(_)){Page::Amount}else{Page::Table};
        self.menu=0;
    }
    pub fn key(&mut self,key:Input){
        use Input::*;
        if key==Sound{self.career.muted=!self.career.muted;self.changed=true;self.message=1.2;return;}
        let forward=matches!(key,Right|Down);
        let nav=matches!(key,Left|Right|Up|Down);
        match self.page{
            Page::Harbor=>{
                if key==Left{self.mode=self.mode.previous();}
                if key==Right{self.mode=self.mode.next();}
                if key==Back{self.leave=true;}
                if key==Book{self.return_to=Page::Harbor;self.page=Page::Notes;self.details=false;}
                if key==Ok{self.enter(self.mode,seed());}
            }
            Page::Table=>{
                if key==Back{self.page=Page::Pause;self.menu=0;return;}
                if key==Book{
                    self.return_to=Page::Table;
                    self.page=Page::Notes;
                    self.details=self.mode==Mode::Final && self.beat==Beat::Result;
                    return;
                }
                match self.beat{
                    Beat::Choice=>{
                        if nav{
                            let slots=self.action_slots();
                            let current=slots.iter().position(|&item|item==self.choice).unwrap_or(0);
                            self.choice=slots[(current+if forward{1}else{slots.len()-1})%slots.len()];
                        }
                        if key==Ok{
                            match self.choice{
                                0=>self.offer(Move::Fold),1=>self.offer(Move::Call),
                                _=>{self.amount=self.preset(1);self.page=Page::Amount;}
                            }
                        }
                    }
                    Beat::Result if key==Ok=>{
                        if self.mode==Mode::Tournament && self.tournament().heads_up_ready(){
                            self.start_final_duel();
                        }else if self.match_over(){
                            let won=self.game().chips[0]>0;
                            self.career.finish(self.mode);self.page=Page::Ending;
                            self.cue=Some(if won{Cue::Stage}else{Cue::Out});
                        }else{
                            if self.mode==Mode::Tournament{
                                self.career.tournament.as_mut().unwrap().next();
                                self.sync_tournament_view();
                            }else{
                                self.career.slot(self.mode).as_mut().unwrap().next();
                                self.table_players=self.game().hand.ids.clone();
                            }
                            self.deal();
                        }
                        self.changed=true;
                    }
                    _=>if key==Ok{
                        self.advance();
                        if self.mode==Mode::Final{
                            while !matches!(self.beat,Beat::Choice|Beat::Result){self.advance();}
                        }
                    },
                }
            }
            Page::Amount=>{
                let hand=&self.game().hand;
                let step=match key{Left=>-CHIP,Right=>CHIP,Up=>hand.bb,Down=>-hand.bb,_=>0};
                self.amount=hand.raise_target(self.amount+step,&self.game().chips);
                if key==Boost||key==Lower{
                    let mut amounts:Vec<_>=(0..4).map(|slot|self.preset(slot)).collect();
                    amounts.sort();amounts.dedup();
                    self.amount=if key==Boost{amounts.iter().copied().find(|&size|size>self.amount).unwrap_or(*amounts.last().unwrap())}
                        else{amounts.iter().rev().copied().find(|&size|size<self.amount).unwrap_or(amounts[0])};
                }
                if key==Ok{self.offer(Move::Raise(self.amount));}
                if key==Back{self.page=Page::Table;}
            }
            Page::Confirm=>{
                if nav{self.menu=1-self.menu;}
                if key==Back || key==Ok && self.menu==0{self.close_confirmation();}
                else if key==Ok{let action=self.request.take().unwrap();self.act(action);}
            }
            Page::Pause=>{
                if nav{self.menu=(self.menu+if forward{1}else{3})%4;}
                if key==Back{self.page=Page::Table;}
                if key==Ok{match self.menu{
                    0=>self.page=Page::Table,1=>{self.page=Page::Notes;self.return_to=Page::Pause;self.details=false;},
                    2=>self.quick=!self.quick,_=>{self.changed=true;self.page=Page::Harbor;},
                }}
            }
            Page::Notes=>{
                if nav && self.mode!=Mode::Duel && self.return_to!=Page::Harbor{self.details=!self.details;}
                if matches!(key,Book|Ok|Back){self.page=self.return_to;}
            }
            Page::Ending=>if matches!(key,Ok|Back){
                if self.career.tournament_last_won.is_some(){self.mode=Mode::Tournament;}
                self.page=Page::Harbor;
            },
        }
    }
    fn board_step(&mut self){
        self.previous=self.visible;
        self.visible=if self.visible==0{3}else{self.visible+1};
        self.cue=Some(Cue::Flip);self.phase(Beat::Board);
    }
    pub fn advance(&mut self){
        match self.beat{
            Beat::Deal=>self.continue_play(),
            Beat::Think=>{
                let action=match self.mode{
                    Mode::Duel=>self.career.vega_action(),
                    Mode::Final=>{
                        let game=self.career.finals.as_mut().unwrap();
                        game.hand.ai(&game.chips,&mut game.dice)
                    }
                    Mode::Tournament=>{
                        let tour=self.career.tournament.as_mut().unwrap();
                        let hand=tour.hand.as_ref().unwrap();
                        hand.ai(&tour.chips,&mut tour.dice)
                    }
                };
                self.act(action);
            }
            Beat::Action=>{
                if self.game().hand.done{self.continue_play();}
                else if self.visible<self.game().hand.visible(){self.board_step();}
                else{self.continue_play();}
            }
            Beat::Board|Beat::Reveal=>{
                if self.visible<self.game().hand.visible(){self.board_step();}
                else if self.game().hand.done{self.phase(Beat::Collect);self.cue=Some(Cue::Pot);}
                else{self.continue_play();}
            }
            Beat::Collect=>self.phase(Beat::Result),
            _=>{}
        }
    }
    pub fn tick(&mut self,seconds:f32){
        self.time+=seconds;self.message=(self.message-seconds).max(0.);
        if self.page!=Page::Table{return;}
        let skip_folded=matches!(self.mode,Mode::Final|Mode::Tournament) && !self.game().hand.live[0]
            && matches!(self.beat,Beat::Think|Beat::Action|Beat::Board);
        self.age+=seconds*if self.quick{2.}else{1.}*if skip_folded{2.5}else{1.};
        let looking_down=match self.beat{
            Beat::Deal=>self.age<0.73,
            Beat::Think=>self.age>0.08 && self.age<self.wait-0.28,
            Beat::Choice=>(8.8..9.65).contains(&(self.age%13.)),
            _=>false,
        };
        self.gaze=(self.gaze+seconds*if looking_down{4.8}else{-4.1}).clamp(0.,1.);
        let duration=match self.beat{
            Beat::Deal if matches!(self.mode,Mode::Final|Mode::Tournament)=>0.62+0.096*self.game().hand.ids.len() as f32,
            Beat::Deal=>if self.game().quote(&self.career.memory).is_empty(){1.15}else{2.65},
            Beat::Think=>self.wait,
            Beat::Action=>{
                let hand=&self.game().hand;
                if hand.all_ins.last().is_some_and(|event|Some(hand.ids[event.seat])==hand.last.map(|item|item.0)){1.45}
                else if self.mode==Mode::Duel{0.76}
                else if hand.last.is_some_and(|item|item.2==0){0.31}else{0.58}
            }
            Beat::Board=>if self.visible==3{1.02}else{0.86},Beat::Reveal=>1.02,Beat::Collect=>0.94,
            _=>return,
        };
        if self.age>=duration{self.advance();}
    }
}
