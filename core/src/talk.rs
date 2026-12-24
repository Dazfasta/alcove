//! What is said. Each of you has one list of things you have done, in order; both computers keep both lists. When you meet
//! again you only tell how far you have come, and get the rest. So nothing is lost, and nothing comes twice.
use crate::keys::random;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Id = u128;
pub type Hash = [u8; 32];
pub const ROOMS: u8 = 3;
pub const LONGEST: usize = 8000;
pub fn millis() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File { pub name: String, pub size: u64, pub hash: Hash, pub picture: bool }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op { Say { id: Id, room: u8, at: u64, text: String, answers: Option<Id>, file: Option<File> }, Edit { id: Id, text: String }, Delete { id: Id }, Like { id: Id, emoji: String, on: bool } }
impl Op {
    /// Things a well-behaved Alcove never sends.
    pub fn sane(&self) -> bool { match self { Op::Say { room, text, file, .. } => *room < ROOMS && text.len() <= LONGEST * 4 && file.as_ref().is_none_or(|f| f.name.len() <= 400), Op::Edit { text, .. } => text.len() <= LONGEST * 4, Op::Delete { .. } => true, Op::Like { emoji, .. } => !emoji.is_empty() && emoji.len() <= 48 } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Msg { pub id: Id, pub mine: bool, pub room: u8, pub at: u64, pub text: String, pub answers: Option<Id>, pub file: Option<File>, pub edited: bool, pub likes: Vec<(String, bool, bool)>, pub nr: u64 }
#[derive(Clone, Debug, PartialEq)]
pub enum Change { New(Id), Edited(Id), Liked(Id, String), Gone(Id) }

#[derive(Default)]
pub struct Talk { pub mine: Vec<Op>, pub theirs: Vec<Op>, pub msgs: Vec<Msg>, latest: u64, /// Likes whose message has not come yet: the two lists are read one after the other.
    late: Vec<(Id, bool, String, bool)> }
impl Msg {
    fn like(&mut self, mine: bool, emoji: &str, on: bool) { let room = self.likes.len() < 40; match self.likes.iter_mut().find(|l| l.0 == emoji) { Some(l) => if mine { l.1 = on } else { l.2 = on }, None if room => self.likes.push((emoji.into(), mine && on, !mine && on)), None => {} } self.likes.retain(|l| l.1 || l.2) }
}
impl Talk {
    pub fn get(&self, id: Id) -> Option<&Msg> { self.msgs.iter().rev().find(|m| m.id == id) }
    fn spot(&mut self, id: Id) -> Option<&mut Msg> { self.msgs.iter_mut().rev().find(|m| m.id == id) }
    pub fn say(&self, room: u8, text: String, answers: Option<Id>, file: Option<File>) -> Op { Op::Say { id: u128::from_le_bytes(random()), room, at: millis().max(self.latest + 1), text, answers, file } }
    /// Adds something one of you did. The bool: words were taken back, so the old ones must leave the disk too.
    pub fn add(&mut self, mine: bool, op: Op) -> (Option<Change>, bool) {
        if !op.sane() { (if mine { &mut self.mine } else { &mut self.theirs }).push(Op::Delete { id: 0 }); return (None, false) }      // still counted, so both agree on how many there are
        let (mut change, mut scrub) = (None, false);
        match &op {
            Op::Say { id, room, at, text, answers, file } => if self.get(*id).is_none() && !(text.is_empty() && file.is_none()) {
                let at = (*at).min(millis() + 120_000); self.latest = self.latest.max(at); let nr = if mine { self.mine.len() } else { self.theirs.len() } as u64 + 1;
                let m = Msg { id: *id, mine, room: *room, at, text: text.clone(), answers: *answers, file: file.clone(), edited: false, likes: vec![], nr }; let mut m = m; self.late.retain(|l| if l.0 == *id { m.like(l.1, &l.2, l.3); false } else { true }); let i = self.msgs.partition_point(|x| (x.at, x.id) <= (m.at, m.id)); self.msgs.insert(i, m); change = Some(Change::New(*id));
            },
            Op::Edit { id, text } => if let Some(m) = self.spot(*id).filter(|m| m.mine == mine && !text.is_empty()) { m.edited = true; if m.text != *text { m.text = text.clone(); change = Some(Change::Edited(*id)); scrub = true } },
            Op::Delete { id } => if let Some(i) = self.msgs.iter().position(|m| m.id == *id && m.mine == mine) { self.msgs.remove(i); change = Some(Change::Gone(*id)); scrub = true },
            Op::Like { id, emoji, on } => if let Some(m) = self.spot(*id) { m.like(mine, emoji, *on); change = Some(Change::Liked(*id, emoji.clone())) } else if self.late.len() < 5000 { self.late.push((*id, mine, emoji.clone(), *on)) },
        }
        let list = if mine { &mut self.mine } else { &mut self.theirs };
        if scrub { let (who, new) = match &op { Op::Edit { id, text } => (*id, Some(text.clone())), Op::Delete { id } => (*id, None), _ => unreachable!() };
            for o in list.iter_mut() { match o { Op::Say { id, text, file, .. } if *id == who => { *text = new.clone().unwrap_or_default(); if new.is_none() { *file = None } } Op::Edit { id, text } if *id == who => text.clear(), _ => {} } } }
        list.push(op); (change, scrub)
    }
    /// The files that are still part of the conversation.
    pub fn files(&self) -> impl Iterator<Item = &File> { self.msgs.iter().filter_map(|m| m.file.as_ref()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(t: &Talk) -> Vec<String> { t.msgs.iter().map(|m| m.text.clone()).collect() }
    #[test] fn said_changed_and_taken_back() {
        let mut t = Talk::default(); let o = t.say(0, "hello".into(), None, None); let Op::Say { id, .. } = o else { panic!() }; assert_eq!(t.add(true, o).0, Some(Change::New(id)));
        assert_eq!(t.add(false, Op::Edit { id, text: "not yours".into() }).0, None); assert_eq!(t.add(false, Op::Delete { id }).0, None); assert_eq!(text(&t), ["hello"]);
        assert!(t.add(true, Op::Edit { id, text: "secret".into() }).1); assert!(t.msgs[0].edited); t.add(false, Op::Like { id, emoji: "👍".into(), on: true }); assert_eq!(t.msgs[0].likes, [("👍".into(), false, true)]); t.add(false, Op::Like { id, emoji: "👍".into(), on: false }); assert!(t.msgs[0].likes.is_empty());
        assert_eq!(t.add(true, Op::Delete { id }), (Some(Change::Gone(id)), true)); assert!(t.msgs.is_empty()); let left = format!("{:?}", t.mine); assert!(!left.contains("hello") && !left.contains("secret"), "{left}"); assert_eq!(t.mine.len(), 3);
        // read again from the disk the same thing comes out
        let mut u = Talk::default(); for o in t.mine.clone() { u.add(true, o); } for o in t.theirs.clone() { u.add(false, o); } assert!(u.msgs.is_empty()); assert_eq!((u.mine.len(), u.theirs.len()), (t.mine.len(), t.theirs.len()));
    }
    #[test] fn a_like_comes_back_whatever_is_read_first() {
        let mut t = Talk::default(); let say = |id, s: &str| Op::Say { id, room: 0, at: id as u64, text: s.into(), answers: None, file: None }; t.add(false, say(7, "theirs")); t.add(true, Op::Like { id: 7, emoji: "👍".into(), on: true }); t.add(true, say(8, "mine")); t.add(true, Op::Edit { id: 8, text: "changed".into() });
        let mut u = Talk::default(); for o in t.mine.clone() { u.add(true, o); } for o in t.theirs.clone() { u.add(false, o); } assert_eq!(u.msgs, t.msgs); assert!(u.msgs[1].edited);
        // a like that was taken back stays taken back
        t.add(true, Op::Like { id: 7, emoji: "👍".into(), on: false }); let mut u = Talk::default(); for o in t.mine.clone() { u.add(true, o); } for o in t.theirs.clone() { u.add(false, o); } assert_eq!(u.msgs, t.msgs);
    }
    #[test] fn nonsense_is_counted_but_not_shown() { let mut t = Talk::default(); t.add(false, Op::Say { id: 1, room: 9, at: 0, text: "x".into(), answers: None, file: None }); t.add(false, Op::Like { id: 1, emoji: String::new(), on: true }); assert_eq!((t.theirs.len(), t.msgs.len()), (2, 0)) }
    #[test] fn order_is_the_same_whoever_reads_it() {
        let (mut a, mut b) = (Talk::default(), Talk::default()); let say = |id, at, s: &str| Op::Say { id, room: 0, at, text: s.into(), answers: None, file: None }; let (x, y) = ([say(1, 10, "1"), say(3, 30, "3")], [say(2, 20, "2"), say(4, 40, "4")]);
        for o in &x { a.add(true, o.clone()); } for o in &y { a.add(false, o.clone()); } for o in &x { b.add(false, o.clone()); } for o in &y { b.add(true, o.clone()); } assert_eq!(text(&a), ["1", "2", "3", "4"]); assert_eq!(text(&a), text(&b));
    }
    #[test] fn a_clock_from_the_future_does_not_push_everything_down() { let mut t = Talk::default(); t.add(false, Op::Say { id: 1, room: 0, at: u64::MAX, text: "x".into(), answers: None, file: None }); assert!(t.msgs[0].at <= millis() + 120_000); let o = t.say(0, "y".into(), None, None); t.add(true, o); assert_eq!(text(&t), ["x", "y"]) }
}
