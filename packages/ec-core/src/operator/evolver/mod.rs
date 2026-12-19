//! Evolve populations of individuals across generations.

mod parallel;
mod serial;

pub use self::{
    parallel::{Parallel, ParallelError},
    serial::{Serial, SerialError},
};
use crate::{
    generation::Generation,
    operator::{Inspect, Repeat, Until},
};

/// Evolves a population of individuals from one generation to the next.
///
/// # Examples
///
/// Use [`Serial`] to build the next generation by repeatedly selecting the
/// best individual.
///
/// ```
/// # use ec_core::{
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
/// let population = vec![
///     EcIndividual::new(10, 10),
///     EcIndividual::new(50, 50),
///     EcIndividual::new(20, 20),
/// ];
/// let scorer = FnScorer(|genome: &i32| *genome);
/// let child_maker = Select::new(Best)
///     .then(GenomeExtractor)
///     .wrap::<GenomeScorer<_, _>>(scorer);
/// let evolver = Serial::new(child_maker);
/// let next = evolver.evolve((0, population), &mut rand::rng())?;
///
/// assert_eq!(next, (1, vec![EcIndividual::new(50, 50); 3]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Evolver<G>
where
    G: Generation,
{
    /// The error type returned when evolving fails.
    type Error;

    /// Evolves the given generation into the next generation.
    ///
    /// # Errors
    ///
    /// This function will return an error if evolving the generation fails.
    fn evolve<Rng>(&self, generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized;

    /// Inspect the evolution process by applying the given inspector function.
    ///
    /// This method constructs a new [`Inspect`] evolver adapter that wraps the
    /// current evolver and applies the given inspector function after each
    /// successful call to the inner evolver's `evolve` method. Depending on the
    /// inner evolver, this may not be after each individual generation.
    fn inspect<F>(self, inspector: F) -> Inspect<Self, F>
    where
        F: Fn(&G),
        Self: Sized,
    {
        Inspect::new(self, inspector)
    }

    /// Repeat the evolution process a given number of times.
    ///
    /// This method constructs a new [`Repeat`] evolver adapter that wraps the
    /// current evolver and applies the inner evolver's `evolve` method the
    /// specified number of times.
    fn repeat(self, count: usize) -> Repeat<Self>
    where
        Self: Sized,
    {
        Repeat::new(self, count)
    }

    /// Repeat the evolution process until the given predicate returns true.
    ///
    /// The predicate is checked on the initial generation as well as after each
    /// successful call to the inner evolver. This means that it is possible for
    /// the inner evolver to never be called if the predicate returns true on
    /// the initial generation.
    ///
    /// The predicate receives the iteration index and a reference to the
    /// generation. The index does not persist across multiple calls to `until`
    /// so it may be better to use the generation identifier instead.
    fn until<F>(self, predicate: F) -> Until<Self, F>
    where
        F: Fn(usize, &G) -> bool,
        Self: Sized,
    {
        Until::new(self, predicate)
    }
}
