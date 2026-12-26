// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A list of a fixed greatest length.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::iter::{Flatten, Take};
use core::marker::PhantomData;
use core::ops::{Deref, DerefMut, Range};

use serde::de::{Deserialize, Deserializer, Error, SeqAccess, Visitor};
use serde::ser::{Serialize, Serializer};

use super::{EditRefused, Full};

/// Up to `N` items, lent as a slice. There is no way to fill it that loses what does not fit:
/// it takes no iterator.
///
/// The places behind the end hold copies of other items, which nothing shows or compares.
///
/// The first item of a list made by [`Self::new`] fills all places, on the stack. A long list is
/// made by [`Self::with_room`] where it stays, and is filled, edited and emptied there. Moving
/// or cloning it copies all places through the stack again, so it is handed on by reference, and
/// a second one is brought up to it with `clone_from`, which writes where that one lies.
pub struct List<T, const N: usize> {
    items: Option<[T; N]>,
    len: usize,
}

impl<T, const N: usize> List<T, N> {
    /// A list with nothing in it.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: None,
            len: 0,
        }
    }

    /// A list with nothing in it that has all its places from the start, filled with `spare`,
    /// which nothing shows. In a static or a constant it never lies on the stack.
    #[must_use]
    pub const fn with_room(spare: T) -> Self
    where
        T: Copy,
    {
        Self {
            items: Some([spare; N]),
            len: 0,
        }
    }

    /// A list with nothing in it that has all its places from the start, filled with `places`,
    /// which nothing shows. For items that cannot be copied, where [`Self::with_room`] cannot be
    /// used: a constant fills an array of them.
    #[must_use]
    pub const fn with_places(places: [T; N]) -> Self {
        Self {
            items: Some(places),
            len: 0,
        }
    }

    /// How many items there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether there is none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The items.
    #[must_use]
    pub fn items(&self) -> &[T] {
        let items = self.items.as_ref().and_then(|items| items.get(..self.len));
        items.unwrap_or_default()
    }

    /// Leaves the first `len` items and drops the rest. A shorter list stays as it is.
    pub fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }

    /// Leaves none. The places stay, for the items to come.
    pub const fn clear(&mut self) {
        self.len = 0;
    }

    /// Leaves the items that `keeps` says yes to, in their order.
    pub fn retain(&mut self, mut keeps: impl FnMut(&T) -> bool) {
        let items: &mut [T] = self;
        let mut kept: usize = 0;
        for at in 0..items.len() {
            if items.get(at).is_some_and(&mut keeps) {
                items.swap(kept, at);
                kept = kept.saturating_add(1);
            }
        }
        self.truncate(kept);
    }
}

impl<T: Clone, const N: usize> List<T, N> {
    /// Adds `item` at the end. A full list stays as it is.
    pub fn push(&mut self, item: T) -> Result<(), Full> {
        if N == 0 {
            return Err(Full);
        }
        if self.items.is_none() {
            self.make_room(&item);
        }
        let places = self.items.as_mut().ok_or(Full)?;
        *places.get_mut(self.len).ok_or(Full)? = item;
        self.len = self.len.saturating_add(1);
        Ok(())
    }

    /// Fills all places with `item`. It stands apart, for it needs a stack as large as the list,
    /// and what only writes into the places must not.
    #[cold]
    #[inline(never)]
    fn make_room(&mut self, item: &T) {
        self.items = Some([(); N].map(|()| item.clone()));
    }

    /// Puts `item` before the one at `at`, or at the end where `at` is the length.
    ///
    /// # Errors
    ///
    /// The list has no such place, or else it is full. It stays as it is.
    pub fn insert(&mut self, at: usize, item: T) -> Result<(), EditRefused> {
        if at > self.len {
            return Err(EditRefused::NoSuchPlace);
        }
        self.push(item)?;
        self.get_mut(at..).unwrap_or_default().rotate_right(1);
        Ok(())
    }

    /// Takes the item at `at` away. None where there is none.
    pub fn remove(&mut self, at: usize) -> Option<T> {
        let behind = self.get_mut(at..).filter(|behind| !behind.is_empty())?;
        behind.rotate_left(1);
        self.pop()
    }

