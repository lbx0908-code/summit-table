use crate::duel::{Beat,Career,Game,Input,Mode,Page,Session};
use crate::poker::{Move,STACK};

fn opening()->Session{
    (1..32).find_map(|seed|{
        let mut state=Session::new(Career::default());state.enter(Mode::Duel,seed);state.advance();
        state.game().hero_acts().then_some(state)
    }).unwrap()
}
#[test]
fn all_in_requires_deliberate_confirmation(){
    let mut state=opening();
    let old=state.game().chips.clone();
    state.key(Input::Right);state.key(Input::Ok);
    for _ in 0..5{state.key(Input::Boost);}
    state.key(Input::Ok);assert!(state.page==Page::Confirm);
    assert_eq!(state.game().chips,old);state.key(Input::Ok);
    assert!(state.page==Page::Amount);assert_eq!(state.game().chips,old);
    state.key(Input::Ok);state.key(Input::Right);state.key(Input::Ok);
    assert_eq!(state.game().behind(0),0);
}
#[test]
fn match_can_finish_and_only_pay_once(){
    let mut state=Session::new(Career::default());state.enter(Mode::Duel,1);
    for _ in 0..2000{
        if state.page==Page::Ending{break;}
        match state.beat{
            Beat::Choice=>state.auto_action(Move::Call),
            Beat::Result=>state.key(Input::Ok),
            _=>state.advance(),
        }
    }
    assert!(state.page==Page::Ending);state.career.finish(Mode::Duel);
    assert_eq!(state.career.wins+state.career.losses,1);
}
#[test]
fn folded_cards_never_reveal(){
    let mut state=opening();state.auto_action(Move::Fold);
    while state.beat!=Beat::Result{assert!(!state.face_up());state.advance();}
    assert!(!state.face_up());assert_eq!(state.game().chips.iter().sum::<i32>(),STACK*2);
}
#[test]
fn result_book_opens_final_hand_review(){
    let mut state=Session::new(Career::default());
    state.enter(Mode::Final,18);
    let game=state.career.finals.as_mut().unwrap();
    while !game.hand.done{
        let fold=game.hand.actor!=0 && game.hand.actor%2==1 && game.hand.due()>0;
        assert!(game.hand.play(if fold{Move::Fold}else{Move::Call},&mut game.chips));
    }
    state.enter(Mode::Final,22);
    assert_eq!(state.beat,Beat::Result);
    state.key(Input::Book);
    assert_eq!(state.page,Page::Notes);
    assert!(state.details);
}

#[test]
fn opponent_styles_are_stable(){
    assert_eq!(crate::strategy::style(0),"稳健");
    assert_eq!(crate::strategy::style(1),"均衡");
    assert_eq!(crate::strategy::style(2),"激进");
    assert_eq!(crate::strategy::style(3),"稳健");
}

#[test]
fn tournament_opponent_style_follows_global_identity(){
    let mut state=Session::new(Career::default());
    state.enter(Mode::Tournament,77);
    state.table_players=(9..18).collect();
    assert_eq!(crate::screen::opponent_style(&state,0),crate::strategy::style(9));
    assert_eq!(crate::screen::opponent_style(&state,1),crate::strategy::style(10));
    assert_eq!(crate::screen::opponent_style(&state,8),crate::strategy::style(17));
}

#[test]
fn saves_are_independent_and_round_trip(){
    let folder=tempfile::tempdir().unwrap();let path=folder.path().join("alpha/profile.json");
    let mut state=Session::new(Career::default());state.enter(Mode::Duel,123);
    state.career.save(&path).unwrap();
    let resumed=Career::load(&path).unwrap();
    assert_eq!(serde_json::to_vec(&state.career).unwrap(),serde_json::to_vec(&resumed).unwrap());
    assert!(crate::duel::location("SummitTable-Alpha2").ends_with("SummitTable-Alpha2/career.json"));
}

fn click(state:&mut Session,across:i32,down:i32){
    crate::screen::hit(state,across,down).expect("expected an active control").select(state);
}

