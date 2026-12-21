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