    /// Puts `items` in the place of those in `range`, which may be empty.
    ///
    /// # Errors
    ///
    /// The list has no such range, or else the items do not all fit. It stays as it is.
    pub fn splice(&mut self, range: Range<usize>, items: &[T]) -> Result<(), EditRefused> {
        let gone = range.end.checked_sub(range.start);
        let gone = gone.filter(|_| range.end <= self.len);
        let gone = gone.ok_or(EditRefused::NoSuchPlace)?;
        let stay = self.len.saturating_sub(gone);
        let len = stay.checked_add(items.len()).filter(|len| *len <= N);
        let len = len.ok_or(Full)?;
        if let Some(first) = items.first()
            && self.items.is_none()
        {
            self.make_room(first);
        }
        // The spare places behind the end come to where the items need them, or the ones left
        // over go there.
        self.len = self.len.max(len);
        let behind = self.get_mut(range.start..).unwrap_or_default();
        match items.len().checked_sub(gone) {
            Some(more) => behind.rotate_right(more),
            None => behind.rotate_left(gone.saturating_sub(items.len())),
        }
        for (place, item) in behind.iter_mut().zip(items) {
            place.clone_from(item);
        }
        self.len = len;
        Ok(())
    }

    /// Takes the last item away.
    pub fn pop(&mut self) -> Option<T> {
        let last = self.last().cloned()?;
        self.len = self.len.saturating_sub(1);
        Some(last)
    }
}

impl<T: Clone, const N: usize> Clone for List<T, N> {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
            len: self.len,
        }
    }

    /// Writes into the places that are there.
    fn clone_from(&mut self, source: &Self) {
        if let Some(first) = source.first()
            && self.items.is_none()
        {
            self.make_room(first);
        }
        self.len = source.len;
        for (place, item) in self.iter_mut().zip(source) {
            place.clone_from(item);
        }
    }
}

impl<T: Clone, const N: usize> TryFrom<&[T]> for List<T, N> {
    type Error = Full;

    /// All of `items`, or none of them.
    fn try_from(items: &[T]) -> Result<Self, Full> {
        let mut list = Self::new();
        for item in items {
            list.push(item.clone())?;
        }
        Ok(list)
    }
}

impl<T, const N: usize> Default for List<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Deref for List<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.items()
    }
}

impl<T, const N: usize> DerefMut for List<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        let items = self.items.as_mut();
        let items = items.and_then(|items| items.get_mut(..self.len));
        items.unwrap_or_default()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a List<T, N> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T, const N: usize> IntoIterator for List<T, N> {
    type Item = T;
    type IntoIter = Take<Flatten<core::option::IntoIter<[T; N]>>>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter().flatten().take(self.len)
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for List<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self).finish()
    }
}

impl<T: PartialEq, const N: usize> PartialEq for List<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.items() == other.items()
    }
}

impl<T: Eq, const N: usize> Eq for List<T, N> {}

impl<T: PartialOrd, const N: usize> PartialOrd for List<T, N> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.items().partial_cmp(other.items())
    }
}

impl<T: Ord, const N: usize> Ord for List<T, N> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.items().cmp(other.items())
    }
}

impl<T: Hash, const N: usize> Hash for List<T, N> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.items().hash(state);
    }
}

/// Written as a list of any length is, so a stored one can still be read.
impl<T: Serialize, const N: usize> Serialize for List<T, N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self)
    }
}

/// A stored list that is too long is an error.
impl<'de, T: Deserialize<'de> + Clone, const N: usize> Deserialize<'de> for List<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(Items(PhantomData))
    }
}

struct Items<T, const N: usize>(PhantomData<T>);

impl<'de, T: Deserialize<'de> + Clone, const N: usize> Visitor<'de> for Items<T, N> {
    type Value = List<T, N>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a list of {N} items at most")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self::Value, A::Error> {
        let mut list = List::new();
        for _ in 0..N {
            let Some(item) = items.next_element()? else {
                return Ok(list);
            };
            list.push(item).map_err(A::Error::custom)?;
        }
        if items.next_element::<T>()?.is_some() {
            return Err(A::Error::custom(Full));
        }
        Ok(list)
    }
}

#[cfg(test)]
mod tests;
