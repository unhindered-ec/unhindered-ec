use std::marker::PhantomData;

use miette::Diagnostic;
use rayon::iter::{FromParallelIterator, ParallelIterator};
use thiserror::Error;

use super::Evolver;
use crate::{
    generation::{Advance, Generation},
    operator::Operator,
    population::Population,
};

/// A parallel evolver that uses a child maker to build the next generation of
/// individuals.
///
/// # Randomness
///
/// The implementation of [`Evolver`] for [`Parallel`] currently discards the
/// supplied random number generator, so seeding that RNG does not make parallel
/// evolution reproducible.
#[derive(Clone, Debug, Default)]
pub struct Parallel<G, C> {
    child_maker: C,
    _p: PhantomData<fn() -> G>,
}

impl<G, C> Parallel<G, C> {
    /// Create a new parallel evolver from the given child maker.
    pub const fn new(child_maker: C) -> Self {
        Self {
            child_maker,
            _p: PhantomData,
        }
    }
}

impl<G, P, C, E> Evolver<G> for Parallel<G, C>
where
    G: Generation<Population = P> + Advance,
    P: Population<Individual: Send> + FromParallelIterator<P::Individual> + Sync,
    C: for<'a> Operator<&'a P, Output = P::Individual, Error = E> + Sync,
    E: Send,
{
    type Error = ParallelError<G::Error, E>;

    fn evolve<Rng>(&self, generation: G, _: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        let size = generation.population().size();
        let population = rayon::iter::repeat_n(generation.population(), size)
            .map_init(rand::rng, |rng, pop| self.child_maker.apply(pop, rng))
            .collect::<Result<_, _>>()
            .map_err(ParallelError::Operator)?;

        generation
            .advanced_to(population)
            .map_err(ParallelError::Generation)
    }
}

/// The [`Parallel`] evolver error.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ParallelError<G, C> {
    /// An error advancing the generation.
    #[error("Failed to advance the generation")]
    Generation(#[source] G),

    /// An error producing an individual.
    #[error("Failed to produce an individual")]
    Operator(#[source] C),
}

impl<G, C> Diagnostic for ParallelError<G, C>
where
    G: Diagnostic + 'static,
    C: Diagnostic + 'static,
{
    fn diagnostic_source(&self) -> Option<&dyn Diagnostic> {
        match self {
            Self::Generation(err) => Some(err),
            Self::Operator(err) => Some(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Evolver, Parallel};
    use crate::{
        individual::{ec::EcIndividual, scorer::FnScorer},
        operator::{
            Composable,
            genome_extractor::GenomeExtractor,
            genome_scorer::GenomeScorer,
            selector::{Select, best::Best},
        },
    };

    #[test]
    fn makes_each_child_from_the_original_population() {
        let population = vec![EcIndividual::new(10, 10), EcIndividual::new(20, 20)];
        let scorer = FnScorer(|genome: &i32| *genome);
        let child_maker = Select::new(Best)
            .then(GenomeExtractor)
            .wrap::<GenomeScorer<_, _>>(scorer);
        let next = Parallel::new(child_maker)
            .evolve((0, population), &mut rand::rng())
            .unwrap();

        assert_eq!(next, (1, vec![EcIndividual::new(20, 20); 2]));
    }
}
