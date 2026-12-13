use std::marker::PhantomData;

use miette::Diagnostic;
use thiserror::Error;

use super::{Evolver, Parallel};
use crate::{
    generation::{Advance, Generation},
    operator::{Either, Operator},
    population::Population,
};

/// A serial evolver that uses a child maker to build the next generation of
/// individuals.
#[derive(Clone, Debug, Default)]
pub struct Serial<G, C> {
    child_maker: C,
    _p: PhantomData<fn() -> G>,
}

impl<G, C> Serial<G, C> {
    /// Create a new serial evolver from the given child maker.
    pub const fn new(child_maker: C) -> Self {
        Self {
            child_maker,
            _p: PhantomData,
        }
    }
}

impl<G, C> Serial<G, C> {
    /// Convert this serial evolver into a parallel evolver if `parallel` is
    /// `true`.
    pub fn or_parallel_if(self, parallel: bool) -> Either<Self, Parallel<G, C>> {
        if parallel {
            Either::right(Parallel::new(self.child_maker))
        } else {
            Either::left(self)
        }
    }
}

impl<G, P, C, E> Evolver<G> for Serial<G, C>
where
    G: Generation<Population = P> + Advance,
    P: Population + FromIterator<P::Individual>,
    C: for<'a> Operator<&'a P, Output = P::Individual, Error = E>,
{
    type Error = SerialError<G::Error, E>;

    fn evolve<Rng>(&self, generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        let size = generation.population().size();
        let population = std::iter::repeat_n(generation.population(), size)
            .map(|pop| self.child_maker.apply(pop, rng))
            .collect::<Result<_, _>>()
            .map_err(SerialError::Operator)?;

        generation
            .advanced_to(population)
            .map_err(SerialError::Generation)
    }
}

/// The [`Serial`] evolver error.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SerialError<G, C> {
    /// An error advancing the generation.
    #[error("Failed to advance the generation")]
    Generation(#[source] G),

    /// An error producing an individual.
    #[error("Failed to produce an individual")]
    Operator(#[source] C),
}

impl<G, C> Diagnostic for SerialError<G, C>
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
            .evolve((0, population), &mut rand::rng())
            .unwrap();

        assert_eq!(next, (1, vec![EcIndividual::new(20, 20); 2]));
    }
}
