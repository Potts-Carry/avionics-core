// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A list of a fixed greatest length.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::iter::{Flatten, Take};
use core::marker::PhantomData;
use core::ops::{Deref, DerefMut};

use serde::de::{Deserialize, Deserializer, Error, SeqAccess, Visitor};
use serde::ser::{Serialize, Serializer};

use super::Full;

/// Up to `N` items, lent as a slice. There is no way to fill it that loses what does not fit:
/// it takes no iterator.
///
/// The places behind the end hold copies of other items, which nothing shows or compares.
#[derive(Clone)]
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

    /// Leaves none.
    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

impl<T: Clone, const N: usize> List<T, N> {
    /// Adds `item` at the end. A full list stays as it is.
    pub fn push(&mut self, item: T) -> Result<(), Full> {
        if N == 0 {
            return Err(Full);
        }
        let items = self
            .items
            .get_or_insert_with(|| [(); N].map(|()| item.clone()));
        *items.get_mut(self.len).ok_or(Full)? = item;
        self.len = self.len.saturating_add(1);
        Ok(())
    }

    /// Takes the last item away.
    pub fn pop(&mut self) -> Option<T> {
        let last = self.last().cloned()?;
        self.len = self.len.saturating_sub(1);
        Some(last)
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
