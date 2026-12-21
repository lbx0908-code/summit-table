use crate::duel::{Beat,Career,Input,Mode,Page,Session};
use crate::poker::STACK;
use crate::screen::Screen;
use std::{fs,io::Write,path::Path,time::Instant};

pub fn simulate()->Result<(),Box<dyn std::error::Error>>{
    for mode in [Mode::Final,Mode::Duel]{simulate_mode(mode);}
    simulate_tournament();
    Ok(())
}
fn simulate_mode(mode:Mode){
    let mut places=[0;9];let mut lengths=vec![];
    let mut heads_up=0;let mut side_pots=0;let mut hands=0;
    let total=if mode==Mode::Final{9*STACK}else{2*STACK};
    for seed in 1..=128{
        let mut session=Session::new(Career::default());session.enter(mode,seed);
        let mut reached=false;
        for _ in 0..10000{
            if session.page==Page::Ending{break;}
            let game=session.game();
            if game.hand.done {assert_eq!(game.chips.iter().sum::<i32>(),total);}
            else {assert_eq!(game.chips.iter().sum::<i32>()+game.pot(),total);}
            assert_eq!(game.hand.ids[0],0);
            assert_eq!(game.hand.ids.len(),game.before.iter().filter(|&&stack|stack>0).count());
            assert_eq!(game.hand.ids.iter().enumerate().map(|(seat,_)|game.behind(seat)).sum::<i32>()+game.pot(),total);
            reached|=game.hand.ids.len()==2;
            assert!(game.chips.iter().all(|&stack|stack>=0 && stack%100==0));
            match session.beat{
                Beat::Choice=>{
                    let game=session.career.slot(mode).as_mut().unwrap();
                    let action=game.hand.ai(&game.chips,&mut game.dice);
                    session.auto_action(action);
                }
                Beat::Result=>{
                    hands+=1;
                    if game.hand.pots.iter().filter(|pot|!pot.refund).count()>1{side_pots+=1;}
                    assert_eq!(game.hand.won.iter().sum::<i32>(),game.pot());
                    if game.over(){
                        if game.chips[0]>0{assert_eq!(game.chips[0],total);}
                        lengths.push(game.number);
                    }
                    session.key(Input::Ok);
                }
                _=>session.advance(),
            }
        }
        assert_eq!(session.page,Page::Ending);
        if reached{heads_up+=1;}
        if mode==Mode::Duel{
            assert_eq!(session.career.wins+session.career.losses,1);
            places[session.career.losses as usize]+=1;
        }else{
            assert_eq!(session.career.record.places.iter().sum::<u32>(),1);
            places[session.career.record.last_place-1]+=1;
        }
    }
    lengths.sort();
    println!("{mode:?} · {} completed · placements {places:?} · {heads_up} heads-up · {hands} hands · {side_pots} side pots · median {} hands · max {}",lengths.len(),lengths[63],lengths[127]);
}
fn simulate_tournament(){
    let mut places=[0;27];
    let mut lengths=vec![];
    let mut merges=0;
    for seed in 1..=32{
        let mut session=Session::new(Career::default());
        session.enter(Mode::Tournament,seed);
        for _ in 0..100000{
            if session.page==Page::Ending{break;}
            if session.mode==Mode::Duel && session.career.final_duel{
                match session.beat{
                    Beat::Choice=>{
                        let memory=session.career.memory.clone();
                        let action=session.career.championship.as_mut().unwrap().vega(&memory);
                        session.auto_action(action);
                    }
                    Beat::Result=>session.key(Input::Ok),
                    _=>session.advance(),
                }
            }else{
                match session.beat{
                    Beat::Choice=>{
                        let action={
                            let tour=session.career.tournament.as_mut().unwrap();
                            let hand=tour.hand.as_ref().unwrap();
                            hand.ai(&tour.chips,&mut tour.dice)
                        };
                        session.auto_action(action);
                    }
                    Beat::Result=>{
                        if session.tournament().last_merge{merges+=1;}
                        session.key(Input::Ok);
                    }
                    _=>session.advance(),
                }
            }
        }
        assert_eq!(session.page,Page::Ending);
        let place=session.career.tournament_record.last_place;
        assert!((1..=27).contains(&place));
        places[place-1]+=1;
        lengths.push(session.career.tournament_record.last_hands);
    }
    lengths.sort();
    println!("Tournament · {} completed · placements {:?} · {} first-stage merges · median {} hands · max {}",
        lengths.len(),places,merges,lengths[lengths.len()/2],lengths.last().unwrap());
}
fn save(screen:&mut Screen,state:&Session,folder:&Path,name:&str){
    screen.draw(state);screen.art.buffer.save_png(folder.join(format!("{name}.png"))).unwrap();
}

