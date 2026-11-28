use std::{
    cmp::Ordering,
    hash::{Hash, Hasher},
    option::Option,
};

use num_traits::{AsPrimitive, CheckedAdd, Zero};
use rand::{
    Rng,
    distr::{Bernoulli, Distribution},
};

use super::{
    error::{SelectionError, WeightSumOverflow, WeightedPairError, ZeroWeight},
    with_weight::WithWeight,
};
use crate::{operator::selector::Selector, population::Population};

/// A weighted pair of two types `A` and `B`
///
/// This is a very general type that can be used in many different ways. If you
/// are looking for a specific usage example take a look at the (selector
/// impl)[`WeightedPair::select`] on this type.
///
/// # Example
/// ```
/// # use ec_core::{
/// #     weighted::{Weighted, weighted_pair::WeightedPair},
/// #     operator::selector::{best::Best, worst::Worst, Selector}
/// # };
/// # use rand::rng;
/// #
/// let selector = WeightedPair::new(Weighted::new(Best, 10), Weighted::new(Worst, 10))?;
///
/// let selected = selector.select(&[25, 2, 1, 8, 0], &mut rng())?;
/// assert!(*selected == 0 || *selected == 25);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Copy, Clone)]
pub struct WeightedPair<A, B, W = u32> {
    a: A,
    b: B,
    distr: Option<Bernoulli>,
    weight_sum: W,
}

// Equality only needs to consider the equality of a and b since the other
// properties are derived from them. We explicitly implement the traits here to
// avoid involving the derived properties.
impl<A, B, W> PartialEq for WeightedPair<A, B, W>
where
    A: PartialEq,
    B: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.a == other.a && self.b == other.b
    }
}
impl<A, B, W> Eq for WeightedPair<A, B, W>
where
    A: Eq,
    B: Eq,
{
}

impl<A, B, W> PartialOrd for WeightedPair<A, B, W>
where
    A: PartialOrd,
    B: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match self.a.partial_cmp(&other.a) {
            Some(Ordering::Equal) => {}
            non_eq => return non_eq,
        }

        match self.b.partial_cmp(&other.b) {
            Some(Ordering::Equal) => {}
            non_eq => return non_eq,
        }

        Some(Ordering::Equal)
    }
}

impl<A, B, W> Ord for WeightedPair<A, B, W>
where
    A: Ord,
    B: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.a.cmp(&other.a).then(self.b.cmp(&other.b))
    }
}

impl<A: Hash, B: Hash, W> Hash for WeightedPair<A, B, W> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.a.hash(state);
        self.b.hash(state);
    }
}

impl<A, B, W> WeightedPair<A, B, W> {
    /// Creates a new [`WeightedPair`] from two types (`A` and `B`) implementing
    /// [`WithWeight`]
    ///
    /// A more ergonomic option to construct this might be
    /// [`WithWeightedItem`](super::with_weighted_item::WithWeightedItem).
    ///
    /// Note that this calls the [`WithWeight::weight`] function at construction
    /// time and not at usage time, so dynamic weights are not directly
    /// supported (using interiour mutability)
    ///
    /// # Example
    /// ```
    /// # use ec_core::{
    /// #     weighted::{Weighted, weighted_pair::WeightedPair},
    /// #     operator::selector::{best::Best, worst::Worst, Selector}
    /// # };
    /// # use rand::rng;
    /// #
    /// let selector = WeightedPair::new(Weighted::new(Best, 10), Weighted::new(Worst, 10))?;
    /// #
    /// # let selected = selector.select(&[10, 2, 1, 8, 0], &mut rng())?;
    /// # assert!(*selected == 0 || *selected == 10);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    /// - [`WeightSumOverflow`] if the total sum of the weights of a and b would
    ///   overflow `u32::MAX`
    pub fn new(a: A, b: B) -> Result<Self, WeightSumOverflow<W>>
    where
        A: WithWeight<Weight = W>,
        B: WithWeight<Weight = W>,
        W: CheckedAdd + AsPrimitive<f64> + Zero,
    {
        let a_weight = a.weight();
        let b_weight = b.weight();

        let weight_sum = a_weight
            .checked_add(b_weight)
            .ok_or(WeightSumOverflow(*a_weight, *b_weight))?;

        let distr = if weight_sum.is_zero() {
            None
        } else {
            Bernoulli::new(a_weight.as_() / weight_sum.as_()).ok()
        };

        Ok(Self {
            a,
            b,
            distr,
            weight_sum,
        })
    }

