use miette::Diagnostic;

use super::{evolver::Evolver, mutator::Mutator, recombinator::Recombinator, selector::Selector};
use crate::{generation::Generation, population::Population};

/// A choice between two operators selected at runtime.
///
/// # Examples
///
/// This example constructs two [`Select`](super::selector::Select) operators of
/// the same type, but with one using the [`Best`](super::selector::best::Best)
/// selector, and the other using the [`Worst`](super::selector::worst::Worst)
/// selector.
///
/// ```
/// # use ec_core::operator::{
/// #     Either, Operator,
/// #     selector::{Select, best::Best, worst::Worst},
/// # };
/// #
/// let mut rng = rand::rng();
/// let population = [3, 1, 2];
/// let best = Select::new(Either::<Best, Worst>::left(Best));
/// let worst = Select::new(Either::<Best, Worst>::right(Worst));
///
/// assert_eq!(*best.apply(&population, &mut rng)?, 3);
/// assert_eq!(*worst.apply(&population, &mut rng)?, 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// This allows the selector to be chosen at runtime without using dynamic
/// dispatch.
///
/// ```
/// # use rand::RngExt;
/// # use ec_core::operator::{
/// #     Either, Operator,
/// #     selector::{Select, best::Best, worst::Worst},
/// # };
/// #
/// let mut rng = rand::rng();
/// let population = [3, 1, 2];
/// let selector = match rng.random_bool(0.5) {
///     true => Either::<Best, Worst>::left(Best),
///     false => Either::<Best, Worst>::right(Worst),
/// };
/// let selection = Select::new(selector).apply(&population, &mut rng)?;
/// # let _ = selection;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, thiserror::Error)]
pub enum Either<L, R> {
    /// The left alternative.
    #[error(transparent)]
    Left(L),

    /// The right alternative.
    #[error(transparent)]
    Right(R),
}

impl<L, R> Either<L, R> {
    /// Creates a new [`Self`] from the left alternative.
    pub const fn left(left: L) -> Self {
        Self::Left(left)
    }

    /// Creates a new [`Self`] from the right alternative.
    pub const fn right(right: R) -> Self {
        Self::Right(right)
    }
}

impl<L, R> Either<L, R> {
    /// Returns `true` if this is a [`Left`](Self::Left) value.
    pub const fn is_left(&self) -> bool {
        matches!(self, Self::Left(_))
    }

    /// Returns `true` if this is a [`Right`](Self::Right) value.
    pub const fn is_right(&self) -> bool {
        matches!(self, Self::Right(_))
    }
}

impl<L, R> Either<L, R> {
    /// Returns a reference to the left value if it exists, or `None` if it is a
    /// right value.
    pub const fn as_left(&self) -> Option<&L> {
        match self {
            Self::Left(lhs) => Some(lhs),
            Self::Right(_) => None,
        }
    }

    /// Returns a reference to the right value if it exists, or `None` if it is
    /// a left value.
    pub const fn as_right(&self) -> Option<&R> {
        match self {
            Self::Right(rhs) => Some(rhs),
            Self::Left(_) => None,
        }
    }
}

impl<P, L, R> Selector<P> for Either<L, R>
where
    P: Population,
    L: Selector<P>,
    R: Selector<P>,
{
    type Error = Either<L::Error, R::Error>;

    fn select<'pop, Rng>(
        &self,
        population: &'pop P,
        rng: &mut Rng,
    ) -> Result<&'pop P::Individual, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        match self {
            Self::Left(lhs) => lhs.select(population, rng).map_err(Either::Left),
            Self::Right(rhs) => rhs.select(population, rng).map_err(Either::Right),
        }
    }
}

impl<G, L, R> Mutator<G> for Either<L, R>
where
    L: Mutator<G>,
    R: Mutator<G>,
{
    type Error = Either<L::Error, R::Error>;

    fn mutate<Rng>(&self, genome: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        match self {
            Self::Left(lhs) => lhs.mutate(genome, rng).map_err(Either::Left),
            Self::Right(rhs) => rhs.mutate(genome, rng).map_err(Either::Right),
        }
    }
}

impl<G, L, R> Recombinator<G> for Either<L, R>
where
    L: Recombinator<G>,
    R: Recombinator<G, Output = L::Output>,
{
    type Output = L::Output;
    type Error = Either<L::Error, R::Error>;

    fn recombine<Rng>(&self, genomes: G, rng: &mut Rng) -> Result<Self::Output, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        match self {
            Self::Left(lhs) => lhs.recombine(genomes, rng).map_err(Either::Left),
            Self::Right(rhs) => rhs.recombine(genomes, rng).map_err(Either::Right),
        }
    }
}

