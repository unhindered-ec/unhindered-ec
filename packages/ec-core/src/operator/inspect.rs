use crate::{
    generation::Generation,
    operator::{
        evolver::Evolver, mutator::Mutator, recombinator::Recombinator, selector::Selector,
    },
    population::Population,
};

/// An operator that inspects the output of another operator.
///
/// # Examples
///
/// This example demonstrates how to use the [`Inspect`] operator to print the
/// population of each generation during evolution.
///
/// ```no_run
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
/// #
/// # let population = vec![
/// #     EcIndividual::new(10, 10),
/// #     EcIndividual::new(50, 50),
/// #     EcIndividual::new(20, 20),
/// # ];
/// # let scorer = FnScorer(|genome: &i32| *genome);
/// # let child_maker = Select::new(Best)
/// #     .then(GenomeExtractor)
/// #     .wrap::<GenomeScorer<_, _>>(scorer);
/// let first_generation = (0, population);
/// let second_generation = Serial::new(child_maker)
///     .inspect(|generation: &(_, _)| {
///         println!(
///             "Generation {}: {:?}",
///             generation.id(),
///             generation.population()
///         );
///     })
///     .evolve(first_generation, &mut rand::rng())?;
/// # let _ = second_generation;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Inspect<T, F> {
    operator: T,
    inspector: F,
}

impl<T, F> Inspect<T, F> {
    /// Create a new inspect operator from the given operator and inspector
    /// function.
    pub const fn new(operator: T, inspector: F) -> Self {
        Self {
            operator,
            inspector,
        }
    }
}

impl<P, T, F> Selector<P> for Inspect<T, F>
where
    P: Population,
    T: Selector<P>,
    F: Fn(&P::Individual),
{
    type Error = T::Error;

    fn select<'pop, Rng>(
        &self,
        population: &'pop P,
        rng: &mut Rng,
    ) -> Result<&'pop P::Individual, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        self.operator
            .select(population, rng)
            .inspect(|individual| (self.inspector)(individual))
    }
}

impl<G, T, F> Mutator<G> for Inspect<T, F>
where
    T: Mutator<G>,
    F: Fn(&G),
{
    type Error = T::Error;

    fn mutate<Rng>(&self, genome: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        self.operator
            .mutate(genome, rng)
            .inspect(|genome| (self.inspector)(genome))
    }
}

impl<G, T, F> Recombinator<G> for Inspect<T, F>
where
    T: Recombinator<G>,
    F: Fn(&T::Output),
{
    type Output = T::Output;
    type Error = T::Error;

    fn recombine<Rng>(&self, genomes: G, rng: &mut Rng) -> Result<Self::Output, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        self.operator
            .recombine(genomes, rng)
            .inspect(|output| (self.inspector)(output))
    }
}

impl<G, T, F> Evolver<G> for Inspect<T, F>
where
    G: Generation,
    T: Evolver<G>,
    F: Fn(&G),
{
    type Error = T::Error;

    fn evolve<Rng>(&self, generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        self.operator
            .evolve(generation, rng)
            .inspect(|generation| (self.inspector)(generation))
    }
}
