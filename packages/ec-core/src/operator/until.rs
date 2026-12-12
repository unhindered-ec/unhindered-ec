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
/// let evolver = Serial::new(child_maker).until(|generation: &(_, _)| *generation.id() >= 3);
/// let next = evolver.evolve((0, population), &mut rng)?;
/// assert_eq!(*next.id(), 3);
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
    F: Fn(&G) -> bool,
{
    type Error = T::Error;

    fn mutate<Rng>(&self, mut genome: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        while !(self.predicate)(&genome) {
            genome = self.operator.mutate(genome, rng)?;
        }

        Ok(genome)
    }
}

impl<G, T, F> Evolver<G> for Until<T, F>
where
    G: Generation,
    T: Evolver<G>,
    F: Fn(&G) -> bool,
{
    type Error = T::Error;

    fn evolve<Rng>(&self, mut generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        while !(self.predicate)(&generation) {
            generation = self.operator.evolve(generation, rng)?;
        }

        Ok(generation)
    }
}