impl<G, L, R> Evolver<G> for Either<L, R>
where
    G: Generation,
    L: Evolver<G>,
    R: Evolver<G>,
{
    type Error = Either<L::Error, R::Error>;

    fn evolve<Rng>(&self, generation: G, rng: &mut Rng) -> Result<G, Self::Error>
    where
        Rng: rand::Rng + ?Sized,
    {
        match self {
            Self::Left(lhs) => lhs.evolve(generation, rng).map_err(Either::Left),
            Self::Right(rhs) => rhs.evolve(generation, rng).map_err(Either::Right),
        }
    }
}

impl<L, R> Diagnostic for Either<L, R>
where
    L: Diagnostic,
    R: Diagnostic,
{
    fn diagnostic_source(&self) -> Option<&dyn Diagnostic> {
        match self {
            Self::Left(lhs) => Some(lhs),
            Self::Right(rhs) => Some(rhs),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;
    use crate::operator::selector::{EmptyPopulation, best::Best, tournament::Tournament};

    struct Identity;
    struct Reject;

    impl Mutator<&'static str> for Identity {
        type Error = Infallible;

        fn mutate<Rng>(
            &self,
            genome: &'static str,
            _: &mut Rng,
        ) -> Result<&'static str, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Ok(genome)
        }
    }

    impl Mutator<&'static str> for Reject {
        type Error = &'static str;

        fn mutate<Rng>(&self, _: &'static str, _: &mut Rng) -> Result<&'static str, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Err("mutation rejected")
        }
    }

    impl Recombinator<[&'static str; 2]> for Identity {
        type Output = &'static str;
        type Error = Infallible;

        fn recombine<Rng>(
            &self,
            [first, _]: [&'static str; 2],
            _: &mut Rng,
        ) -> Result<Self::Output, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Ok(first)
        }
    }

    impl Recombinator<[&'static str; 2]> for Reject {
        type Output = &'static str;
        type Error = &'static str;

        fn recombine<Rng>(
            &self,
            _: [&'static str; 2],
            _: &mut Rng,
        ) -> Result<Self::Output, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Err("recombination rejected")
        }
    }

    impl<G> Evolver<G> for Identity
    where
        G: Generation,
    {
        type Error = Infallible;

        fn evolve<Rng>(&self, generation: G, _: &mut Rng) -> Result<G, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Ok(generation)
        }
    }

    impl<G> Evolver<G> for Reject
    where
        G: Generation,
    {
        type Error = &'static str;

        fn evolve<Rng>(&self, _: G, _: &mut Rng) -> Result<G, Self::Error>
        where
            Rng: rand::Rng + ?Sized,
        {
            Err("evolution rejected")
        }
    }

    #[test]
    fn preserves_distinct_selector_errors() {
        let population: [i32; 0] = [];
        let mut rng = rand::rng();
        let best = Either::<Best, Tournament>::left(Best);
        let tournament = Either::<Best, Tournament>::right(Tournament::binary());

        assert_eq!(
            best.select(&population, &mut rng),
            Err(Either::Left(EmptyPopulation))
        );
        assert!(matches!(
            tournament.select(&population, &mut rng),
            Err(Either::Right(_))
        ));
    }

    #[test]
    fn forwards_mutation_and_preserves_its_error() {
        let mut rng = rand::rng();
        let identity = Either::<Identity, Reject>::left(Identity);
        let reject = Either::<Identity, Reject>::right(Reject);

        assert_eq!(identity.mutate("genome", &mut rng), Ok("genome"));
        assert_eq!(
            reject.mutate("genome", &mut rng),
            Err(Either::Right("mutation rejected"))
        );
    }

    #[test]
    fn forwards_recombination_and_preserves_its_error() {
        let mut rng = rand::rng();
        let identity = Either::<Reject, Identity>::right(Identity);
        let reject = Either::<Reject, Identity>::left(Reject);
        let parents = ["first", "second"];

        assert_eq!(identity.recombine(parents, &mut rng), Ok("first"));
        assert_eq!(
            reject.recombine(parents, &mut rng),
            Err(Either::Left("recombination rejected"))
        );
    }

    #[test]
    fn forwards_evolution_and_preserves_its_error() {
        let mut rng = rand::rng();
        let identity = Either::<Reject, Identity>::right(Identity);
        let reject = Either::<Reject, Identity>::left(Reject);
        let population = ["first", "second"];

        assert_eq!(
            identity.evolve((0, population), &mut rng),
            Ok((0, population))
        );
        assert_eq!(
            reject.evolve((0, population), &mut rng),
            Err(Either::Left("evolution rejected"))
        );
    }
}