const FPS:usize=30;
const SAMPLES_PER_FRAME:usize=24000/FPS;

#[derive(Default)]
struct Replay{
    frames:usize,
    samples:Vec<i16>,
}
impl Replay{
    fn record(&mut self,screen:&mut Screen,state:&mut Session,folder:&Path)->Result<(),Box<dyn std::error::Error>>{
        let start=self.frames*SAMPLES_PER_FRAME;
        if let Some(cue)=state.cue.take(){
            let clip=cue.samples();
            self.samples.resize(self.samples.len().max(start+clip.len()),0);
            for (sample,sound) in self.samples[start..].iter_mut().zip(clip){
                *sample=sample.saturating_add(sound);
            }
        }
        screen.draw(state);
        screen.art.buffer.save_png(folder.join(format!("{:04}.png",self.frames)))?;
        self.frames+=1;
        Ok(())
    }
    fn finish(mut self,folder:&Path)->std::io::Result<()>{
        self.samples.resize(self.frames*SAMPLES_PER_FRAME,0);
        let mut audio=std::io::BufWriter::new(fs::File::create(folder.join("table.pcm"))?);
        for sample in self.samples{audio.write_all(&sample.to_le_bytes())?;}
        audio.flush()?;
        println!("Replay: {} frames at {FPS} fps, 24 kHz mono",self.frames);
        Ok(())
    }
}
fn featured()->Session{
    for seed in 1..10000{
        let mut state=Session::new(Career::default());state.enter(Mode::Duel,seed);
        if state.game().hand.button!=0{continue;}
        let own=state.game().hand.hole[0];
        if !own.iter().any(|card|card%13>=10) || own[0]%13==own[1]%13 {continue;}
        let mut check=Session::new(Career::default());check.enter(Mode::Duel,seed);
        for _ in 0..80{
            if check.beat==Beat::Result{break;}
            if check.page==Page::Confirm{check.key(Input::Right);check.key(Input::Ok);}
            else if check.beat==Beat::Choice{check.key(Input::Ok);}
            else{check.advance();}
        }
        if check.game().hand.showdown && check.game().hand.main_winners==[0] && check.game().pot()>5000 && check.game().hand.street==3{return state;}
    }
    panic!("No replay seed");
}
fn next_demo(state:&mut Session){
    match state.beat{
        Beat::Choice=>{
            let game=state.career.finals.as_mut().unwrap();
            let action=game.hand.ai(&game.chips,&mut game.dice);
            state.auto_action(action);
        }
        Beat::Result=>state.key(Input::Ok),
        _=>state.advance(),
    }
}
fn sample_round()->Session{
    for seed in 1..20000{
        let mut state=Session::new(Career::default());state.enter(Mode::Final,seed);
        let hole=state.game().hand.hole[0];
        if !hole.iter().any(|card|card%13>=10){continue;}
        while state.beat!=Beat::Result{
            if state.beat==Beat::Choice{state.auto_action(crate::poker::Move::Call);}else{state.advance();}
        }
        let hand=&state.game().hand;
        if hand.main_winners==[0] && hand.showdown && hand.street==3 && hand.live.iter().filter(|&&live|live).count()>=3{
            let mut start=Session::new(Career::default());start.enter(Mode::Final,seed);return start;
        }
    }
    panic!("No multiway replay");
}
fn milestones(screen:&mut Screen,folder:&Path){
    let mut stages=[false;10];
    let mut split=false;
    for seed in 1..=128{
        let mut state=Session::new(Career::default());state.enter(Mode::Final,seed);
        while state.page==Page::Table{
            let hand=&state.game().hand;
            let count=hand.ids.len();
            if !stages[count] && state.beat==Beat::Choice{
                save(screen,&state,folder,&format!("players-{count}"));stages[count]=true;
            }
            if !split && state.beat==Beat::Result && hand.pots.iter().filter(|pot|!pot.refund).count()>=2{
                save(screen,&state,folder,"side");
                state.key(Input::Book);state.key(Input::Right);save(screen,&state,folder,"shares");state.key(Input::Back);
                split=true;
            }
            next_demo(&mut state);
        }
        if state.career.record.last_place==1{
            save(screen,&state,folder,"champion");
            if stages[2..].iter().all(|&seen|seen) && split{return;}
        }
    }
    panic!("Not all table sizes covered");
}
pub fn capture_final(folder:&Path,film:bool)->Result<(),Box<dyn std::error::Error>>{
    fs::create_dir_all(folder)?;
    let mut screen=Screen::new();
    let mut state=sample_round();
    let mut hotel=Session::new(Career::default());
    let mut replay=Replay::default();
    let seconds=1./FPS as f32;
    save(&mut screen,&hotel,folder,"hotel");
    if film{
        for _ in 0..FPS*2{replay.record(&mut screen,&mut hotel,folder)?;hotel.tick(seconds);}
        state.time=hotel.time;
    }
    let mut seen=[false;6];let mut hold=0.;
    let mut thinking=false;
    for _ in 0..FPS*100{
        if film{replay.record(&mut screen,&mut state,folder)?;}
        if state.beat==Beat::Think && !thinking{
            save(&mut screen,&state,folder,"thinking");thinking=true;
        }
        if state.beat==Beat::Choice && !seen[state.visible]{
            seen[state.visible]=true;
            save(&mut screen,&state,folder,["preflop","","","flop","turn","river"][state.visible]);
        }
        if matches!(state.beat,Beat::Choice|Beat::Result){
            hold+=seconds;
            if state.beat==Beat::Result && hold>=2.5{break;}
            if state.beat==Beat::Choice && hold>=1.15{state.auto_action(crate::poker::Move::Call);hold=0.;}
        }else{hold=0.;}
        state.tick(seconds);
    }
    assert_eq!(state.beat,Beat::Result);
    save(&mut screen,&state,folder,"showdown");
    state.key(Input::Book);
    save(&mut screen,&state,folder,"standings");
    if film{replay.finish(folder)?;}else{milestones(&mut screen,folder);}
    Ok(())
}
pub fn capture(folder:&Path,film:bool)->Result<(),Box<dyn std::error::Error>>{
    fs::create_dir_all(folder)?;
    let mut screen=Screen::new();
    let mut state=featured();
    let mut harbor=Session::new(Career::default());
    harbor.mode=Mode::Duel;
    save(&mut screen,&harbor,folder,"harbor");
    let seconds=1./FPS as f32;
    let mut replay=Replay::default();
    if film{
        for _ in 0..FPS*3{
            replay.record(&mut screen,&mut harbor,folder)?;
            harbor.tick(seconds);
        }
        state.time=harbor.time;
    }
    let start=Instant::now();let mut captured=[false;8];let mut rendered=0;
    let mut hold=0.;
    for _ in 0..FPS*90{
        if film{replay.record(&mut screen,&mut state,folder)?;}
        if state.beat==Beat::Deal && state.age>1.5 && !captured[0]{save(&mut screen,&state,folder,"opening");captured[0]=true;}
        if state.beat==Beat::Think && state.age>0.4 && !captured[1]{save(&mut screen,&state,folder,"thinking");captured[1]=true;}
        if state.beat==Beat::Choice && state.visible==0 && !captured[2]{
            save(&mut screen,&state,folder,"preflop");
            state.key(Input::Right);state.key(Input::Ok);save(&mut screen,&state,folder,"raise");
            for _ in 0..4{state.key(Input::Boost);}
            state.key(Input::Ok);save(&mut screen,&state,folder,"confirm");state.key(Input::Back);state.key(Input::Back);state.key(Input::Left);
            state.cue=None;
            captured[2]=true;
        }
        if state.beat==Beat::Choice && state.visible==3 && !captured[3]{save(&mut screen,&state,folder,"flop");captured[3]=true;}
        if state.beat==Beat::Choice && state.visible==5 && !captured[4]{save(&mut screen,&state,folder,"river");captured[4]=true;}
        if state.beat==Beat::Action && state.age>0.3 && !captured[5]{save(&mut screen,&state,folder,"wager");captured[5]=true;}
        if state.beat==Beat::Board && state.age>0.3 && !captured[6]{save(&mut screen,&state,folder,"turning");captured[6]=true;}
        if state.beat==Beat::Result && !captured[7]{save(&mut screen,&state,folder,"showdown");captured[7]=true;}
        if state.beat==Beat::Result && hold>2.6{break;}
        if matches!(state.beat,Beat::Choice|Beat::Result){
            hold+=seconds;
            if state.beat==Beat::Choice && hold>=0.8{
                if state.page==Page::Confirm{state.key(Input::Right);}
                state.key(Input::Ok);hold=0.;
            }
        }else{hold=0.;}
        state.tick(seconds);rendered+=1;
    }
    if film{replay.finish(folder)?;}
    state.key(Input::Book);save(&mut screen,&state,folder,"notes");
    state.key(Input::Back);state.key(Input::Back);save(&mut screen,&state,folder,"pause");
    state.key(Input::Up);state.key(Input::Ok);save(&mut screen,&state,folder,"resume");
    assert!(captured.iter().all(|item|*item));
    println!("Duel timeline, {rendered} frames in {:.2}s",start.elapsed().as_secs_f32());
    Ok(())
}

