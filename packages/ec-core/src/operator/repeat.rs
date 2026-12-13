use crate::{
    generation::Generation,
    operator::{evolver::Evolver, mutator::Mutator},
};

/// An operator that repeats another operator a given number of times.
///
/// # Examples
///
/// Use [`Evolver::repeat`] to advance three generations with a single call
/// to [`Evolver::evolve`].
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
/// # let population = vec![EcIndividual::new(10, 10), EcIndividual::new(20, 20)];
/// let evolver = Serial::new(child_maker).repeat(3);
/// let next = evolver.evolve((0, population), &mut rand::rng())?;
///
/// assert_eq!(*next.id(), 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Repeat<T> {
    operator: T,
    count: usize,
}

impl<T> Repeat<T> {
    /// Creates a new repeat operator from the given operator and count.
    pub const fn new(operator: T, count: usize) -> Self {
        Self { operator, count }
    }
}

impl<G, T> Mutator<G> for Repeat<T>
where
    T: Mutator<G>,
{
    type Error = T::Error;

    fn mutate<Rng>(&self, mut genome: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        for _ in 0..self.count {
            genome = self.operator.mutate(genome, rng)?;
        }

        Ok(genome)
    }
}

impl<G, T> Evolver<G> for Repeat<T>
where
    G: Generation,
    T: Evolver<G>,
{
    type Error = T::Error;

    fn evolve<Rng>(&self, mut generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        for _ in 0..self.count {
            generation = self.operator.evolve(generation, rng)?;
        }

        Ok(generation)
    }
}
