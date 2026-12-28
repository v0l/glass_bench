use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::ToString;
use alloc::vec::Vec;

use spin::RwLock;

pub(crate) type Slices<T> = RwLock<Vec<&'static [T]>>;

static NAMES: RwLock<BTreeSet<&'static str>> = RwLock::new(BTreeSet::new());

pub(crate) fn name(name: &str) -> &'static str {
    let mut names = NAMES.write();
    if let Some(kept) = names.get(name) {
        return kept;
    }
    let kept: &'static str = Box::leak(name.to_string().into_boxed_str());
    names.insert(kept);
    kept
}

pub(crate) fn slice<T: PartialEq>(kept: &Slices<T>, all: Vec<T>) -> &'static [T] {
    let mut kept = kept.write();
    if let Some(found) = kept.iter().find(|k| ***k == *all) {
        return found;
    }
    let new: &'static [T] = Box::leak(all.into_boxed_slice());
    kept.push(new);
    new
}
