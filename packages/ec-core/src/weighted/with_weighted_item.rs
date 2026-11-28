use num_traits::{AsPrimitive, CheckedAdd, Zero};

use super::{
    Weighted, error::WeightSumOverflow, weighted_pair::WeightedPair, with_weight::WithWeight,
};

/// Extension trait on weighted items allowing easy construction of a set to
/// choose from.
///
/// The provided methods
/// - [`WithWeightedItem::with_item_and_weight`] and
/// - [`WithWeightedItem::with_weighted_item`]
///
/// allow easy chaining on other weighted items, creating chains of the style
/// `WeightedPair<WeightedPair<Weighted<T>, Weighted<U>>, Weighted<V>>`.
///
/// # Example
/// ```
/// # use ec_core::{
/// #     weighted::{
/// #         weighted_pair::WeightedPair,
/// #         with_weighted_item::WithWeightedItem,
/// #         Weighted
/// #     },
/// #     operator::selector::{
/// #         best::Best,
/// #         worst::Worst,
/// #         lexicase::Lexicase,
/// #         tournament::Tournament,
/// #     }
/// # };
/// #
/// // This creates a weighted choosing between Best, Worst,
/// // Lexicase and Tournament. Since the total weight is 1 + 1 + 2 + 5 = 8,
/// // the probabilities of beeing selected become:
/// //   - 1/8 for both Best and Worst respectively
/// //   - 2/8 for Lexicase
/// //   - 5/8 for Tournament
/// # #[allow(clippy::type_complexity)]
/// let my_weighted: WeightedPair<
///     WeightedPair<WeightedPair<Weighted<Best>, Weighted<Worst>>, Weighted<Lexicase>>,
///     Weighted<Tournament>,
/// > = Weighted::new(Best, 1)
///     .with_item_and_weight(Worst, 1)
///     .with_weighted_item(Weighted::new(Lexicase::new(1), 2))
///     .with_item_and_weight(Tournament::of_size::<3>(), 5)?;
/// # let _ = my_weighted;
/// #
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait WithWeightedItem
where
    Self: Sized,
{
    type Output<Item>;
    type Weight;

    /// Add a new item with the given weight to this weighted chain.
    ///
    /// # Example
    /// ```
    /// # use ec_core::{
    /// #     weighted::{
    /// #         weighted_pair::WeightedPair,
    /// #         with_weighted_item::WithWeightedItem,
    /// #         Weighted
    /// #     },
    /// #     operator::selector::{
    /// #         best::Best,
    /// #         worst::Worst,
    /// #         lexicase::Lexicase,
    /// #         tournament::Tournament,
    /// #     }
    /// # };
    /// #
    /// // This creates a weighted choosing between Best, Worst,
    /// // Lexicase and Tournament. Since the total weight is 1 + 1 + 2 + 5 = 8,
    /// // the probabilities of beeing selected become:
    /// //   - 1/8 for both Best and Worst respectively
    /// //   - 2/8 for Lexicase
    /// //   - 5/8 for Tournament
    /// # #[allow(clippy::type_complexity)]
    /// let my_weighted: WeightedPair<
    ///     WeightedPair<WeightedPair<Weighted<Best>, Weighted<Worst>>, Weighted<Lexicase>>,
    ///     Weighted<Tournament>,
    /// > = Weighted::new(Best, 1)
    ///     .with_item_and_weight(Worst, 1)
    ///     .with_item_and_weight(Lexicase::new(1), 2)
    ///     .with_item_and_weight(Tournament::of_size::<3>(), 5)?;
    /// # let _ = my_weighted;
    /// #
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    /// - [`WeightSumOverflow`] if trying to add this new item with the given
    ///   weight to the existing chain would overflow the total weight (i.e.
    ///   weight sum `> u32::MAX`)
    #[expect(
        clippy::type_complexity,
        reason = "Hard to refactor into type statements since it only brings together parts of \
                  different traits"
    )]
    fn with_item_and_weight<S>(
        self,
        item: S,
        weight: Self::Weight,
    ) -> Result<Self::Output<Weighted<S, Self::Weight>>, WeightSumOverflow<Self::Weight>> {
        self.with_weighted_item(Weighted::new(item, weight))
    }

    /// Add a new already weighted item to this weighted chain.
    ///
    /// # Example
    /// ```
    /// # use ec_core::{
    /// #     weighted::{
    /// #         weighted_pair::WeightedPair,
    /// #         with_weighted_item::WithWeightedItem,
    /// #         Weighted
    /// #     },
    /// #     operator::selector::{
    /// #         best::Best,
    /// #         worst::Worst,
    /// #         lexicase::Lexicase,
    /// #         tournament::Tournament,
    /// #     }
    /// # };
    /// #
    /// // This creates a weighted choosing between Best, Worst,
    /// // Lexicase and Tournament. Since the total weight is 1 + 1 + 2 + 5 = 8,
    /// // the probabilities of beeing selected become:
    /// //   - 1/8 for both Best and Worst respectively
    /// //   - 2/8 for Lexicase
    /// //   - 5/8 for Tournament
    /// # #[allow(clippy::type_complexity)]
    /// let my_weighted: WeightedPair<
    ///     WeightedPair<WeightedPair<Weighted<Best>, Weighted<Worst>>, Weighted<Lexicase>>,
    ///     Weighted<Tournament>,
    /// > = Weighted::new(Best, 1)
    ///     .with_weighted_item(Weighted::new(Worst, 1))
    ///     .with_weighted_item(Weighted::new(Lexicase::new(1), 2))
    ///     .with_weighted_item(Weighted::new(Tournament::of_size::<3>(), 5))?;
    /// # let _ = my_weighted;
    /// #
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// This for example also allows adding other already existing chains to
    /// this chain:
    ///
    /// ```
    /// # use ec_core::{
    /// #     weighted::{
    /// #         weighted_pair::WeightedPair,
    /// #         with_weighted_item::WithWeightedItem,
    /// #         Weighted
    /// #     },
    /// #     operator::selector::{
    /// #         best::Best,
    /// #         worst::Worst,
    /// #         lexicase::Lexicase,
    /// #         tournament::Tournament,
    /// #     }
    /// # };
    /// #
    /// // This creates a weighted choosing between Best, Worst,
    /// // Lexicase and Tournament. Since the total weight is 1 + 1 + 2 + 5 = 8,
    /// // the probabilities of beeing selected become:
    /// //   - 1/8 for both Best and Worst respectively
    /// //   - 2/8 for Lexicase
    /// //   - 5/8 for Tournament
    /// # #[allow(clippy::type_complexity)]
    /// let my_weighted: WeightedPair<
    ///     WeightedPair<Weighted<Best>, Weighted<Worst>>,
    ///     WeightedPair<Weighted<Lexicase>, Weighted<Tournament>>,
    /// > = Weighted::new(Best, 1)
    ///     .with_item_and_weight(Worst, 1)
    ///     .with_weighted_item(
    ///         Weighted::new(Lexicase::new(1), 2)
    ///             .with_item_and_weight(Tournament::of_size::<3>(), 5)?,
    ///     )?;
    /// # let _ = my_weighted;
    /// #
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    /// - [`WeightSumOverflow`] if trying to add this new item to the existing
    ///   chain would overflow the total weight (i.e. weight sum `> u32::MAX`)
    fn with_weighted_item<Item>(
        self,
        weighted_item: Item,
    ) -> Result<Self::Output<Item>, WeightSumOverflow<Self::Weight>>
    where
        Item: WithWeight<Weight = Self::Weight>;
}