#[test]
fn mouse_slider_presets_and_double_click_cannot_auto_confirm(){
    let mut state=opening();
    let chips=state.game().chips.clone();
    click(&mut state,1065,900);
    assert_eq!(state.page,Page::Amount);
    click(&mut state,287,489);
    assert_eq!(state.amount,state.preset(0));
    click(&mut state,542,568);
    assert_eq!(state.amount,state.preset(1));
    click(&mut state,743,568);
    assert_eq!(state.amount,state.preset(2));
    click(&mut state,993,490);
    assert_eq!(state.amount,state.preset(3));
    click(&mut state,812,691);
    assert_eq!(state.page,Page::Confirm);
    assert!(crate::screen::hit(&state,812,691).is_none());
    assert_eq!(state.game().chips,chips);
    click(&mut state,453,605);
    assert_eq!(state.page,Page::Amount);
    click(&mut state,812,691);
    click(&mut state,812,605);
    assert_eq!(state.beat,Beat::Action);
    assert_eq!(state.game().behind(0),0);
}

#[test]
fn short_all_in_call_returns_excess_and_reveals_in_order(){
    let mut state=(1..32).find_map(|seed|{
        let mut state=Session::new(Career::default());state.enter(Mode::Duel,seed);state.advance();
        (state.beat==Beat::Think).then_some(state)
    }).unwrap();
    let game=state.career.duel.as_mut().unwrap();
    assert_eq!(game.hand.actor,1);
    let amount=game.hand.max_bet(&game.chips);
    assert!(game.hand.play(Move::Raise(amount),&mut game.chips));
    state.enter(Mode::Duel,9999);
    assert_eq!(state.beat,Beat::Choice);
    assert_eq!(state.action_slots(),[0,1]);
    assert!(state.game().hand.due()>state.game().chips[0]);
    state.key(Input::Ok);assert_eq!(state.page,Page::Confirm);
    state.key(Input::Back);assert_eq!(state.page,Page::Table);
    assert!(!state.game().hand.done);
    state.key(Input::Ok);state.key(Input::Right);state.key(Input::Ok);
    assert!(!state.face_up());
    state.advance();
    assert_eq!(state.beat,Beat::Reveal);assert!(state.face_up());
    for (before,after) in [(0,3),(3,4),(4,5)]{
        state.advance();
        assert_eq!(state.beat,Beat::Board);
        assert_eq!(state.face_up_board(),before);
        assert_eq!(state.visible,after);
        state.tick(0.79);
        assert_eq!(state.face_up_board(),after);
    }
    state.advance();state.advance();
    assert_eq!(state.beat,Beat::Result);
    let game=state.game();
    assert_eq!(game.pot()-game.settled_pot(),game.hand.ante);
    assert_eq!(game.award(0)+game.award(1),game.settled_pot());
    assert_eq!(game.chips[1],game.award(1)+game.hand.ante);
    assert_eq!(game.chips.iter().sum::<i32>(),2*STACK);
    assert_eq!(state.career.memory.total.hands,1);
    assert_eq!(state.career.memory.best_pot,game.settled_pot());
}

#[test]
fn short_big_blind_only_requires_matching_live_chips(){
    use crate::poker::{Dice,Hand};
    for big_stack in [100,600,800]{
        let mut chips=[STACK*2-big_stack,big_stack];
        let mut hand=Hand::start(vec![0,1],0,1200,&mut chips,&mut Dice(111));
        if big_stack>600{
            assert_eq!(hand.due(),big_stack-600);
            assert!(!hand.may_raise(&chips));
            assert!(hand.play(Move::Call,&mut chips));
        }
        assert!(hand.done && hand.showdown);
        assert_eq!(chips.iter().sum::<i32>(),2*STACK);
    }
}

