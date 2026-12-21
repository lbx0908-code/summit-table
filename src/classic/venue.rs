use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Venue {
    Opening,
    Sapphire,
    Ruby,
    Crown,
}

impl Venue {
    pub(crate) fn field(remaining: usize) -> Self {
        match remaining {
            0..=2 => Self::Crown,
            3..=9 => Self::Ruby,
            10..=18 => Self::Sapphire,
            _ => Self::Opening,
        }
    }
    pub(crate) fn at_deal(tour: &Tour) -> Self {
        Self::field(tour.before.iter().filter(|&&stack| stack > 0).count())
    }
    fn palette(self) -> (u32, u32, u32) {
        match self {
            Self::Opening => (NIGHT, DEEP, GOLD),
            Self::Sapphire => (0x0a1429, 0x122a49, 0xb5dbff),
            Self::Ruby => (0x240d18, 0x481a29, 0xf5c286),
            Self::Crown => (0x20170d, 0x3e2b15, 0xffdf87),
        }
    }
    pub(super) fn seat_fill(self) -> u32 {
        match self {
            Self::Opening => 0x98d5bf,
            Self::Sapphire => 0xa8d9ed,
            Self::Ruby => 0xf1c4bb,
            Self::Crown => 0xe3d4a9,
        }
    }
}

pub(crate) fn depth(stack: i32, blind: i32) -> String {
    if stack <= 0 {
        return "0 BB".into();
    }
    let tenths = (i64::from(stack) * 10 + i64::from(blind) / 2) / i64::from(blind);
    if tenths == 0 {
        return "<0.1 BB".into();
    }
    if tenths % 10 == 0 {
        format!("{} BB", tenths / 10)
    } else {
        format!("{}.{} BB", tenths / 10, tenths % 10)
    }
}
impl Canvas {
    pub(super) fn venue_header(&mut self, venue: Venue, view: &View, right: &str) {
        if venue == Venue::Opening {
            self.header(view, right);
            return;
        }
        let (room, band, accent) = venue.palette();
        self.rect(0., 0., 640., 480., room);
        self.rect(0., 0., 640., 42., band);
        self.rect(0., 39., 640., 2., accent);
        self.chip(23., 20., 12.);
        self.label(44, 8, view.text("SUMMIT TABLE", "巅峰牌桌"), 18, IVORY);
        self.right(623, 11, right, 14, accent);
        self.rect(0., 445., 640., 1., accent);
    }
    pub(super) fn venue_table(&mut self, venue: Venue, top: i32) {
        self.pixels.draw_pixmap(
            6,
            top,
            self.rails[venue as usize].as_ref(),
            &Default::default(),
            Transform::identity(),
            None,
        );
    }
}
