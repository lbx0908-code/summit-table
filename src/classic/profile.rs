use crate::classic::poker::Tour;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub const COOLDOWN: u64 = 600;
pub fn prize(place: usize) -> u64 {
    match place {
        1 => 1800,
        2 => 1200,
        3 => 600,
        _ => 0,
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub history: Vec<crate::classic::stats::Entry>,
    #[serde(default)]
    pub rules_version: u8,
    #[serde(default)]
    pub last_prize: u64,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub final_replay: Option<Tour>,
    pub bank: u64,
    pub until: u64,
    pub tour: Option<Tour>,
    pub last_place: Option<usize>,
    pub wins: u32,
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn location() -> PathBuf {
    std::env::var_os("GIZLET_SAVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join(".summit-table")
        })
        .join("profile.json")
}
impl Profile {
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(data) => {
                let mut profile: Self = serde_json::from_slice(&data)?;
                if profile.rules_version == 0 {
                    if profile.last_place == Some(1) {
                        profile.last_prize = 3600;
                    }
                    profile.until = profile.until.saturating_sub(1200);
                    profile.rules_version = 1;
                    profile.store(path)?;
                }
                Ok(profile)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }
    pub fn store(&self, path: &Path) -> io::Result<()> {
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(&serde_json::to_vec(self)?)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }
    pub fn start(&mut self, squid: bool, instant: u64, seed: u64) -> bool {
        if self.until > instant || self.tour.is_some() {
            return false;
        }
        self.final_replay = None;
        self.tour = Some(Tour::new(squid, seed));
        true
    }
    pub fn post(&mut self, instant: u64) {
        let Some(place) = self.tour.as_ref().and_then(|tour| tour.finish) else {
            return;
        };
        self.last_place = Some(place);
        let tour = self.tour.as_ref().unwrap();
        if tour.stats.hands > 0 {
            self.history.push(crate::classic::stats::Entry {
                totals: tour.stats.clone(),
                place,
                finished: instant,
                squid: tour.squid,
            });
        }
        self.rules_version = 1;
        let award = prize(place);
        self.last_prize = award;
        if award > 0 {
            self.bank = self.bank.saturating_add(award);
            self.until = 0;
            if place == 1 {
                self.wins += 1;
            }
        } else {
            let used = self.bank.min(COOLDOWN);
            self.bank -= used;
            self.until = instant + COOLDOWN - used;
        }
        self.final_replay = self.tour.take();
    }
}