#[test]
fn resuming_does_not_redeal_or_repeat_a_payout(){
    let mut state=opening();
    let hand=state.game().hand.clone();
    state.key(Input::Back);state.key(Input::Up);state.key(Input::Ok);
    assert_eq!(state.page,Page::Harbor);
    state.key(Input::Ok);
    assert_eq!(state.beat,Beat::Choice);
    assert_eq!(state.game().hand.hole,hand.hole);
    assert_eq!(state.game().hand.board,hand.board);
    state.auto_action(Move::Fold);
    let chips=state.game().chips.clone();
    let folder=tempfile::tempdir().unwrap();
    let path=folder.path().join("resume.json");
    state.career.save(&path).unwrap();
    let mut resumed=Session::new(Career::load(&path).unwrap());
    resumed.key(Input::Ok);
    assert_eq!(resumed.beat,Beat::Result);
    assert!(!resumed.face_up());
    assert_eq!(resumed.game().chips,chips);
    resumed.key(Input::Ok);
    assert_eq!(resumed.game().before,chips);
    assert_eq!(resumed.career.memory.total.hands,1);
    assert_eq!(resumed.game().number,2);
    assert_ne!(resumed.game().hand.button,hand.button);
}

#[test]
fn vega_cannot_use_hidden_cards(){
    for seed in 1..40{
        let mut game=Game::new(Mode::Duel,seed);
        if game.hand.actor==0{game.hand.play(Move::Call,&mut game.chips);}
        assert_eq!(game.hand.actor,1);
        let dice=game.dice.clone();
        let memory=crate::duel::Memory::default();
        let initial=game.vega(&memory);
        game.dice=dice;
        std::mem::swap(&mut game.hand.hole[0][0],&mut game.hand.board[4]);
        std::mem::swap(&mut game.hand.hole[0][1],&mut game.hand.board[1]);
        assert_eq!(serde_json::to_vec(&initial).unwrap(),serde_json::to_vec(&game.vega(&memory)).unwrap());
    }
}

#[test]
fn gaze_eases_and_pauses_with_the_table(){
    let mut state=Session::new(Career::default());state.enter(Mode::Duel,4);
    state.tick(0.10);
    assert!(state.gaze>0. && state.gaze<1.);
    let gaze=state.gaze;
    state.key(Input::Back);state.tick(0.50);
    assert_eq!(state.gaze,gaze);
    state.key(Input::Back);state.tick(0.40);
    assert_eq!(state.gaze,1.);
    state.tick(0.30);assert!(state.gaze<1.);
}

#[test]
fn short_big_blind_after_other_players_fold(){
    use crate::poker::{Dice,Hand};
    for blind in [400,900]{
        let mut stacks=[STACK,STACK,blind];
        let mut hand=Hand::start(vec![0,1,2],0,1200,&mut stacks,&mut Dice(124));
        assert_eq!(hand.due(),1200);
        assert!(hand.play(Move::Fold,&mut stacks));
        if blind>600{
            assert_eq!(hand.due(),blind-600);
            assert!(!hand.may_raise(&stacks));
            assert!(hand.play(Move::Call,&mut stacks));
        }
        assert!(hand.done && hand.showdown);
        assert_eq!(stacks.iter().sum::<i32>(),2*STACK+blind);
    }
}

#[test]
fn both_games_survive_pause_switch_and_reload(){
    let mut state=Session::new(Career::default());
    assert_eq!(state.mode,Mode::Final);
    click(&mut state,190,768);
    assert_eq!(state.game().hand.ids,(0..9).collect::<Vec<_>>());
    click(&mut state,1040,900);
    assert_eq!(state.beat,Beat::Choice);
    assert!(!state.game().hand.decisions.as_ref().unwrap().iter().any(|step|step.id==0));
    let hand=state.game().hand.clone();
    click(&mut state,1146,28);assert_eq!(state.page,Page::Notes);
    click(&mut state,400,783);assert!(state.details);
    click(&mut state,840,783);assert_eq!(state.page,Page::Table);
    click(&mut state,1210,830);click(&mut state,629,657);
    assert_eq!(state.page,Page::Harbor);
    click(&mut state,512,771);assert_eq!(state.mode,Mode::Duel);
    assert_eq!(state.game().hand.ids,[0,1]);
    let duel=state.game().hand.hole.clone();
    let folder=tempfile::tempdir().unwrap();let path=folder.path().join("save.json");
    state.career.save(&path).unwrap();
    let mut resumed=Session::new(Career::load(&path).unwrap());
    resumed.enter(Mode::Final,144);assert_eq!(resumed.beat,Beat::Choice);
    assert_eq!(resumed.game().hand.hole,hand.hole);
    assert_eq!(resumed.game().hand.bets,hand.bets);
    assert_eq!(resumed.career.duel.as_ref().unwrap().hand.hole,duel);
}

