//! Manage generations of populations.

mod error;

use num_traits::{CheckedAdd, One};

pub use self::error::GenerationOverflowError;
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
}

impl<I, P> Generation for (I, P)
where
    I: Ord,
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
}

/// Advance one generation to the next.
pub trait Advance: Generation {
    /// The error type returned when advancing fails.
    type Error;

    /// Replace the population and advance the generation number by one step.
    ///
    /// # Errors
    ///
    /// Implementors of this method should return an error if advancing the
    /// generation fails, such as when the generation identifier overflows.
    fn advanced_to(self, new_population: Self::Population) -> Result<Self, Self::Error>;
}

impl<I, P> Advance for (I, P)
where
    I: Ord + One + CheckedAdd,
    P: Population,
{
    type Error = GenerationOverflowError<I>;

    fn advanced_to(self, new_population: P) -> Result<Self, Self::Error> {
        match self.0.checked_add(&I::one()) {
            Some(next) => Ok((next, new_population)),
            None => Err(GenerationOverflowError::new(self.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Advance, GenerationOverflowError};

    #[test]
    fn advancing_a_tuple_reports_id_overflow() {
        let last = (u8::MAX, [1]);

        assert_eq!(
            last.advanced_to([2]),
            Err(GenerationOverflowError::new(u8::MAX))
        );
    }
}
