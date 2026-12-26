//! What is said. Each of you has one list of things you have done, in order; both computers keep both lists. When you meet
//! again you only tell how far you have come, and get the rest. So nothing is lost, and nothing comes twice.
use crate::keys::{Public, random};
use std::collections::{BTreeMap, HashSet};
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
pub enum Op { Say { id: Id, room: u8, at: u64, text: String, answers: Option<Id>, file: Option<File> }, Edit { id: Id, text: String }, Delete { id: Id }, Like { id: Id, emoji: String, on: bool },
    /// Any of the above, but only for one of them. The others get an empty line in its place, so that everybody still agrees on how many there are.
    Private { to: Public, #[serde(deserialize_with = "plain")] op: Box<Op> } }
/// What is private is one of the first four, never private once more: something endless in there would eat up the memory.
fn plain<'a, D: serde::Deserializer<'a>>(d: D) -> Result<Box<Op>, D::Error> {
    #[derive(Deserialize)] enum Plain { Say { id: Id, room: u8, at: u64, text: String, answers: Option<Id>, file: Option<File> }, Edit { id: Id, text: String }, Delete { id: Id }, Like { id: Id, emoji: String, on: bool } }
    Ok(Box::new(match Plain::deserialize(d)? { Plain::Say { id, room, at, text, answers, file } => Op::Say { id, room, at, text, answers, file }, Plain::Edit { id, text } => Op::Edit { id, text }, Plain::Delete { id } => Op::Delete { id }, Plain::Like { id, emoji, on } => Op::Like { id, emoji, on } }))
}
impl Op {
    /// What it is about, private or not.
    pub fn what(&self) -> &Op { match self { Op::Private { op, .. } => op, o => o } }
    fn what_mut(&mut self) -> &mut Op { match self { Op::Private { op, .. } => op, o => o } }
    pub fn only_for(self, to: Option<Public>) -> Op { match to { Some(to) => Op::Private { to, op: Box::new(self) }, None => self } }
    /// Things a well-behaved Alcove never sends.
    pub fn sane(&self) -> bool { match self { Op::Say { room, text, file, .. } => *room < ROOMS && text.len() <= LONGEST * 4 && file.as_ref().is_none_or(|f| f.name.len() <= 400), Op::Edit { text, .. } => text.len() <= LONGEST * 4, Op::Delete { .. } => true, Op::Like { emoji, .. } => !emoji.is_empty() && emoji.len() <= 48, Op::Private { op, .. } => !matches!(**op, Op::Private { .. }) && op.sane() } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Msg { pub id: Id, pub mine: bool, /// Who said it. None: I did.
    pub who: Option<Public>, /// Only between me and this one.
    pub with: Option<Public>, pub room: u8, pub at: u64, pub text: String, pub answers: Option<Id>, pub file: Option<File>, pub edited: bool, /// What, whether I did it, and who else.
    pub likes: Vec<(String, bool, Vec<Public>)>, pub nr: u64 }
#[derive(Clone, Debug, PartialEq)]
pub enum Change { New(Id), Edited(Id), Liked(Id, String), Gone(Id) }

#[derive(Default)]
pub struct Talk { pub mine: Vec<Op>, pub theirs: BTreeMap<Public, Vec<Op>>, pub msgs: Vec<Msg>, latest: u64, /// Likes whose message has not come yet: the two lists are read one after the other.
    late: Vec<(Id, Option<Public>, String, bool)>, /// Which messages there are, so that a long history does not have to be searched for every new one.
    known: HashSet<Id> }
impl Msg {
    fn like(&mut self, who: Option<Public>, emoji: &str, on: bool) { if self.likes.iter().all(|l| l.0 != emoji) { if self.likes.len() >= 40 { return } self.likes.push((emoji.into(), false, vec![])) } let l = self.likes.iter_mut().find(|l| l.0 == emoji).expect("just there"); match who { None => l.1 = on, Some(w) => { l.2.retain(|x| *x != w); if on { l.2.push(w); l.2.sort_unstable() } } } self.likes.retain(|l| l.1 || !l.2.is_empty()) }
}
impl Talk {
    fn list(&mut self, who: Option<Public>) -> &mut Vec<Op> { match who { None => &mut self.mine, Some(w) => self.theirs.entry(w).or_default() } }
    /// How many things somebody has done, as far as I have heard.
    pub fn heard(&self, w: &Public) -> usize { self.theirs.get(w).map_or(0, |l| l.len()) }
    /// Everything, in the order it is written down.
    pub fn all(&self) -> impl Iterator<Item = (Option<Public>, &Op)> { self.mine.iter().map(|o| (None, o)).chain(self.theirs.iter().flat_map(|(w, l)| l.iter().map(|o| (Some(*w), o)))) }
    pub fn count(&self) -> usize { self.mine.len() + self.theirs.values().map(|l| l.len()).sum::<usize>() }
    pub fn get(&self, id: Id) -> Option<&Msg> { self.msgs.iter().rev().find(|m| m.id == id) }
    fn spot(&mut self, id: Id) -> Option<&mut Msg> { self.msgs.iter_mut().rev().find(|m| m.id == id) }
    pub fn say(&self, room: u8, text: String, answers: Option<Id>, file: Option<File>) -> Op { Op::Say { id: u128::from_le_bytes(random()), room, at: millis().max(self.latest + 1), text, answers, file } }
    /// Adds something one of you did. The bool: words were taken back, so the old ones must leave the disk too.
    pub fn add(&mut self, who: Option<Public>, op: Op) -> (Option<Change>, bool) {
        if !op.sane() { self.list(who).push(Op::Delete { id: 0 }); return (None, false) }      // still counted, so both agree on how many there are
        let (mut change, mut scrub) = (None, false); let with = match &op { Op::Private { to, .. } => Some(who.unwrap_or(*to)), _ => None };
        match op.what() {
            Op::Say { id, room, at, text, answers, file } => if !self.known.contains(id) && !(text.is_empty() && file.is_none()) {
                let at = (*at).min(millis() + 120_000); self.latest = self.latest.max(at); let nr = self.list(who).len() as u64 + 1;
                let m = Msg { id: *id, mine: who.is_none(), who, with, room: *room, at, text: text.clone(), answers: *answers, file: file.clone(), edited: false, likes: vec![], nr }; let mut m = m; self.late.retain(|l| if l.0 == *id { m.like(l.1, &l.2, l.3); false } else { true }); let i = self.msgs.partition_point(|x| (x.at, x.id) <= (m.at, m.id)); self.msgs.insert(i, m); self.known.insert(*id); change = Some(Change::New(*id));
            },
            Op::Edit { id, text } => if let Some(m) = self.spot(*id).filter(|m| m.who == who && !text.is_empty()) { m.edited = true; if m.text != *text { m.text = text.clone(); change = Some(Change::Edited(*id)); scrub = true } },
            Op::Delete { id } => if let Some(i) = self.msgs.iter().position(|m| m.id == *id && m.who == who) { self.msgs.remove(i); self.known.remove(id); change = Some(Change::Gone(*id)); scrub = true },
            Op::Like { id, emoji, on } => if let Some(m) = self.spot(*id) { if m.with.is_some() && who.is_some() && m.with != who { self.list(who).push(op); return (None, false) } m.like(who, emoji, *on); change = Some(Change::Liked(*id, emoji.clone())) } else if self.late.len() < 5000 { self.late.push((*id, who, emoji.clone(), *on)) },
            Op::Private { .. } => {}
        }
        let list = self.list(who);
        if scrub { let (which, new) = match op.what() { Op::Edit { id, text } => (*id, Some(text.clone())), Op::Delete { id } => (*id, None), _ => unreachable!() };
            for o in list.iter_mut() { match o.what_mut() { Op::Say { id, text, file, .. } if *id == which => { *text = new.clone().unwrap_or_default(); if new.is_none() { *file = None } } Op::Edit { id, text } if *id == which => text.clear(), _ => {} } } }
        list.push(op); (change, scrub)
    }
    /// The files that are still part of the conversation.
    pub fn files(&self) -> impl Iterator<Item = &File> { self.msgs.iter().filter_map(|m| m.file.as_ref()) }
}

#[cfg(test)]
mod tests {
    use super::*; const W: Option<Public> = Some([7; 32]); const ME: Option<Public> = None;
    fn text(t: &Talk) -> Vec<String> { t.msgs.iter().map(|m| m.text.clone()).collect() }
    #[test] fn said_changed_and_taken_back() {
        let mut t = Talk::default(); let o = t.say(0, "hello".into(), None, None); let Op::Say { id, .. } = o else { panic!() }; assert_eq!(t.add(ME, o).0, Some(Change::New(id)));
        assert_eq!(t.add(W, Op::Edit { id, text: "not yours".into() }).0, None); assert_eq!(t.add(W, Op::Delete { id }).0, None); assert_eq!(text(&t), ["hello"]);
        assert!(t.add(ME, Op::Edit { id, text: "secret".into() }).1); assert!(t.msgs[0].edited); t.add(W, Op::Like { id, emoji: "👍".into(), on: true }); assert_eq!(t.msgs[0].likes, [("👍".into(), false, vec![[7u8; 32]])]); t.add(W, Op::Like { id, emoji: "👍".into(), on: false }); assert!(t.msgs[0].likes.is_empty());
        assert_eq!(t.add(ME, Op::Delete { id }), (Some(Change::Gone(id)), true)); assert!(t.msgs.is_empty()); let left = format!("{:?}", t.mine); assert!(!left.contains("hello") && !left.contains("secret"), "{left}"); assert_eq!(t.mine.len(), 3);
        // read again from the disk the same thing comes out
        let mut u = Talk::default(); for o in t.mine.clone() { u.add(ME, o); } for o in t.theirs[&[7; 32]].clone() { u.add(W, o); } assert!(u.msgs.is_empty()); assert_eq!((u.mine.len(), u.heard(&[7; 32])), (t.mine.len(), t.heard(&[7; 32])));
    }
    #[test] fn a_like_comes_back_whatever_is_read_first() {
        let mut t = Talk::default(); let say = |id, s: &str| Op::Say { id, room: 0, at: id as u64, text: s.into(), answers: None, file: None }; t.add(W, say(7, "theirs")); t.add(ME, Op::Like { id: 7, emoji: "👍".into(), on: true }); t.add(ME, say(8, "mine")); t.add(ME, Op::Edit { id: 8, text: "changed".into() });
        let mut u = Talk::default(); for o in t.mine.clone() { u.add(ME, o); } for o in t.theirs[&[7; 32]].clone() { u.add(W, o); } assert_eq!(u.msgs, t.msgs); assert!(u.msgs[1].edited);
        // a like that was taken back stays taken back
        t.add(ME, Op::Like { id: 7, emoji: "👍".into(), on: false }); let mut u = Talk::default(); for o in t.mine.clone() { u.add(ME, o); } for o in t.theirs[&[7; 32]].clone() { u.add(W, o); } assert_eq!(u.msgs, t.msgs);
    }
    #[test] fn nonsense_is_counted_but_not_shown() { let mut t = Talk::default(); t.add(W, Op::Say { id: 1, room: 9, at: 0, text: "x".into(), answers: None, file: None }); t.add(W, Op::Like { id: 1, emoji: String::new(), on: true }); assert_eq!((t.heard(&[7; 32]), t.msgs.len()), (2, 0)) }
    #[test] fn order_is_the_same_whoever_reads_it() {
        let (mut a, mut b) = (Talk::default(), Talk::default()); let say = |id, at, s: &str| Op::Say { id, room: 0, at, text: s.into(), answers: None, file: None }; let (x, y) = ([say(1, 10, "1"), say(3, 30, "3")], [say(2, 20, "2"), say(4, 40, "4")]);
        for o in &x { a.add(ME, o.clone()); } for o in &y { a.add(W, o.clone()); } for o in &x { b.add(W, o.clone()); } for o in &y { b.add(ME, o.clone()); } assert_eq!(text(&a), ["1", "2", "3", "4"]); assert_eq!(text(&a), text(&b));
    }
    #[test] fn a_clock_from_the_future_does_not_push_everything_down() { let mut t = Talk::default(); t.add(W, Op::Say { id: 1, room: 0, at: u64::MAX, text: "x".into(), answers: None, file: None }); assert!(t.msgs[0].at <= millis() + 120_000); let o = t.say(0, "y".into(), None, None); t.add(ME, o); assert_eq!(text(&t), ["x", "y"]) }
    #[test] fn three_people_each_with_their_own() {
        let (a, b) = (Some([1; 32]), Some([2; 32])); let mut t = Talk::default(); let say = |id: Id, s: &str| Op::Say { id, room: 0, at: id as u64, text: s.into(), answers: None, file: None }; t.add(ME, say(1, "me")); t.add(a, say(2, "a")); t.add(b, say(3, "b"));
        // nobody can change or take back what another one said
        for (who, id) in [(a, 3), (b, 2), (a, 1), (ME, 2)] { t.add(who, Op::Edit { id, text: "x".into() }); t.add(who, Op::Delete { id }); } assert_eq!(text(&t), ["me", "a", "b"]);
        let like = |on| Op::Like { id: 1, emoji: "👍".into(), on }; t.add(a, like(true)); t.add(b, like(true)); t.add(ME, like(true)); t.add(a, like(true)); assert_eq!(t.msgs[0].likes, [("👍".to_string(), true, vec![[1; 32], [2; 32]])]); t.add(a, like(false)); assert_eq!(t.msgs[0].likes[0].2, [[2; 32]]); assert_eq!((t.heard(&[1; 32]), t.heard(&[2; 32]), t.count()), (8, 4, 16));
    }
    #[test] fn private_words() {
        let (a, b) = (Some([1; 32]), Some([2; 32])); let mut t = Talk::default(); let say = |id: Id| Op::Say { id, room: 0, at: id as u64, text: "psst".into(), answers: None, file: None };
        t.add(ME, say(1).only_for(a)); t.add(a, say(2).only_for(Some([9; 32]))); t.add(ME, say(3)); assert_eq!(t.msgs.iter().map(|m| m.with).collect::<Vec<_>>(), [a, a, None]);
        // somebody else has no say in it
        t.add(b, Op::Like { id: 1, emoji: "x".into(), on: true }); assert!(t.msgs[0].likes.is_empty()); t.add(a, Op::Like { id: 1, emoji: "x".into(), on: true }.only_for(a)); assert_eq!(t.msgs[0].likes.len(), 1);
        // what was changed or taken back is not left behind
        t.add(ME, Op::Edit { id: 1, text: "new".into() }.only_for(a)); t.add(a, Op::Delete { id: 2 }.only_for(a)); assert!(!format!("{:?}", (&t.mine[0], &t.theirs)).contains("psst")); assert_eq!(text(&t), ["new", "psst"]);
        // it reads the same after writing, and private in private is refused
        let o = say(5).only_for(a); let v = postcard::to_allocvec(&o).unwrap(); assert_eq!(postcard::from_bytes::<Op>(&v).unwrap(), o); let two = o.only_for(b); assert!(!two.sane() && postcard::from_bytes::<Op>(&postcard::to_allocvec(&two).unwrap()).is_err());
    }
}