#[test]
fn imports_legacy_duel_once_without_rewriting_it(){
    let folder=tempfile::tempdir().unwrap();
    let path=folder.path().join("new/career.json");let old=folder.path().join("original.json");
    let state=opening();
    let mut legacy=serde_json::to_value(&state.career).unwrap();
    let object=legacy.as_object_mut().unwrap();
    object.remove("finals");object.remove("record");
    object["game"].as_object_mut().unwrap().remove("places");
    object["game"]["start_button"]=serde_json::json!(0);
    let bytes=serde_json::to_vec(&legacy).unwrap();
    std::fs::write(&old,&bytes).unwrap();
    let mut resumed=Session::new(Career::load_profile(&path,&old).unwrap());
    assert_eq!(resumed.mode,Mode::Duel);
    resumed.key(Input::Ok);assert_eq!(resumed.beat,Beat::Choice);
    assert_eq!(resumed.game().hand.hole,state.game().hand.hole);
    resumed.enter(Mode::Final,41);resumed.career.save(&path).unwrap();
    assert!(Career::load_profile(&path,&old).unwrap().finals.is_some());
    assert_eq!(std::fs::read(old).unwrap(),bytes);
}

#[test]
fn multiway_side_pots_and_unmatched_chips_follow_the_seat_ids(){
    use crate::poker::{Dice,Hand};
    let mut chips=[9000,0,20000,0,0,17200,0,4000,0];
    let mut hand=Hand::start(vec![0,2,5,7],0,1200,&mut chips,&mut Dice(18));
    hand.board=[0,14,29,46,9];
    hand.hole=vec![[11,24],[10,23],[8,21],[12,25]];
    for bet in [4000,9000,20000]{
        assert!(hand.play(Move::Raise(bet),&mut chips));
    }
    assert!(hand.play(Move::Call,&mut chips));
    assert!(hand.done && hand.showdown);
    assert_eq!(hand.pots.len(),4);
    assert_eq!(hand.pots[0].shares,[(3,17200)]);
    assert_eq!(hand.pots[1].shares,[(0,15000)]);
    assert_eq!(hand.pots[2].shares,[(1,14000)]);
    assert_eq!(hand.pots[3].shares,[(1,4000)]);
    assert!(hand.pots[3].refund);
    assert_eq!(chips,[15000,0,18000,0,0,0,0,17200,0]);
}

#[test]
fn simultaneous_knockouts_use_starting_stacks_and_record_only_once(){
    use crate::poker::Hand;
    for other in [4000,6000]{
        let mut game=Game::new(Mode::Final,19);
        game.chips=vec![4000,0,other,0,0,534000-other,0,2000,0];game.before.clone_from(&game.chips);
        game.hand=Hand::start(vec![0,2,5,7],0,1200,&mut game.chips,&mut game.dice);
        game.hand.board=[0,14,29,46,9];game.hand.hole=vec![[11,24],[10,23],[12,25],[8,21]];
        for action in [Move::Raise(2000),Move::Raise(4000),if other==4000{Move::Call}else{Move::Raise(other)}]{
            assert!(game.hand.play(action,&mut game.chips));
        }
        assert_eq!(game.hand.ids[game.hand.actor],5);
        let mut state=Session::new(Career{finals:Some(game),..Default::default()});
        state.key(Input::Ok);
        assert_eq!(state.beat,Beat::Think);
        state.key(Input::Ok);
        assert_eq!(state.beat,Beat::Result);
        let rank=if other==4000{2}else{3};
        assert_eq!(state.game().chips[5],540000);
        assert_eq!(state.game().places[0],rank);
        assert_eq!(state.game().places[7],4);
        assert_eq!(state.game().places[2],2);
        let saved=serde_json::to_vec(&state.career).unwrap();
        let mut resumed=Session::new(serde_json::from_slice(&saved).unwrap());
        resumed.key(Input::Ok);assert_eq!(resumed.beat,Beat::Result);
        resumed.key(Input::Ok);assert_eq!(resumed.page,Page::Ending);
        resumed.career.finish(Mode::Final);
        assert_eq!(resumed.career.record.places[rank-1],1);
        assert_eq!(resumed.career.record.places.iter().sum::<u32>(),1);
        assert_eq!(resumed.career.memory.total.hands,0);
    }
}

