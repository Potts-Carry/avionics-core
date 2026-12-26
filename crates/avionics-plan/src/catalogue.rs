// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The catalogue of plans that are kept.

#[cfg(test)]
mod tests;

use avionics_base::navdata::PlaceName;

use super::numbers::Numbers;
use super::plan::Plan;
use super::refusal::PlanRefusal;
use super::stored::StoredPlan;

/// Where a deck keeps plans: in memory, in a file, or in memory that needs no power. It has
/// numbered places, and one that holds an [empty](StoredPlan::is_empty) plan is free.
pub trait Shelf<const LEGS: usize> {
    /// Why it cannot read or write.
    type Fault;

    /// How many places it has, from zero on.
    fn places(&self) -> usize;

    /// Reads the plan at `place` into `plan`, whatever is there.
    ///
    /// # Errors
    ///
    /// It cannot be read.
    fn read(&self, place: usize, plan: &mut StoredPlan<LEGS>) -> Result<(), Self::Fault>;

    /// Writes `plan` to `place`.
    ///
    /// # Errors
    ///
    /// It cannot be written. The place holds the old plan or the new one then, and never a part
    /// of one.
    fn write(&mut self, place: usize, plan: &StoredPlan<LEGS>) -> Result<(), Self::Fault>;
}

/// Why something is not done with a kept plan. The catalogue is as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogueRefusal<F> {
    /// Every place holds a plan.
    Full,
    /// There is no plan at that place.
    NothingThere,
    /// The plan itself is in the way.
    Plan(PlanRefusal),
    /// The deck cannot read or write it.
    Fault(F),
}

/// The plans on a shelf. It works on one of them at a time, in room that the deck lends.
#[derive(Debug)]
pub struct Catalogue<'a, S, const LEGS: usize> {
    shelf: &'a mut S,
    lent: &'a mut StoredPlan<LEGS>,
}

impl<'a, S: Shelf<LEGS>, const LEGS: usize> Catalogue<'a, S, LEGS> {
    /// That on `shelf`. What is in `lent` is lost.
    pub const fn on(shelf: &'a mut S, lent: &'a mut StoredPlan<LEGS>) -> Self {
        Self { shelf, lent }
    }

    /// The plan at `place`.
    ///
    /// # Errors
    ///
    /// There is none, or it cannot be read.
    pub fn plan(&mut self, place: usize) -> Result<&StoredPlan<LEGS>, CatalogueRefusal<S::Fault>> {
        if self.read(place)? {
            Ok(self.lent)
        } else {
            Err(CatalogueRefusal::NothingThere)
        }
    }

    /// Keeps `plan` at the first free place, by `name`. Which place that is.
    ///
    /// # Errors
    ///
    /// There is nothing in the plan, no place is free, or one cannot be read or written.
    pub fn store(
        &mut self,
        plan: &Plan<LEGS>,
        name: PlaceName,
    ) -> Result<usize, CatalogueRefusal<S::Fault>> {
        let place = self.free()?;
        self.fill(plan)?;
        self.lent.name = name;
        self.write(place)?;
        Ok(place)
    }

    /// Keeps `plan` at `place`, in the place of the one there, whose name it gets. So one that
    /// was opened and changed is put back.
    ///
    /// # Errors
    ///
    /// There is nothing in the plan, there is none at that place, or it cannot be read or written.
    pub fn exchange(
        &mut self,
        place: usize,
        plan: &Plan<LEGS>,
    ) -> Result<(), CatalogueRefusal<S::Fault>> {
        self.plan(place)?;
        self.fill(plan)?;
        self.write(place)
    }

    /// Gives the plan at `place` another name.
    ///
    /// # Errors
    ///
    /// There is none, or it cannot be read or written.
    pub fn rename(
        &mut self,
        place: usize,
        name: PlaceName,
    ) -> Result<(), CatalogueRefusal<S::Fault>> {
        self.plan(place)?;
        self.lent.name = name;
        self.write(place)
    }

