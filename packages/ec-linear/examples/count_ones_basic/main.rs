use ec_core::{
    distributions::collection::ConvertToCollectionDistribution,
    individual::{
        ec::{EcIndividual, WithScorer},
        scorer::FnScorer,
    },
    operator::{
        Composable,
        evolver::{Evolver, Parallel},
        genome_extractor::GenomeExtractor,
        genome_scorer::GenomeScorer,
        mutator::Mutate,
        recombinator::Recombine,
        selector::{Select, Selector, best::Best, tournament::Tournament},
    },
    performance::score_value::ScoreValue,
};
use ec_linear::{
    genome::bitstring::Bitstring, mutator::with_one_over_length::WithOneOverLength,
    recombinator::two_point_xo::TwoPointXo,
};
use rand::{
    distr::{Distribution, StandardUniform},
    rng,
};

type Pop = Vec<EcIndividual<Bitstring, ScoreValue<i64>>>;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Set some basic parameters for the EC run
    // The number of individuals in the population
    let population_size = 100;
    // The number of bits in the evolved bitstring
    let bit_length = 100;
    // The maximum number of generations for this EC run
    let max_generations = 100;

    // Create an instance of a random number generator
    let mut rng = rng();

    // Create a scorer from the scoring function above. For Count Ones, this
    // just counts the number of `true` values in the bitstring.
    let scorer = FnScorer(|bitstring: &Bitstring| count_ones(&bitstring.bits));

    // Use binary tournament selection to select parents
    let selector = Tournament::binary();

    // Creating an initial population.
    //
    // To create a starting population we generate a Distribution of Populations
    // from which we can then sample a single initial, random population:
    //
    // '- start with the `StandardUniform` distribution which, among other
    //    things, allows sampling of bools
    // '- turn that into a (uniform) Distribution of bitstring genomes
    // '- score each of these genomes to get a distribution of individuals
    //    (scored genomes)
    // '- turn that into a distribution of collections of individuals, i.e. a
    //   (uniform) Distribution of Populations
    //
    // Finally we sample a single initial population from that
    // distribution.
    let population: Vec<_> = StandardUniform // impl Distribution<bool>
        .to_collection(bit_length) // impl Distribution<Bitstring>
        .with_scorer(scorer) // impl Distribution<Individual>
        .into_collection(population_size) // impl Distribution<Population>
        .sample(&mut rng); // a specific Population

    // Create a pipeline that takes a population and generates a new individual.
    //
    // This is used below to create new individuals for the next generation from
    // the previous generation:
    //
    // '- Start with the selector that will be used to select parent individuals
    //    from the previous generation
    // '- Apply that twice to generate a pair of parents
    // '- Map the `GenomeExtractor` to get a pair of genomes from those parents
    // '- Recombine those genomes using two-point crossover, generating a new
    //    genome
    // '- Mutate the new genome using `WithOneOverLength`, which
    //    flips bits with a   probability of 1/N, where N is the length of the
    //    genome
    // -' Score the mutated genome to create an individual
    let make_new_individual = Select::new(selector)
        .apply_twice()
        .map(GenomeExtractor)
        .then(Recombine::new(TwoPointXo))
        .then(Mutate::new(WithOneOverLength))
        .wrap::<GenomeScorer<_, _>>(scorer);

    // Use the operator pipeline to build each new generation in parallel.
    let evolver = Parallel::new(make_new_individual).inspect(print_best);

    let mut generation = (0, population);

    // Run evolution for `max_generations`.
    for _ in 0..max_generations {
        generation = evolver.evolve(generation, &mut rng)?;
    }

    Ok(())
}

// Prints the best individual in the given generation to stdout.
fn print_best((index, population): &(usize, Pop)) {
    if let Ok(best) = Best.select(population, &mut rand::rng()) {
        println!("Generation {index:3} best is {best}");
    }
}

// The scoring function.
//
// For Count Ones, the scoring function just counts the number of `true` values
// in the given bitstring.
#[must_use]
pub fn count_ones(bits: &[bool]) -> ScoreValue<i64> {
    bits.iter().copied().map(i64::from).sum()
}
