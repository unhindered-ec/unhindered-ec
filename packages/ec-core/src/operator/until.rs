use miette::Diagnostic;
use thiserror::Error;

use crate::{
    generation::Generation,
    operator::{evolver::Evolver, mutator::Mutator},
};

/// Repeats an operator until its output satisfies a predicate.
///
/// # Examples
///
/// This example demonstrates using this adapter to evolve a population until
/// the generation identifier reaches a specific number.
///
/// ```
/// # use ec_core::{
/// #     generation::Generation,
/// #     individual::{ec::EcIndividual, scorer::FnScorer},
/// #     operator::{
/// #         Composable,
/// #         evolver::{Evolver, Serial},
/// #         genome_extractor::GenomeExtractor,
/// #         genome_scorer::GenomeScorer,
/// #         selector::{Select, best::Best},
/// #     },
/// # };
/// # let scorer = FnScorer(|genome: &i32| *genome);
/// # let child_maker = Select::new(Best)
/// #     .then(GenomeExtractor)
/// #     .wrap::<GenomeScorer<_, _>>(scorer);
/// # let mut rng = rand::rng();
/// let population = vec![EcIndividual::new(10, 10), EcIndividual::new(20, 20)];
/// let evolver = Serial::new(child_maker).until(|_, generation: &(_, _)| *generation.id() >= 3);
/// let next = evolver.evolve((0, population), &mut rng)?;
/// assert_eq!(*next.id(), 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// This example demonstrates using this adapter to evolve a population until
/// the iteration index reaches a specific number.
///
/// ```
/// # use ec_core::{
/// #     generation::Generation,
/// #     individual::{ec::EcIndividual, scorer::FnScorer},
/// #     operator::{
/// #         Composable,
/// #         evolver::{Evolver, Serial},
/// #         genome_extractor::GenomeExtractor,
/// #         genome_scorer::GenomeScorer,
/// #         selector::{Select, best::Best},
/// #     },
/// # };
/// # let scorer = FnScorer(|genome: &i32| *genome);
/// # let child_maker = Select::new(Best)
/// #     .then(GenomeExtractor)
/// #     .wrap::<GenomeScorer<_, _>>(scorer);
/// # let mut rng = rand::rng();
/// let population = vec![EcIndividual::new(10, 10), EcIndividual::new(20, 20)];
/// let evolver = Serial::new(child_maker).until(|index, _| index >= 3);
/// let next = evolver.evolve((5, population), &mut rng)?;
/// assert_eq!(*next.id(), 8);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Until<T, F> {
    operator: T,
    predicate: F,
}

impl<T, F> Until<T, F> {
    /// Creates an operator that repeats another operator until the output
    /// satisfies the given predicate.
    pub const fn new(operator: T, predicate: F) -> Self {
        Self {
            operator,
            predicate,
        }
    }
}

impl<G, T, F> Mutator<G> for Until<T, F>
where
    T: Mutator<G>,
    F: Fn(usize, &G) -> bool,
{
    type Error = UntilError<T::Error>;

    fn mutate<Rng>(&self, mut genome: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        let mut index: usize = 0;

        while !(self.predicate)(index, &genome) {
            index = index.checked_add(1).ok_or(UntilError::Overflow)?;
            genome = self
                .operator
                .mutate(genome, rng)
                .map_err(UntilError::Operator)?;
        }

        Ok(genome)
    }
}

impl<G, T, F> Evolver<G> for Until<T, F>
where
    G: Generation,
    T: Evolver<G>,
    F: Fn(usize, &G) -> bool,
{
    type Error = UntilError<T::Error>;

    fn evolve<Rng>(&self, mut generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        let mut index: usize = 0;

        while !(self.predicate)(index, &generation) {
            index = index.checked_add(1).ok_or(UntilError::Overflow)?;
            generation = self
                .operator
                .evolve(generation, rng)
                .map_err(UntilError::Operator)?;
        }

        Ok(generation)
    }
}

/// The [`Until`] operator adapter error.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum UntilError<E> {
    /// Further iteration would overflow the index.
    #[error("Iteration index overflowed")]
    Overflow,

    /// The adapted operator returned an error.
    #[error("An error occurred in the adapted operator")]
    Operator(#[source] E),
}

impl<E> Diagnostic for UntilError<E>
where
    E: Diagnostic + 'static,
{
    fn diagnostic_source(&self) -> Option<&dyn Diagnostic> {
        match self {
            Self::Overflow => None,
            Self::Operator(err) => Some(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, convert::Infallible};

    use super::{Mutator, Until};

    struct Increment;

    impl Mutator<u8> for Increment {
        type Error = Infallible;

        fn mutate<Rng>(&self, genome: u8, _: &mut Rng) -> Result<u8, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Ok(genome.saturating_add(1))
        }
    }

    #[test]
    fn mutation_index_starts_at_zero_for_each_run() {
        let mut rng = rand::rng();
        let observed = RefCell::new(Vec::new());
        let mutator = Until::new(Increment, |index, genome: &u8| {
            observed.borrow_mut().push((index, *genome));
            index >= 2
        });

        assert_eq!(mutator.mutate(5, &mut rng), Ok(7));
        assert_eq!(mutator.mutate(9, &mut rng), Ok(11));
        assert_eq!(
            observed.into_inner(),
            [(0, 5), (1, 6), (2, 7), (0, 9), (1, 10), (2, 11)]
        );
    }
}