    /// Create a new [`WeightedPair`] by using the [`Default::default()`]
    /// implementation of `A` and `B`
    ///
    /// This directly forwards to [`WeightedPair::new`]. See there for more
    /// details.
    ///
    /// # Example
    /// ```
    /// # use ec_core::{
    /// #     weighted::{Weighted, weighted_pair::WeightedPair},
    /// #     operator::selector::{best::Best, worst::Worst, Selector}
    /// # };
    /// # use rand::rng;
    /// #
    /// let selector: WeightedPair<Weighted<Best>, Weighted<Worst>> = WeightedPair::new_default()?;
    /// #
    /// # let selected = selector.select(&[10, 2, 1, 8, 0], &mut rng())?;
    /// # assert!(*selected == 0 || *selected == 10);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    /// - [`WeightSumOverflow`] if the total sum of the weights of a and b would
    ///   overflow `u32::MAX`
    pub fn new_default() -> Result<Self, WeightSumOverflow<W>>
    where
        A: WithWeight<Weight = W> + Default,
        B: WithWeight<Weight = W> + Default,
        W: CheckedAdd + AsPrimitive<f64> + Zero,
    {
        Self::new(Default::default(), Default::default())
    }
}

// Note: This implementation is important since it allows recursive chaining of
// this type
impl<A, B, W> WithWeight for WeightedPair<A, B, W> {
    type Weight = W;
    /// Returns the total weight of both elements of the pair
    ///
    /// # Example
    /// ```
    /// # use ec_core::{
    /// #     weighted::{Weighted, weighted_pair::WeightedPair, with_weight::WithWeight},
    /// #     operator::selector::{best::Best, worst::Worst, Selector}
    /// # };
    /// # use rand::rng;
    /// #
    /// let selector = WeightedPair::new(Weighted::new(Best, 10), Weighted::new(Worst, 10))?;
    ///
    /// assert_eq!(*selector.weight(), 20);
    /// #
    /// # let selected = selector.select(&[25, 2, 1, 8, 0], &mut rng())?;
    /// # assert!(*selected == 0 || *selected == 25);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn weight(&self) -> &W {
        &self.weight_sum
    }
}

impl<P, A, B, W> Selector<P> for WeightedPair<A, B, W>
where
    P: Population,
    A: WithWeight + Selector<P>,
    B: WithWeight + Selector<P>,
{
    type Error = SelectionError<WeightedPairError<A::Error, B::Error>>;

    /// Select one of two [`Selector`]s based on their weights.
    ///
    /// This implementation can be used to randomly choose between multiple
    /// selectors, by chaining this type recursively.
    ///
    /// See the underlying Selector types for more information on how they work.
    ///
    /// # Example
    /// ```
    /// # use ec_core::{
    /// #     weighted::{Weighted, weighted_pair::WeightedPair},
    /// #     operator::selector::{best::Best, worst::Worst, Selector}
    /// # };
    /// # use rand::rng;
    /// #
    /// let selector = WeightedPair::new(Weighted::new(Best, 10), Weighted::new(Worst, 10))?;
    ///
    /// let selected = selector.select(&[10, 2, 1, 8, 0], &mut rng())?;
    /// assert!(*selected == 0 || *selected == 10);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn select<'pop, R: Rng + ?Sized>(
        &self,
        population: &'pop P,
        rng: &mut R,
    ) -> Result<&'pop <P as Population>::Individual, Self::Error> {
        let Some(distr) = self.distr else {
            return Err(ZeroWeight.into());
        };
        if distr.sample(rng) {
            self.a.select(population, rng).map_err(WeightedPairError::A)
        } else {
            self.b.select(population, rng).map_err(WeightedPairError::B)
        }
        .map_err(SelectionError::Selector)
    }
}