#[test]
fn heads_up_skips_eliminated_seats_and_alternates_big_blind(){
    use crate::poker::Hand;
    let mut game=Game::new(Mode::Final,67);
    game.chips=vec![270000,0,4000,0,0,0,0,266000,0];
    game.hand=Hand::start(vec![0,2,7],0,1200,&mut game.chips,&mut game.dice);
    game.hand.board=[0,14,29,46,9];
    game.hand.hole=vec![[8,21],[10,23],[12,25]];
    for action in [Move::Fold,Move::Raise(4000),Move::Call]{assert!(game.hand.play(action,&mut game.chips));}
    assert!(game.hand.done);assert_eq!(game.chips[2],0);
    game.next();
    assert_eq!(game.hand.ids,[0,7]);assert_eq!(game.hand.button,1);
    assert_eq!(game.hand.actor,1);
    assert_eq!(game.hand.bets,[1200,600]);
    assert_eq!(game.behind(1),game.chips[7]);
    assert!(game.hand.play(Move::Call,&mut game.chips));
    assert!(game.hand.play(Move::Call,&mut game.chips));
    assert_eq!(game.hand.street,1);assert_eq!(game.hand.actor,0);
    while !game.hand.done{assert!(game.hand.play(Move::Call,&mut game.chips));}
    game.next();assert_eq!(game.hand.button,0);
}

#[test]
fn folded_opponents_stay_hidden_at_multiway_showdown(){
    let mut state=Session::new(Career::default());state.enter(Mode::Final,18);
    let game=state.career.finals.as_mut().unwrap();
    while !game.hand.done{
        let fold=game.hand.actor!=0 && game.hand.actor%2==1 && game.hand.due()>0;
        assert!(game.hand.play(if fold{Move::Fold}else{Move::Call},&mut game.chips));
    }
    state.enter(Mode::Final,22);
    assert_eq!(state.beat,Beat::Result);assert!(state.game().hand.showdown);
    assert!(state.game().hand.live.contains(&false));
    for seat in 0..9{assert_eq!(state.revealed(seat),state.game().hand.live[seat]);}
}

#[test]
fn tournament_starts_with_three_tables_and_a_local_hero_view(){
    let mut state=Session::new(Career::default());
    state.enter(Mode::Tournament,77);
    for _ in 0..100{
        if state.beat==Beat::Choice{break;}
        state.advance();
    }
    let tour=state.tournament();
    assert_eq!(tour.alive(),27);
    assert_eq!(tour.tables.len(),3);
    assert_eq!(state.game().hand.ids[0],0);
    assert_eq!(state.table_players[0],0);
    assert_eq!(state.game().hand.ids.len(),9);
    assert!(tour.chips.iter().sum::<i32>()<27*STACK);
    assert_eq!(state.match_survivors(),27);
}

#[test]
fn tournament_round_resumes_without_redealing_and_simulates_other_tables(){
    let mut state=Session::new(Career::default());
    state.enter(Mode::Tournament,91);
    for _ in 0..100{
        if state.beat==Beat::Choice{break;}
        state.advance();
    }
    assert_eq!(state.beat,Beat::Choice);
    state.auto_action(Move::Fold);
    for _ in 0..20{
        if state.beat==Beat::Result{break;}
        state.advance();
    }
    assert_eq!(state.beat,Beat::Result);
    let number=state.tournament().number;
    state.key(Input::Ok);
    assert_eq!(state.tournament().number,number+1);
    let next_hole=state.game().hand.hole.clone();
    let saved=serde_json::to_vec(&state.career).unwrap();
    let mut resumed=Session::new(serde_json::from_slice(&saved).unwrap());
    resumed.key(Input::Ok);
    assert_eq!(resumed.mode,Mode::Tournament);
    assert_eq!(resumed.game().hand.hole,next_hole);
    assert_eq!(resumed.table_players,state.table_players);
}

