use std::marker::PhantomData;

use super::{Evolver, Parallel};
use crate::{
    operator::{Either, Operator},
    population::Population,
};

/// A serial evolver that uses a child maker to build the next generation of
/// individuals.
#[derive(Clone, Debug, Default)]
pub struct Serial<C, P> {
    child_maker: C,
    _p: PhantomData<fn() -> P>,
}

impl<C, P> Serial<C, P> {
    /// Create a new serial evolver from the given child maker.
    pub const fn new(child_maker: C) -> Self {
        Self {
            child_maker,
            _p: PhantomData,
        }
    }
}

impl<C, P> Serial<C, P> {
    /// Convert this serial evolver into a parallel evolver if `parallel` is
    /// `true`.
    pub fn or_parallel_if(self, parallel: bool) -> Either<Self, Parallel<C, P>> {
        if parallel {
            Either::right(Parallel::new(self.child_maker))
        } else {
            Either::left(self)
        }
    }
}

impl<C, P, E> Evolver<P> for Serial<C, P>
where
    C: for<'a> Operator<&'a P, Output = P::Individual, Error = E>,
    P: Population + FromIterator<P::Individual>,
{
    type Error = E;

    fn evolve<Rng>(&self, population: P, rng: &mut Rng) -> Result<P, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        let new_population = std::iter::repeat_n(&population, population.size())
            .map(|pop| self.child_maker.apply(pop, rng))
            .collect::<Result<_, _>>()?;

        Ok(new_population)
    }
}

#[cfg(test)]
mod tests {
    use super::{Evolver, Serial};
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
        let next = Serial::new(child_maker)
            .evolve(population, &mut rand::rng())
            .unwrap();

        assert_eq!(next, vec![EcIndividual::new(20, 20); 2]);
    }
}
