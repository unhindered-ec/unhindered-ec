//! Evolve populations of individuals across generations.

mod parallel;
mod serial;

pub use self::{parallel::Parallel, serial::Serial};
use crate::population::Population;

/// Evolves a population of individuals.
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
/// let next = evolver.evolve(population, &mut rand::rng())?;
///
/// assert_eq!(next, vec![EcIndividual::new(50, 50); 3]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Evolver<P>
where
    P: Population,
{
    /// The error type returned when evolving the population fails.
    type Error;

    /// Evolves the given population into the next generation.
    ///
    /// # Errors
    ///
    /// This function will return an error if evolving the population fails.
    fn evolve<Rng>(&self, population: P, rng: &mut Rng) -> Result<P, Self::Error>
    where
        Rng: rand::Rng + ?Sized;
}
