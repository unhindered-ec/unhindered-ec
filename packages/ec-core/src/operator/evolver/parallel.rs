use std::marker::PhantomData;

use rayon::iter::{FromParallelIterator, ParallelIterator};

use super::Evolver;
use crate::{operator::Operator, population::Population};

/// A parallel evolver that uses a child maker to build the next generation of
/// individuals.
///
/// # Randomness
///
/// The implementation of [`Evolver`] for [`Parallel`] currently discards the
/// supplied random number generator, so seeding that RNG does not make parallel
/// evolution reproducible.
#[derive(Clone, Debug, Default)]
pub struct Parallel<C, P> {
    child_maker: C,
    _p: PhantomData<fn() -> P>,
}

impl<C, P> Parallel<C, P> {
    /// Create a new parallel evolver from the given child maker.
    pub const fn new(child_maker: C) -> Self {
        Self {
            child_maker,
            _p: PhantomData,
        }
    }
}

impl<C, P, E> Evolver<P> for Parallel<C, P>
where
    C: for<'a> Operator<&'a P, Output = P::Individual, Error = E> + Sync,
    P: Population<Individual: Send> + FromParallelIterator<P::Individual> + Sync,
    E: Send,
{
    type Error = E;

    fn evolve<Rng>(&self, population: P, _: &mut Rng) -> Result<P, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        let new_population = rayon::iter::repeat_n(&population, population.size())
            .map_init(rand::rng, |rng, pop| self.child_maker.apply(pop, rng))
            .collect::<Result<_, _>>()?;

        Ok(new_population)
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
            .evolve(population, &mut rand::rng())
            .unwrap();

        assert_eq!(next, vec![EcIndividual::new(20, 20); 2]);
    }
}