    /// Keeps the plan at `place` a second time, at the first free place. Which place that is.
    ///
    /// # Errors
    ///
    /// There is no such plan, no place is free, or one cannot be read or written.
    pub fn copy(&mut self, place: usize) -> Result<usize, CatalogueRefusal<S::Fault>> {
        self.plan(place)?;
        let free = self.free()?;
        self.plan(place)?;
        self.write(free)?;
        Ok(free)
    }

    /// Takes the plan at `place` out. The others keep their places.
    ///
    /// # Errors
    ///
    /// There is none, or it cannot be read or written.
    pub fn remove(&mut self, place: usize) -> Result<(), CatalogueRefusal<S::Fault>> {
        self.plan(place)?;
        self.lent.clear();
        self.lent.name = PlaceName::EMPTY;
        self.write(place)
    }

    /// Makes `plan` the one at `place`, as [`Plan::restore`] does: to look at it, to change it, or
    /// to fly it with [`Navigation::replace`](crate::Navigation::replace).
    ///
    /// # Errors
    ///
    /// There is none, it cannot be read, or one of the reasons of [`Plan::restore`].
    pub fn open(
        &mut self,
        place: usize,
        plan: &mut Plan<LEGS>,
        numbers: &mut Numbers,
    ) -> Result<(), CatalogueRefusal<S::Fault>> {
        let stored = self.plan(place)?;
        let done = plan.restore(stored, numbers);
        done.map_err(CatalogueRefusal::Plan)
    }

    /// The first free place.
    fn free(&mut self) -> Result<usize, CatalogueRefusal<S::Fault>> {
        for place in 0..self.shelf.places() {
            if !self.read(place)? {
                return Ok(place);
            }
        }
        Err(CatalogueRefusal::Full)
    }

    /// Reads what is at `place`, and says whether it is a plan.
    fn read(&mut self, place: usize) -> Result<bool, CatalogueRefusal<S::Fault>> {
        if place >= self.shelf.places() {
            return Ok(false);
        }
        let done = self.shelf.read(place, self.lent);
        done.map_err(CatalogueRefusal::Fault)?;
        Ok(!self.lent.is_empty())
    }

    fn fill(&mut self, plan: &Plan<LEGS>) -> Result<(), CatalogueRefusal<S::Fault>> {
        plan.store(self.lent);
        if self.lent.is_empty() {
            return Err(CatalogueRefusal::Plan(PlanRefusal::NothingThere));
        }
        Ok(())
    }

    fn write(&mut self, place: usize) -> Result<(), CatalogueRefusal<S::Fault>> {
        let done = self.shelf.write(place, self.lent);
        done.map_err(CatalogueRefusal::Fault)
    }
}

/// A shelf in memory, with `PLANS` places. It is large: make it in a static, or behind a pointer.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryShelf<const PLANS: usize, const LEGS: usize> {
    plans: [StoredPlan<LEGS>; PLANS],
}

/// The shelf has no such place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSuchPlace;

impl<const PLANS: usize, const LEGS: usize> MemoryShelf<PLANS, LEGS> {
    /// With every place free.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            plans: [const { StoredPlan::new() }; PLANS],
        }
    }
}

impl<const PLANS: usize, const LEGS: usize> Default for MemoryShelf<PLANS, LEGS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const PLANS: usize, const LEGS: usize> Shelf<LEGS> for MemoryShelf<PLANS, LEGS> {
    type Fault = NoSuchPlace;

    fn places(&self) -> usize {
        PLANS
    }

    fn read(&self, place: usize, plan: &mut StoredPlan<LEGS>) -> Result<(), NoSuchPlace> {
        plan.clone_from(self.plans.get(place).ok_or(NoSuchPlace)?);
        Ok(())
    }

    fn write(&mut self, place: usize, plan: &StoredPlan<LEGS>) -> Result<(), NoSuchPlace> {
        let there = self.plans.get_mut(place).ok_or(NoSuchPlace)?;
        there.clone_from(plan);
        Ok(())
    }
}