/// Implement [`WithWeightedItem`] for [`Weighted<T>`](Weighted) such that we
/// can create an initial [`WeightedPair`].
impl<T, W> WithWeightedItem for Weighted<T, W>
where
    W: CheckedAdd + Clone + AsPrimitive<f64> + Zero,
{
    type Output<Item> = WeightedPair<Self, Item, W>;
    type Weight = W;

    fn with_weighted_item<Item>(
        self,
        weighted_item: Item,
    ) -> Result<Self::Output<Item>, WeightSumOverflow<W>>
    where
        Item: WithWeight<Weight = W>,
    {
        WeightedPair::new(self, weighted_item)
    }
}

/// Implement [`WithWeightedItem`] for [`WeightedPair<T>`](Weighted) such that
/// we can extend the chain.
impl<A, B, W> WithWeightedItem for WeightedPair<A, B, W>
where
    W: CheckedAdd + Clone + AsPrimitive<f64> + Zero,
{
    type Output<Item> = WeightedPair<Self, Item, W>;
    type Weight = W;

    fn with_weighted_item<Item>(
        self,
        weighted_item: Item,
    ) -> Result<Self::Output<Item>, WeightSumOverflow<W>>
    where
        Item: WithWeight<Weight = W>,
    {
        WeightedPair::new(self, weighted_item)
    }
}

/// Implement [`WithWeightedItem`] for `Result<T, WeightSumOverflow>` such that
/// when chaining [`WithWeightedItem::with_weighted_item`] or
/// [`WithWeightedItem::with_item_and_weight`] one only needs to handle a
/// possible weight overflow error at the end instead of in between each step.
impl<T, W> WithWeightedItem for Result<T, WeightSumOverflow<W>>
where
    T: WithWeightedItem<Weight = W>,
{
    type Output<Item> = T::Output<Item>;
    type Weight = W;

    fn with_weighted_item<Item>(
        self,
        weighted_item: Item,
    ) -> Result<Self::Output<Item>, WeightSumOverflow<W>>
    where
        Item: WithWeight<Weight = W>,
    {
        self?.with_weighted_item(weighted_item)
    }
}