#[cfg(test)]
mod tests {
    use itertools::Itertools;
    use test_strategy::proptest;

    use crate::{
        operator::selector::{
            Selector, best::Best, random::Random, tournament::Tournament, worst::Worst,
        },
        weighted::{
            Weighted,
            error::{SelectionError, WeightSumOverflow, ZeroWeight},
            weighted_pair::WeightedPair,
            with_weight::WithWeight,
            with_weighted_item::WithWeightedItem,
        },
    };

    #[test]
    fn can_construct_pair() {
        let weighted = Weighted::new(Best, 5).with_item_and_weight(Worst, 8);
        assert!(matches!(
            weighted,
            Ok(WeightedPair {
                a: Weighted {
                    item: Best,
                    weight: 5
                },
                b: Weighted {
                    item: Worst,
                    weight: 8
                },
                distr: Some(_),
                weight_sum: 13,
            })
        ));
        assert_eq!(13, *weighted.unwrap().weight());
    }

    #[proptest]
    fn best_or_worst(#[map(|v: [i32;10]| v.into())] pop: Vec<i32>) {
        let mut rng = rand::rng();
        // We'll make a selector that has a 50/50 chance of choosing the highest
        // or lowest value.
        let weighted = Weighted::new(Best, 1)
            .with_item_and_weight(Worst, 1)
            .unwrap();
        let selection = weighted.select(&pop, &mut rng).unwrap();
        let extremes: [&i32; 2] = pop.iter().minmax().into_option().unwrap().into();
        assert!(extremes.contains(&selection));
    }

    #[proptest]
    fn several_selectors(#[map(|v: [i32;10]| v.into())] pop: Vec<i32>) {
        let mut rng = rand::rng();
        // We'll make a selector that has a 50/50 chance of choosing the highest
        // or lowest value.
        let weighted = Weighted::new(Best, 1)
            .with_item_and_weight(Worst, 1)
            .with_item_and_weight(Random, 0)
            .with_item_and_weight(Tournament::of_size::<3>(), 2)
            .unwrap();
        let selection = weighted.select(&pop, &mut rng).unwrap();
        assert!(pop.contains(selection));
    }

    #[test]
    fn zero_weight_sum_error() {
        let pop = [5, 8, 9, 6, 3, 2, 0];
        let mut rng = rand::rng();
        let weighted = Weighted::new(Best, 0)
            .with_item_and_weight(Worst, 0)
            .with_item_and_weight(Random, 0)
            .unwrap();
        // If all the weights are zero, then selection should return an
        // appropriate error type.
        assert_eq!(
            weighted.select(&pop, &mut rng).unwrap_err(),
            SelectionError::from(ZeroWeight)
        );
    }

    #[test]
    fn weight_sum_overflow_error() {
        let weighted = Weighted::new(Best, u32::MAX).with_item_and_weight(Worst, 0);
        assert!(weighted.is_ok());
        let weighted = weighted
            .with_item_and_weight(Random, u32::MAX - 1)
            .unwrap_err();
        assert_eq!(weighted, WeightSumOverflow(u32::MAX, u32::MAX - 1));
    }

    #[test]
    fn weight_sum_overflow_error_chaining() {
        let weighted = Weighted::new(Best, u32::MAX).with_item_and_weight(Random, u32::MAX - 1);
        assert!(weighted.is_err());
        let weighted = weighted.with_item_and_weight(Worst, 0).unwrap_err();
        assert_eq!(weighted, WeightSumOverflow(u32::MAX, u32::MAX - 1));
    }
}
