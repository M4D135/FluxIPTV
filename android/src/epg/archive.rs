//! Live playback owns the catalogue cursor. A guide opened over it keeps a
//! separate programme cursor until the viewer confirms a playable choice.
use super::{Cache, Item, Kind, Source};
use crate::{
    browse::{programmes, Browser},
    house::Member,
};

pub struct Archive {
    pub channel: Item,
    pub list: Option<Browser>,
    pub from_player: bool,
    playing: String,
    initial: Option<i64>,
    last: i64,
}

impl Archive {
    pub fn new(channel: Item, playing: &Item, from_player: bool, initial: Option<i64>) -> Self {
        Self {
            channel,
            list: None,
            from_player,
            playing: playing.id.clone(),
            initial,
            last: 0,
        }
    }

    /// The grid worker continues its existing request. Never start a second
    /// download or switch the app to its blocking catalogue-loading state.
    pub fn refresh(
        &mut self,
        source: &Source,
        cache: &Cache,
        now: i64,
        failed: bool,
    ) -> Result<bool, &'static str> {
        if let Some(list) = &mut self.list {
            if self.last == now {
                return Ok(false);
            }
            self.last = now;
            return Ok(list.update_guide(source, &self.channel, now));
        }
        let Some(rows) = cache.rows(&self.channel, now, !failed) else {
            return if failed {
                Err("Aucun programme pour cette chaîne.")
            } else {
                Ok(false)
            };
        };
        let mut list = programmes(rows, source, &self.channel, now);
        if list.broadcasts.is_empty() {
            return Err("Aucun programme pour cette chaîne.");
        }
        if let Some(i) = self
            .initial
            .and_then(|stamp| list.broadcasts.iter().position(|&(a, _)| a == stamp))
        {
            list.selected = i;
        }
        self.list = Some(list);
        self.last = now;
        Ok(true)
    }

    pub fn navigate(&mut self, key: i32, now: i64, day: impl Fn(i64) -> i64) {
        if let Some(list) = &mut self.list {
            match key {
                19 => list.step(-1),
                20 => list.step(1),
                92 | 166 => list.step(-9),
                93 | 167 => list.step(9),
                21 | 22 => list.jump_day(key == 22, day),
                184 => list.on_air(now),
                _ => {}
            }
        }
    }

    pub fn touch(&mut self, x: f32, y: f32) -> Option<i32> {
        if !(0.04..=0.96).contains(&x) || !(0.04..=0.96).contains(&y) {
            return Some(4);
        }
        let list = self.list.as_mut()?;
        if (0.06..0.35).contains(&x) && (0.78..0.872).contains(&y) {
            return Some(23);
        }
        if !(0.37..0.94).contains(&x) || !(0.156..0.875).contains(&y) {
            return None;
        }
        let first = list
            .selected
            .saturating_sub(4)
            .min(list.matches.len().saturating_sub(9));
        let index = first + ((y - 0.156) * 9. / 0.719) as usize;
        if index >= list.matches.len() {
            return None;
        }
        list.selected = index;
        Some(23)
    }

    /// Guard against channel changes, revoked access, expired replays and
    /// stale dynamic {now} URLs. Permission belongs to the source channel.
    pub fn confirm(
        &mut self,
        source: &Source,
        channel: &Item,
        playing: &Item,
        member: &Member,
        scope: &str,
        now: i64,
    ) -> Result<Item, &'static str> {
        if playing.kind != Kind::Live
            || playing.id != self.playing
            || channel.kind != Kind::Live
            || channel.id != self.channel.id
            || channel.url != self.channel.url
            || !member.visible(channel, scope)
        {
            return Err("Replay indisponible");
        }
        let list = self.list.as_mut().ok_or("Chargement…")?;
        list.update_guide(source, channel, now);
        let item = list.current().ok_or("Replay indisponible")?;
        if item.kind == Kind::Live {
            return Ok(channel.clone());
        }
        if item.url.is_empty() {
            return Err(if list.broadcasts[list.selected].0 > now {
                "Ce programme n’a pas encore commencé."
            } else {
                "Replay indisponible"
            });
        }
        Ok(item.clone())
    }
}
