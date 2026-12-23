//! The hotel, solo championship and network room share a window, painter and input router.
use crate::duel::{Career, Input, Page, Session};
use crate::{
    lan,
    screen::{self, Screen, Target},
};

pub struct Harbor {
    pub lobby: lan::App,
    pub solo: Session,
    can_save: bool,
}

impl Harbor {
    pub fn new(profile: Option<Career>) -> Self {
        let can_save = profile.is_some();
        Self {
            lobby: lan::App::new(can_save),
            solo: Session::new(profile.unwrap_or_default()),
            can_save,
        }
    }
    pub fn tick(&mut self, seconds: f32, focused: bool) {
        // A background room must continue receiving moves and heartbeats.
        if self.lobby.active {
            self.lobby.tick(seconds);
        } else if focused {
            self.solo.tick(seconds);
        }
    }
    fn change_page(&mut self, was_lobby: bool) {
        if self.solo.leave {
            self.solo.leave = false;
            self.lobby.return_home();
        } else if was_lobby && !self.lobby.active {
            self.solo.time = self.lobby.clock();
        }
    }
    pub fn key(&mut self, key: Input) {
        let was_lobby = self.lobby.active;
        if key == Input::Sound && !self.can_save {
            self.solo.career.muted = !self.solo.career.muted;
        } else if was_lobby && key != Input::Sound {
            self.lobby.key(key);
        } else {
            self.solo.key(key);
        }
        self.change_page(was_lobby);
    }
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if self.lobby.active {
            self.lobby.hit(x, y)
        } else {
            screen::hit(&self.solo, x, y).is_some()
        }
    }
    pub fn click(&mut self, x: i32, y: i32) -> bool {
        let was_lobby = self.lobby.active;
        let mut drag = false;
        if was_lobby {
            self.lobby.click(x, y);
        } else if let Some(target) = screen::hit(&self.solo, x, y) {
            drag = matches!(target, Target::Slider(_));
            target.select(&mut self.solo);
        }
        self.change_page(was_lobby);
        drag
    }
    pub fn slide(&mut self, x: i32) {
        if !self.lobby.active && self.solo.page == Page::Amount {
            screen::slider(x).select(&mut self.solo);
        }
    }
    pub fn draw(&self, screen: &mut Screen) {
        if self.lobby.active {
            screen.multiplayer(&self.lobby);
        } else {
            screen.draw(&self.solo);
        }
    }
    pub fn render_key(&self) -> u64 {
        use crate::duel::{Beat, Page};
        use std::hash::{Hash, Hasher};
        if self.lobby.active {
            return self.lobby.render_key() ^ 0x9e37_79b9_7f4a_7c15;
        }
        let s = &self.solo;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (s.mode as u8).hash(&mut h);
        (s.page as u8).hash(&mut h);
        (s.beat as u8).hash(&mut h);
        (s.return_to as u8).hash(&mut h);
        s.details.hash(&mut h);
        s.choice.hash(&mut h);
        s.amount.hash(&mut h);
        s.menu.hash(&mut h);
        s.visible.hash(&mut h);
        s.previous.hash(&mut h);
        s.quick.hash(&mut h);
        s.save_error.hash(&mut h);
        (s.message > 0.0).hash(&mut h);
        s.career.muted.hash(&mut h);
        s.career.wins.hash(&mut h);
        s.career.losses.hash(&mut h);
        s.career.final_duel.hash(&mut h);
        s.career.hero_last_won.hash(&mut h);
        s.career.tournament_last_won.hash(&mut h);
        s.career.record.last_place.hash(&mut h);
        s.career.tournament_record.last_place.hash(&mut h);
        let in_hotel = matches!(s.page, Page::Harbor | Page::Ending)
            || (s.page == Page::Notes && s.return_to == Page::Harbor);
        if in_hotel {
            s.career.has_active(s.mode).hash(&mut h);
            if let Some(g) = s.career.active(s.mode) {
                g.number.hash(&mut h);
                g.chips.hash(&mut h);
            }
            if let Some(t) = s.career.tournament.as_ref() {
                t.number.hash(&mut h);
                t.alive().hash(&mut h);
                t.tables.len().hash(&mut h);
            }
            ((s.time * 30.0) as u32).hash(&mut h);
        } else {
            let g = s.game();
            g.number.hash(&mut h);
            g.chips.hash(&mut h);
            g.hand.actor.hash(&mut h);
            g.hand.button.hash(&mut h);
            g.hand.done.hash(&mut h);
            g.hand.showdown.hash(&mut h);
            g.hand.announcements.len().hash(&mut h);
            g.hand.paid.hash(&mut h);
            g.hand.live.hash(&mut h);
            if s.page == Page::Table {
                match s.beat {
                    Beat::Choice | Beat::Result => {}
                    Beat::Think => {
                        let bar = ((1. - s.age / s.wait.max(0.01)).clamp(0., 1.) * 162.0) as u16;
                        bar.hash(&mut h);
                    }
                    Beat::Deal | Beat::Action | Beat::Board | Beat::Reveal | Beat::Collect => {
                        ((s.age * 60.0) as u32).hash(&mut h);
                    }
                }
            }
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::Mode;
    #[test]
    fn head_home_and_switch_modes_without_losing_a_solo_hand() {
        let mut app = Harbor::new(Some(Career::default()));
        assert!(app.lobby.at_home());
        app.key(Input::Ok);
        assert!(!app.lobby.active);
        app.click(771, 780);
        assert_eq!(app.solo.mode, Mode::Tournament);
        let before = serde_json::to_vec(&app.solo.career).unwrap();
        app.key(Input::Back);
        app.key(Input::Up);
        app.key(Input::Ok);
        assert_eq!(app.solo.page, Page::Harbor);
        app.key(Input::Back);
        assert!(app.lobby.at_home());
        app.key(Input::Down);
        app.key(Input::Ok);
        assert!(app.lobby.at_network_menu());
        app.key(Input::Back);
        app.click(234, 522);
        assert!(!app.lobby.active);
        app.click(771, 780);
        assert_eq!(app.solo.mode, Mode::Tournament);
        assert_eq!(before, serde_json::to_vec(&app.solo.career).unwrap());
    }
}