pub fn capture_tournament(folder:&Path,film:bool)->Result<(),Box<dyn std::error::Error>>{
    fs::create_dir_all(folder)?;
    let mut screen=Screen::new();
    let mut harbor=Session::new(Career::default());
    harbor.mode=Mode::Tournament;
    save(&mut screen,&harbor,folder,"harbor");
    let mut state=Session::new(Career::default());
    state.enter(Mode::Tournament,77);
    let seconds=1./FPS as f32;
    let mut replay=Replay::default();
    if film{
        for _ in 0..FPS*3{
            replay.record(&mut screen,&mut harbor,folder)?;
            harbor.tick(seconds);
        }
        state.time=harbor.time;
    }
    let mut captured=[false;6];
    let mut hold=0.;
    for _ in 0..FPS*90{
        if film{replay.record(&mut screen,&mut state,folder)?;}
        if state.beat==Beat::Deal && state.age>0.1 && !captured[0]{
            save(&mut screen,&state,folder,"opening");captured[0]=true;
        }
        if state.beat==Beat::Choice && state.visible==0 && !captured[1]{
            save(&mut screen,&state,folder,"preflop");captured[1]=true;
        }
        if state.beat==Beat::Choice && state.visible==3 && !captured[2]{
            save(&mut screen,&state,folder,"flop");captured[2]=true;
        }
        if state.beat==Beat::Result && !captured[3]{
            save(&mut screen,&state,folder,"result");
            state.key(Input::Book);save(&mut screen,&state,folder,"rankings");state.key(Input::Back);
            captured[3]=true;
        }
        if matches!(state.beat,Beat::Choice|Beat::Result){
            hold+=seconds;
            if state.beat==Beat::Choice && hold>=0.8{
                state.auto_action(crate::poker::Move::Call);
                hold=0.;
            }
            if state.beat==Beat::Result && hold>=2.5{break;}
        }else{hold=0.;}
        state.tick(seconds);
    }
    let mut merged=Session::new(Career::default());
    merged.enter(Mode::Tournament,113);
    {
        let tour=merged.career.tournament.as_mut().unwrap();
        tour.chips[18..].fill(0);
        tour.hand.as_mut().unwrap().done=true;
        tour.next();
        tour.last_eliminated=(18..27).collect();
    }
    merged.enter(Mode::Tournament,113);
    merged.key(Input::Book);merged.key(Input::Right);
    save(&mut screen,&merged,folder,"first-merge");
    let mut championship_tour=crate::poker::Tour::new(false,307);
    championship_tour.chips.fill(0);
    championship_tour.chips[0]=42000;
    championship_tour.chips[1]=58000;
    championship_tour.hand.as_mut().unwrap().done=true;
    let mut championship=Session::new(Career{tournament:Some(championship_tour),..Default::default()});
    championship.enter(Mode::Tournament,307);
    championship.key(Input::Ok);
    save(&mut screen,&championship,folder,"championship");
    if film{replay.finish(folder)?;}
    assert!(captured[0]&&captured[1]&&captured[3]);
    Ok(())
}
