#![expect(
    clippy::arithmetic_side_effects,
    reason = "The tradeoff safety <> ease of writing arguably lies on the ease of writing side \
              for example code."
)]

pub mod args;

use clap::Parser;
use ec_core::{
    distributions::collection::ConvertToCollectionDistribution,
    generation::Generation,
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
        selector::{Select, Selector, best::Best, lexicase::Lexicase, tournament::Tournament},
    },
    performance::{error_value::ErrorValue, test_results::TestResults},
    uniform_distribution_of,
    weighted::{Weighted, with_weighted_item::WithWeightedItem},
};
use ec_linear::mutator::umad::Umad;
use miette::ensure;
use num_traits::Float;
use ordered_float::OrderedFloat;
use push::{
    error::{IntoState, logging::PrintError},
    evaluation::{Case, Cases, WithTargetFn},
    genome::plushy::{ConvertToGeneGenerator, Plushy},
    instruction::{FloatInstruction, PushInstruction, with_input::WithInputInstruction},
    push_vm::{HasStack, State, program::PushProgram, push_state::PushState, stack::StackError},
};
use rand::{distr::Distribution, rng};

use crate::args::CliArgs;

/*
* This is an implementation of the "simple regression" problem from the

* Clojush implementation of PushGP:
* https://github.com/lspector/Clojush/blob/e2c9d8c830715f7d1e644f6205c192b9e5ceead2/src/clojush/problems/demos/simple_regression.clj
*/

type Of64 = OrderedFloat<f64>;
type Pop = Vec<EcIndividual<Plushy<PushInstruction>, TestResults<ErrorValue<Of64>>>>;
type Gen = (usize, Pop);

// The penalty value to use when an evolved program doesn't have an expected
// "return" value on the appropriate stack at the end of its execution, or when
// running the program generates a fatal error.
const PENALTY_VALUE: Of64 = OrderedFloat(1e9);

fn target_fn(input: Of64) -> Of64 {
    input.powi(3) - Of64::from(2) * input.powi(2) - input
}

fn run_case(program: &[PushProgram<PushInstruction>], Case { input, output }: Case<Of64>) -> Of64 {
    let Ok(start_state) = build_state(program, input).print_error() else {
        // If we fail to correctly build the initial state (because, for
        // example, the initial program is longer than the maximum size
        // of the `exec` stack), then we just return the
        // `penalty_value`.
        return PENALTY_VALUE;
    };

    let state = start_state
        .run_to_completion()
        // If running the program leads to a fatal error, then we print the error, and then extract
        // the state from the error, and compute the error using that state, i.e., the
        // values on the stacks when the error occurred.
        .print_error()
        .unwrap_or_else(IntoState::into_state);
    compute_error(&state, PENALTY_VALUE, output)
}

fn build_state(
    program: &[PushProgram<PushInstruction>],
    input: Of64,
) -> Result<PushState, StackError> {
    Ok(PushState::builder()
        .with_max_stack_size(1_000)
        .with_program(program.to_vec())?
        .with_float_input("x", input)
        .with_instruction_step_limit(1_000)
        .build())
}

fn compute_error(final_state: &PushState, penalty_value: Of64, expected: Of64) -> Of64 {
    final_state.stack::<Of64>().top().map_or(
        {
            // TODO: When we introduce proper logging, we probably want to bring
            // this message back at some (generally ignored) log
            // level. eprintln!("INFO: Int stack was empty at end of
            // program evaluation");
            penalty_value
        },
        |answer| (answer - expected).abs(),
    )
}

fn score_genome(
    genome: &Plushy<PushInstruction>,
    training_cases: &Cases<Of64>,
) -> TestResults<ErrorValue<Of64>> {
    let program = Vec::<PushProgram<_>>::from(genome.clone());

    training_cases
        .iter()
        .map(|&case: &Case<Of64, Of64>| run_case(&program, case))
        .collect()
}

fn main() -> miette::Result<()> {
    // FIXME: Respect the max_genome_length input
    let CliArgs {
        run_model,
        population_size,
        max_initial_instructions,
        max_generations,
        ..
    } = CliArgs::parse();

    let mut rng = rng();

    // Inputs from -4 (inclusive) to 4 (exclusive) in increments of 0.25.
    let training_cases = (-4 * 4..4 * 4)
        .map(|n| Of64::from(n) / 4.0)
        .with_target_fn(|i| target_fn(*i));

    /*
     * The `scorer` will need to take an evolved program (sequence of
     * instructions) and run it on all the inputs from -4 (inclusive) to 4
     * (exclusive) in increments of 0.25, collecting together the errors,
     * i.e., the absolute difference between the returned value and the
     * expected value.
     *
     * The target polynomial is x^3 - 2x^2 - x
     */
    let scorer = FnScorer(|genome: &Plushy<_>| score_genome(genome, &training_cases));

    let num_test_cases = 10;

    let selector = Weighted::new(Best, 1)
        .with_item_and_weight(Lexicase::new(num_test_cases), 5)
        .with_item_and_weight(Tournament::binary(), population_size - 1)?;

    let gene_generator = uniform_distribution_of![<PushInstruction>
        FloatInstruction::Add,
        FloatInstruction::Subtract,
        FloatInstruction::Multiply,
        FloatInstruction::ProtectedDivide,
        WithInputInstruction::from("x")
    ]
    .into_gene_generator();

    let population: Vec<_> = gene_generator
        .to_collection(max_initial_instructions)
        .with_scorer(scorer)
        .into_collection(population_size)
        .sample(&mut rng);

    ensure!(
        !population.is_empty(),
        "An initial population is always required"
    );

    let umad = Umad::new_with_balanced_deletion(0.1, &gene_generator);

    let make_new_individual = Select::new(selector)
        .then(GenomeExtractor)
        .then(Mutate::new(umad))
        .wrap::<GenomeScorer<_, _>>(scorer);

    Serial::new(make_new_individual)
        .or_parallel_if(run_model.is_parallel())
        .until(|_, generation| should_stop(generation, max_generations))
        .evolve((0, population), &mut rng)?;

    Ok(())
}

#[expect(
    clippy::expect_used,
    reason = "best individual exists in non-empty population"
)]
fn should_stop(generation: &Gen, max_generations: usize) -> bool {
    let id = *generation.id();
    let best = Best
        .select(generation.population(), &mut rng())
        .expect("best individual exists in non-empty population");

    println!("Generation {id:2} best is {best}\n");

    let solved = best
        .test_results
        .total()
        .is_some_and(|error| error == &OrderedFloat(0.0));

    if solved {
        println!("SUCCESS");
    }

    solved || id >= max_generations
}
