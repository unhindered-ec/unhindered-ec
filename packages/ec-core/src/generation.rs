//! Manage generations of populations.

use std::ops::Add;

use num_traits::One;

use crate::population::Population;

/// A population with an associated generation identifier.
pub trait Generation: Sized {
    /// The type of the generation identifier.
    type Id: Ord;

    /// The type of the population associated with the generation.
    type Population: Population;

    /// Get the generation identifier.
    fn id(&self) -> &Self::Id;

    /// Get the population of the generation.
    fn population(&self) -> &Self::Population;

    /// Replace the population and advance the generation number by one step.
    #[must_use]
    fn advance(self, population: Self::Population) -> Self;
}

impl<I, P> Generation for (I, P)
where
    I: Ord + One + Add<Output = I>,
    P: Population,
{
    type Id = I;
    type Population = P;

    fn id(&self) -> &I {
        &self.0
    }

    fn population(&self) -> &P {
        &self.1
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Addition is used to advance the generation identifier"
    )]
    fn advance(self, population: P) -> Self {
        (self.0 + I::one(), population)
    }
}
