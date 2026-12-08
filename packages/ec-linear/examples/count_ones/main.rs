#![expect(clippy::use_debug, reason = "Debug printing is useful for examples.")]
#![expect(
    clippy::arithmetic_side_effects,
    reason = "The tradeoff safety <> ease of writing arguably lies on the ease of writing side \
              for example code."
)]

pub mod args;

use clap::Parser;
use ec_core::{
    distributions::collection::ConvertToCollectionDistribution,
    individual::{
        ec::{EcIndividual, WithScorer},
        scorer::FnScorer,
    },
    operator::{
        Composable,
        evolver::{Evolver, Serial},
        genome_extractor::GenomeExtractor,
        genome_scorer::GenomeScorer,
        mutator::Mutate,
        recombinator::Recombine,
        selector::{Select, Selector, best::Best, lexicase::Lexicase, tournament::Tournament},
    },
    performance::{score_value::ScoreValue, test_results::TestResults},
    weighted::{Weighted, with_weighted_item::WithWeightedItem},
};
use ec_linear::{
    genome::bitstring::Bitstring, mutator::with_one_over_length::WithOneOverLength,
    recombinator::two_point_xo::TwoPointXo,
};
use miette::ensure;
use rand::{
    distr::{Distribution, StandardUniform},
    rng,
};

use crate::args::CliArgs;

type Pop = Vec<EcIndividual<Bitstring, TestResults<ScoreValue<i64>>>>;

#[must_use]
pub fn count_ones(bits: &[bool]) -> TestResults<ScoreValue<i64>> {
    bits.iter().copied().map(i64::from).collect()
}

fn main() -> miette::Result<()> {
    let CliArgs {
        run_model,
        population_size,
        bit_length,
        max_generations,
    } = CliArgs::parse();

    let mut rng = rng();

    let scorer = FnScorer(|bitstring: &Bitstring| count_ones(&bitstring.bits));

    let num_test_cases = bit_length;

    let selector = Weighted::new(Best, 1)
        .with_item_and_weight(Lexicase::new(num_test_cases), 5)
        .with_item_and_weight(Tournament::binary(), population_size - 1)?;

    let population: Vec<_> = StandardUniform
        .to_collection(bit_length)
        .with_scorer(scorer)
        .into_collection(population_size)
        .sample(&mut rng);

    ensure!(
        !population.is_empty(),
        "An initial population is always required"
    );

    println!("{population:?}");

    // Let's assume the process will be generational, i.e., we replace the
    // entire population with newly created/selected individuals every
    // generation. `generation` will be a mutable operator (containing the
    // data structures for the population(s) and recombinators, scorers,
    // etc.) that acts on a population returning a new population. We'll
    // have different generation operators for serial vs. parallel
    // generation of new individuals.

    let make_new_individual = Select::new(selector)
        .apply_twice()
        .map(GenomeExtractor)
        .then(Recombine::new(TwoPointXo))
        .then(Mutate::new(WithOneOverLength))
        .wrap::<GenomeScorer<_, _>>(scorer);

    let evolver = Serial::new(make_new_individual)
        .or_parallel_if(run_model.is_parallel())
        .inspect(print_best);

    // TODO: It might be useful to insert some kind of logging system so we can
    //   make this less imperative in nature.

    let mut generation = (0, population);

    for _ in 0..max_generations {
        generation = evolver.evolve(generation, &mut rng)?;
    }

    Ok(())
}

fn print_best((index, population): &(usize, Pop)) {
    if let Ok(best) = Best.select(population, &mut rand::rng()) {
        println!("Generation {index:2} best is {best}");
    }
}

#[cfg(test)]
mod test {
    use ec_core::performance::{score_value::ScoreValue, test_results::TestResults};

    use super::count_ones;

    #[test]
    fn non_empty() {
        let input = [false, true, true, true, false, true];
        let output: TestResults<ScoreValue<i64>> = [0, 1, 1, 1, 0, 1].into_iter().collect();
        assert_eq!(output, count_ones(&input));
    }
}