#[test]
fn tournament_balances_from_three_tables_to_two_at_eighteen_players(){
    use crate::poker::Tour;
    let mut tour=Tour::new(false,113);
    tour.chips[18..].fill(0);
    tour.hand.as_mut().unwrap().done=true;
    tour.next();
    assert_eq!(tour.alive(),18);
    assert_eq!(tour.tables.len(),2);
    assert!(tour.last_merge);
    assert!(tour.tables.iter().all(|table|table.ids.len()<=9));
}

#[test]
fn tournament_transfers_heads_up_stacks_into_championship_duel(){
    let mut tour=crate::poker::Tour::new(false,211);
    tour.chips.fill(0);
    tour.chips[0]=42000;
    tour.chips[1]=58000;
    tour.hand.as_mut().unwrap().done=true;
    let mut state=Session::new(Career{tournament:Some(tour),..Default::default()});
    state.enter(Mode::Tournament,211);
    assert_eq!(state.beat,Beat::Result);
    state.key(Input::Ok);
    assert_eq!(state.mode,Mode::Duel);
    assert!(state.career.final_duel);
    assert!(state.career.tournament.is_some());
    assert!(state.career.championship.is_some());
    let chips=state.game().chips.clone();
    let saved=serde_json::to_vec(&state.career).unwrap();
    let mut resumed=Session::new(serde_json::from_slice(&saved).unwrap());
    assert_eq!(resumed.mode,Mode::Duel);
    resumed.key(Input::Ok);
    assert_eq!(resumed.game().chips,chips);
}

#[test]
fn championship_duel_records_the_tournament_finish(){
    let mut tour=crate::poker::Tour::new(false,307);
    tour.chips.fill(0);
    tour.chips[0]=42000;
    tour.chips[1]=58000;
    tour.hand.as_mut().unwrap().done=true;
    let mut state=Session::new(Career{tournament:Some(tour),..Default::default()});
    state.enter(Mode::Tournament,307);
    state.key(Input::Ok);
    for _ in 0..10000{
        if state.page==Page::Ending{break;}
        match state.beat{
            Beat::Choice=>state.auto_action(Move::Call),
            Beat::Result=>state.key(Input::Ok),
            _=>state.advance(),
        }
    }
    assert_eq!(state.page,Page::Ending);
    assert!(!state.career.final_duel);
    assert!(state.career.championship.is_none());
    assert!(state.career.tournament.is_none());
    assert!((1..=2).contains(&state.career.tournament_record.last_place));
    assert_eq!(state.career.tournament_record.places.iter().sum::<u32>(),1);
}

#[test]
fn championship_opponent_is_recorded_separately_from_regular_vega_duels(){
    let mut tour=crate::poker::Tour::new(false,401);
    tour.chips.fill(0);
    tour.chips[0]=42000;
    tour.chips[7]=58000;
    tour.hand.as_mut().unwrap().done=true;
    let mut state=Session::new(Career{tournament:Some(tour),..Default::default()});
    state.enter(Mode::Tournament,401);
    state.key(Input::Ok);
    assert_eq!(state.career.championship_opponent,7);
    for _ in 0..10000{
        if state.page==Page::Ending{break;}
        match state.beat{
            Beat::Choice=>state.auto_action(Move::Call),
            Beat::Result=>state.key(Input::Ok),
            _=>state.advance(),
        }
    }
    assert_eq!(state.career.wins+state.career.losses,0);
    assert_eq!(state.career.tournament_record.championship_wins+
        state.career.tournament_record.championship_losses,1);
    assert_eq!(state.career.tournament_record.last_opponent,7);
    assert!(!state.career.tournament_record.last_events.is_empty());
}
